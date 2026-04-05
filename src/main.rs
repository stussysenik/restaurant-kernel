//! restaurant-kernel/src/main.rs — Boot entry point and kernel main
//!
//! This is the first code that runs. The boot assembly in `global_asm!`
//! handles EL transitions, stack setup, and BSS zeroing, then jumps to
//! `kernel_main()`.
//!
//! Build:  `cargo build`
//! Run:    `qemu-system-aarch64 -M virt -cpu cortex-a57 -m 512M \
//!           -kernel target/aarch64-unknown-none/debug/restaurant-kernel -nographic`

#![no_std]
#![no_main]

mod board;
mod exceptions;
mod macros;
mod memory;
mod panic;

// ---------------------------------------------------------------------------
// UART module wiring
// ---------------------------------------------------------------------------
// The file `uart.rs` defines `pub fn puts(&[u8])`, but the `print!`/`println!`
// macros (in macros.rs) expect `crate::uart::uart_puts(&str)`.  We load the
// source file under an internal name and re-export everything through a
// hand-written `pub mod uart` that also provides the &str wrapper.

#[path = "uart.rs"]
mod uart_impl;

pub mod uart {
    //! Re-exported UART driver + the `&str` wrapper consumed by the macros.

    pub use crate::uart_impl::*;

    /// Print a Rust `&str` to the UART.
    /// The `print!` / `println!` macros call this via `crate::uart::uart_puts`.
    pub fn uart_puts(s: &str) {
        crate::uart_impl::puts(s.as_bytes());
    }
}

use core::arch::global_asm;

// ═══════════════════════════════════════════════════════════════════════════
// Boot assembly
// ═══════════════════════════════════════════════════════════════════════════
//
// QEMU's `-kernel` flag loads the ELF and jumps to the entry point (`_start`).
// The machine typically starts cores at EL2 (or EL1 if using `-machine
// virtualization=off`).  We:
//
//   1. Park all secondary CPUs (MPIDR Aff0 != 0) in a WFE loop.
//   2. If at EL2, configure HCR_EL2 and ERET down to EL1.
//   3. Set up the stack pointer at `__stack_top`.
//   4. Zero `.bss` (`__bss_start` … `__bss_end`).
//   5. Branch to the Rust function `kernel_main`.

global_asm!(
    //         ── Place in the .text.boot section (first in the ELF) ──
    ".section .text.boot",
    ".globl _start",
    "",
    "_start:",
    "    // ── Park secondary CPUs ────────────────────────────────────",
    "    // Only CPU 0 (MPIDR.Aff0 == 0) may proceed.",
    "    mrs     x0, mpidr_el1",
    "    and     x0, x0, #0xFF",
    "    cbz     x0, 2f",
    "",
    "    // Secondary: spin forever on WFE.",
    "1:  wfe",
    "    b       1b",
    "",
    "2:  // ── Boot CPU — check current exception level ──────────────",
    "    mrs     x0, CurrentEL",
    "    lsr     x0, x0, #2          // EL is in bits [3:2]",
    "    cmp     x0, #2",
    "    b.lt    4f                   // already at EL1, skip EL2 setup",
    "",
    "    // ── Configure EL2 before dropping to EL1 ─────────────────",
    "    // HCR_EL2.RW = 1 → EL1 will execute in AArch64 (not AArch32).",
    "    mov     x0, #(1 << 31)",
    "    msr     hcr_el2, x0",
    "",
    "    // Allow EL1 to access the physical timer registers.",
    "    mrs     x0, cnthctl_el2",
    "    orr     x0, x0, #3          // EL1PCEN + EL1PCTEN",
    "    msr     cnthctl_el2, x0",
    "",
    "    // No virtual offset for the counter.",
    "    msr     cntvoff_el2, xzr",
    "",
    "    // ── SPSR_EL2: what EL1 will look like after ERET ─────────",
    "    //   M[3:0] = 0101   → EL1h (SP_EL1)",
    "    //   A=1, I=1, F=1   → mask SError, IRQ, FIQ on entry",
    "    //   D=1              → mask debug exceptions",
    "    //   = 0x3C5",
    "    mov     x0, #0x3C5",
    "    msr     spsr_el2, x0",
    "",
    "    // ELR_EL2: where ERET will jump to (our EL1 label).",
    "    adr     x0, 4f",
    "    msr     elr_el2, x0",
    "",
    "    // ── ERET: leave EL2, enter EL1 ───────────────────────────",
    "    eret",
    "",
    "4:  // ── Now running at EL1 ───────────────────────────────────",
    "    // Set up the stack.  The linker script defines __stack_top",
    "    // just past .bss (+ 256 KiB guard).",
    "    ldr     x0, =__stack_top",
    "    mov     sp, x0",
    "",
    "    // ── Zero .bss ────────────────────────────────────────────",
    "    ldr     x0, =__bss_start",
    "    ldr     x1, =__bss_end",
    "",
    "5:  cmp     x0, x1",
    "    b.ge    6f",
    "    str     xzr, [x0], #8",
    "    b       5b",
    "",
    "6:  // ── Branch to Rust ───────────────────────────────────────",
    "    bl      kernel_main",
    "",
    "    // kernel_main is `-> !`, but halt just in case.",
    "7:  wfe",
    "    b       7b",
);

// ═══════════════════════════════════════════════════════════════════════════
// kernel_main — the Rust entry point
// ═══════════════════════════════════════════════════════════════════════════

/// Main kernel function.  Called by `_start` after the boot assembly has
/// finished EL transition, stack setup, and BSS zeroing.  Never returns.
#[no_mangle]
pub extern "C" fn kernel_main() -> ! {
    // ── Phase 1: Serial console ─────────────────────────────────────────
    // Bring up the PL011 UART first so every subsequent step can log.
    uart::init();

    print!("\r\n");
    println!("╔════════════════════════════════════════════════╗");
    println!("║            Restaurant Kernel v0.1.0           ║");
    println!("║            AArch64  •  Rust  •  Bare Metal     ║");
    println!("║            Target: QEMU virt (Cortex-A57)      ║");
    println!("╚════════════════════════════════════════════════╝");
    print!("\r\n");

    // ── Phase 2: Exception vectors ───────────────────────────────────────
    println!("[boot] Installing exception vector table...");
    unsafe {
        exceptions::init();
    }
    println!("[boot] VBAR_EL1 set — 16 exception vectors active");
    print!("\r\n");

    // ── Phase 3: Memory management ──────────────────────────────────────
    println!("[boot] Building identity-mapped page tables...");
    unsafe {
        memory::init();
    }
    println!("[boot] MMU online  — 4 GiB identity-mapped (1 GiB blocks)");
    println!("[boot] L1 d-cache + i-cache enabled");
    print!("\r\n");

    // ── Phase 4: Done ───────────────────────────────────────────────────
    println!("All systems operational. Entering idle loop.");
    print!("\r\n");

    // Sit here quietly.  On real silicon `wfe` saves power by waiting
    // for an event (interrupt, etc.).  On QEMU it's essentially a hint.
    loop {
        unsafe {
            core::arch::asm!("wfe");
        }
    }
}
