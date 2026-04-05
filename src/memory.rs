//! memory.rs — Page table setup and MMU initialization for AArch64.
//!
//! Identity-maps the first 4GB using 1GB page granule entries in a two-level
//! page table structure (L0 → L1 blocks). Configures MAIR_EL1, TCR_EL1,
//! TTBR0_EL1, and enables the MMU with data and instruction caches.
//!
//! Page table layout (4KB granule):
//!
//!     Level 0  →  512 entries × 512 GB  = 256 TB  (48-bit VA)
//!     Level 1  →  512 entries × 1 GB    = 512 GB
//!     Level 2  →  512 entries × 2 MB
//!     Level 3  →  512 entries × 4 KB
//!
//! We populate L0[0] → L1 table, then fill L1[0..4] with 1GB block entries.
//! Each 1GB block is identity-mapped (VA == PA).

use core::arch::asm;
use core::ptr;

// ── Page table entry flags ──────────────────────────────────────────────────

const PTE_VALID: u64 = 1 << 0;
const PTE_TABLE: u64 = 1 << 1; // Bit 1 = 1 → table (next-level) descriptor
const PTE_AF: u64 = 1 << 3; // Access Flag — must be 1 to avoid access flag faults
const PTE_SH_INNER: u64 = 0b11 << 4; // Shareability: Inner Shareable
const PTE_AP_RW_EL1: u64 = 0b00 << 6; // Access Permissions: R/W, EL1 only

const ATTR_DEVICE: u64 = 0; // AttrIndx 0 → Device-nGnRnE  (MAIR byte 0)
const ATTR_NORMAL: u64 = 1; // AttrIndx 1 → Normal Write-Back (MAIR byte 1)

/// 1GB block descriptor for Device-nGnRnE memory (MMIO registers).
const BLOCK_DEVICE: u64 = PTE_VALID | PTE_AF | PTE_SH_INNER | PTE_AP_RW_EL1 | (ATTR_DEVICE << 8);

/// 1GB block descriptor for Normal Write-Back Cacheable memory (RAM).
const BLOCK_NORMAL: u64 = PTE_VALID | PTE_AF | PTE_SH_INNER | PTE_AP_RW_EL1 | (ATTR_NORMAL << 8);

/// L0 table descriptor: valid + table bit, pointing to the next-level table.
const TABLE_DESC: u64 = PTE_VALID | PTE_TABLE;

// ── System register constants ───────────────────────────────────────────────

/// MAIR_EL1 — Memory Attribute Indirection Register.
///
///   AttrIndx 0 → 0x00 → Device-nGnRnE
///   AttrIndx 1 → 0xFF → Normal, Inner + Outer Write-Back, Read/Write Allocate
const MAIR_EL1_VAL: u64 = (0xFFu64 << 8) | 0x00u64;

/// TCR_EL1 — Translation Control Register for TTBR0.
///
///   T0SZ  = 16   → 48-bit virtual address space (64 − 16 = 48)
///   IRGN0 = 01   → Inner Write-Back cacheable for page table walks
///   ORGN0 = 01   → Outer Write-Back cacheable for page table walks
///   SH0   = 11   → Inner Shareable for page table walks
///   TG0   = 00   → 4KB granule
///   IPS   = 101  → 42-bit intermediate physical address (up to 4 TB)
const TCR_EL1_VAL: u64 = (16u64 << 0)  | // T0SZ
    (1u64 << 8)   | // IRGN0
    (1u64 << 10)  | // ORGN0
    (3u64 << 12)  | // SH0
    (0u64 << 14)  | // TG0 (4KB)
    (5u64 << 32); // IPS (42-bit PA)

/// SCTLR_EL1 bits: MMU, data cache, instruction cache.
const SCTLR_EL1_M: u64 = 1 << 0; // M  — MMU enable
const SCTLR_EL1_C: u64 = 1 << 2; // C  — Data cache enable
const SCTLR_EL1_I: u64 = 1 << 12; // I  — Instruction cache enable

// ── Static page table storage ───────────────────────────────────────────────
// `#[repr(align)]` can only go on structs/enums/unions, not on static arrays
// directly.  We wrap each table in a 4 KiB-aligned struct and access the inner
// array through a helper method.

/// Level 0 page table — 512 entries × 8 bytes = 4 KiB, 4KiB-aligned.
/// Each entry covers 512 GB of virtual address space.
#[repr(C, align(4096))]
struct L0Table {
    entries: [u64; 512],
}

