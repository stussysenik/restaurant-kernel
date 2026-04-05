//! board.rs — Board-specific constants for the QEMU `virt` machine.
//!
//! The QEMU `virt` platform for AArch64 maps its peripherals at fixed MMIO
//! addresses. This module collects those addresses and other board-level
//! constants in one place so the rest of the kernel stays board-agnostic.
//!
//! References:
//!   • QEMU source: hw/arm/virt.c
//!   • ARM Base Platform Architecture (ARM BSA)

// ---------------------------------------------------------------------------
// Memory layout
// ---------------------------------------------------------------------------

/// Physical address where QEMU loads the `-kernel` binary (ELF entry point).
/// Must match the `BASE_ADDRESS` in `aarch64-qemu.ld`.
pub const KERNEL_LOAD_ADDR: u64 = 0x4020_0000;

/// Base of the DRAM region on the virt machine.
pub const DRAM_START: u64 = 0x4000_0000;

/// Default RAM size (when QEMU is invoked with `-m 512M`).
pub const DRAM_SIZE: u64 = 0x2000_0000; // 512 MiB

/// End of DRAM.
pub const DRAM_END: u64 = DRAM_START + DRAM_SIZE;

// ---------------------------------------------------------------------------
// MMIO peripherals
// ---------------------------------------------------------------------------

/// Base address of the MMIO peripheral range on the virt machine.
pub const MMIO_BASE: u64 = 0x0900_0000;

/// PL011 UART0 — the primary serial console.
/// QEMU wires this up so that `-nographic` maps it to stdio.
pub const UART0_BASE: u64 = 0x0900_0000;

/// PL011 UART1 — second serial port (unused for now).
pub const UART1_BASE: u64 = 0x0900_1000;

/// Generic Interrupt Controller (GIC-400 / GICv2 on virt) — Distributor.
pub const GICD_BASE: u64 = 0x0800_0000;

/// GIC — CPU Interface.
pub const GICC_BASE: u64 = 0x0801_0000;

/// GIC Virtual Interface (for future VGIC support).
pub const GICH_BASE: u64 = 0x0803_0000;

/// GIC Virtual CPU Interface.
pub const GICV_BASE: u64 = 0x0804_0000;

// ---------------------------------------------------------------------------
// System timers
// ---------------------------------------------------------------------------

/// ARM Generic Timer frequency (commonly 62.5 MHz on QEMU virt).
/// The actual frequency is read from CNTFRQ_EL0 at runtime, but we provide
/// a fallback default.
pub const TIMER_FREQUENCY: u64 = 62_500_000;

// ---------------------------------------------------------------------------
// PL011 UART register offsets (from UART base)
// ---------------------------------------------------------------------------

pub mod pl011 {
    /// Data Register — read/write bytes here.
    pub const DR: u64 = 0x000;

    /// Receive Status / Error Clear Register.
    pub const RSR: u64 = 0x004;

    /// Flag Register (TXFF, RXFE, etc.).
    pub const FR: u64 = 0x018;

    /// Flag Register bit: TX FIFO full.
    pub const FR_TXFF: u32 = 1 << 5;

    /// Flag Register bit: RX FIFO empty.
    pub const FR_RXFE: u32 = 1 << 4;

    /// Flag Register bit: UART busy.
    pub const FR_BUSY: u32 = 1 << 3;

    /// Integer Baud Rate Divisor.
    pub const IBRD: u64 = 0x024;

    /// Fractional Baud Rate Divisor.
    pub const FBRD: u64 = 0x028;

    /// Line Control Register (data bits, parity, FIFO enable).
    pub const LCR_H: u64 = 0x02C;

    /// LCR_H: Enable FIFOs.
    pub const LCR_H_FEN: u32 = 1 << 4;

    /// LCR_H: 8-bit word length.
    pub const LCR_H_WLEN_8: u32 = 0b11 << 5;

    /// Control Register (TX enable, RX enable, UART enable).
    pub const CR: u64 = 0x030;

    /// CR: UART enable.
    pub const CR_UARTEN: u32 = 1 << 0;

    /// CR: Transmit enable.
    pub const CR_TXE: u32 = 1 << 8;

    /// CR: Receive enable.
    pub const CR_RXE: u32 = 1 << 9;

    /// Interrupt FIFO Level Select.
    pub const IFLS: u64 = 0x034;

    /// Interrupt Mask Set/Clear.
    pub const IMSC: u64 = 0x038;

    /// Raw Interrupt Status.
    pub const RIS: u64 = 0x03C;

    /// Masked Interrupt Status.
    pub const MIS: u64 = 0x040;

    /// Interrupt Clear.
    pub const ICR: u64 = 0x044;

    /// DMA Control.
    pub const DMACR: u64 = 0x048;
}

// ---------------------------------------------------------------------------
// Page-table constants
// ---------------------------------------------------------------------------

/// Granule size for 4 KiB pages (but we use 1 GiB block mappings for the
/// initial identity map — see `memory.rs`).
pub const PAGE_SIZE_4K: u64 = 0x1000;

/// Granule size for 1 GiB block entries (level 1 with 4 KiB granule).
pub const BLOCK_SIZE_1G: u64 = 1 << 30;

/// Number of entries in a single level of the translation table (4 KiB
/// granule → 512 entries at each level).
pub const TABLE_ENTRIES: usize = 512;

// ---------------------------------------------------------------------------
// Boot-core MPIDR
// ---------------------------------------------------------------------------

/// The `MPIDR_EL1` value of the primary CPU that should execute the kernel.
/// On the QEMU virt machine, CPU 0 reports affinity 0x0.
/// All secondary CPUs should be parked in a WFE loop.
pub const BOOT_CPU_MPIDR: u64 = 0x0;