static mut PAGE_TABLE_L0: L0Table = L0Table { entries: [0; 512] };

/// Level 1 page table — 512 entries × 8 bytes = 4 KiB, 4KiB-aligned.
/// Each entry is a 1 GB block descriptor.
#[repr(C, align(4096))]
struct L1Table {
    entries: [u64; 512],
}

static mut PAGE_TABLE_L1: L1Table = L1Table { entries: [0; 512] };

// ── Public interface ────────────────────────────────────────────────────────

/// Set up identity-mapped page tables and enable the MMU + caches.
///
/// Maps the first 4 GB of physical memory:
///
///   L1[0]  0x0000_0000 – 0x3FFF_FFFF  → Device-nGnRnE  (MMIO: UART, GIC, timers)
///   L1[1]  0x4000_0000 – 0x7FFF_FFFF  → Normal WB       (RAM — kernel lives here)
///   L1[2]  0x8000_0000 – 0xBFFF_FFFF  → Normal WB       (additional RAM)
///   L1[3]  0xC000_0000 – 0xFFFF_FFFF  → Normal WB       (additional RAM / MMIO)
///
/// # Safety
///
/// - Must be called **exactly once**, during early boot, before any heap
///   allocation or concurrency is in play.
/// - Modifies system-critical registers (MAIR, TCR, TTBR0, SCTLR).
/// - Reads and writes `static mut` page table arrays.
/// - Caller must guarantee no other CPU core is accessing these tables.
pub unsafe fn init() {
    // ── 1. Zero page tables ──────────────────────────────────────────────
    ptr::write_bytes(PAGE_TABLE_L0.entries.as_mut_ptr(), 0, 512);
    ptr::write_bytes(PAGE_TABLE_L1.entries.as_mut_ptr(), 0, 512);

    let l0 = PAGE_TABLE_L0.entries.as_mut_ptr();
    let l1 = PAGE_TABLE_L1.entries.as_mut_ptr();

    // ── 2. Wire up L0 → L1 ───────────────────────────────────────────────
    // L0 entry 0 points to our L1 table, covering VA 0x0000_0000_0000_0000
    // through 0x0000_007F_FFFF_FFFF (first 512 GB).
    ptr::write_volatile(l0.add(0), (l1 as u64) | TABLE_DESC);

    // ── 3. Populate L1 block entries (identity-mapped, 1 GiB each) ────────
    //   0x0000_0000 — MMIO peripherals (PL011 UART, GIC-400, timers, etc.)
    ptr::write_volatile(l1.add(0), 0x0000_0000u64 | BLOCK_DEVICE);
    //   0x4000_0000 — RAM (kernel image, heap, stacks)
    ptr::write_volatile(l1.add(1), 0x4000_0000u64 | BLOCK_NORMAL);
    //   0x8000_0000 — RAM (extended)
    ptr::write_volatile(l1.add(2), 0x8000_0000u64 | BLOCK_NORMAL);
    //   0xC000_0000 — RAM / MMIO (extended)
    ptr::write_volatile(l1.add(3), 0xC000_0000u64 | BLOCK_NORMAL);

    // ── 4. Configure translation system registers ────────────────────────

    // Invalidate any stale TLB entries from whatever was there before.
    asm!("tlbi vmalle1is", "dsb ish", "isb");

    // MAIR_EL1 — define what AttrIndx values mean in PTEs.
    asm!("msr mair_el1, {}", in(reg) MAIR_EL1_VAL);

    // TCR_EL1 — tell the MMU about our page table geometry and cache policy.
    asm!("msr tcr_el1, {}", in(reg) TCR_EL1_VAL);

    // TTBR0_EL1 — physical address of the L0 page table.
    asm!("msr ttbr0_el1, {}", in(reg) l0 as u64);

    // Drain all writes so the page table walker sees everything.
    asm!("dsb ish", "isb");

    // ── 5. Enable MMU, data cache, and instruction cache ─────────────────
    let mut sctlr: u64;
    asm!("mrs {}, sctlr_el1", out(reg) sctlr);
    sctlr |= SCTLR_EL1_M | SCTLR_EL1_C | SCTLR_EL1_I;
    asm!("msr sctlr_el1, {}", "isb", in(reg) sctlr);

    // The identity map ensures that all currently executing code and data
    // remain accessible at the same addresses — the transition is seamless.
}
