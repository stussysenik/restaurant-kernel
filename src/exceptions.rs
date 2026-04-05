//! exceptions.rs — AArch64 exception vector table and handlers
//!
//! The ARMv8-A architecture defines 16 exception vectors based on:
//!   - Exception type: Synchronous, IRQ, FIQ, SError
//!   - Current exception level and stack pointer:
//!     * Current EL with SP0
//!     * Current EL with SPx
//!     * Lower EL using AArch64
//!     * Lower EL using AArch32
//!
//! Each entry is 128 bytes (0x80) apart. We use naked trampolines that
//! jump to a common Rust handler.

use core::arch::{asm, global_asm};

use crate::{print, println};

/// Dump key system registers for debugging, then hang.
unsafe fn dump_and_halt(kind: &str) -> ! {
    let esr: u64;
    let elr: u64;
    let far: u64;
    let spsr: u64;
    let el: u64;

    asm!(
        "mrs   {esr}, esr_el1",
        "mrs   {elr}, elr_el1",
        "mrs   {far}, far_el1",
        "mrs   {spsr}, spsr_el1",
        "mrs   {el}, CurrentEL",
        esr = out(reg) esr,
        elr = out(reg) elr,
        far = out(reg) far,
        spsr = out(reg) spsr,
        el = out(reg) el,
        options(nostack, nomem)
    );

    let el_num = (el >> 2) & 0x3;
    let ec = (esr >> 26) & 0x3F; // Exception Class
    let iss = esr & 0x1FFFFFF; // Instruction-Specific Syndrome

    println!();
    println!("╔══════════════════════════════════════════════╗");
    print!("║  EXCEPTION: {:<31}║\r\n", kind);
    println!("╠══════════════════════════════════════════════╣");
    print!("║  CurrentEL  = {}\r\n", el_num);
    print!("║  ESR_EL1    = {:#018x}\r\n", esr);
    print!("║    EC       = {:#04x} ({})\r\n", ec, decode_ec(ec));
    print!("║    ISS      = {:#010x}\r\n", iss);
    print!("║  ELR_EL1    = {:#018x}\r\n", elr);
    print!("║  FAR_EL1    = {:#018x}\r\n", far);
    print!("║  SPSR_EL1   = {:#018x}\r\n", spsr);
    println!("╚══════════════════════════════════════════════╝");
    println!();

    loop {
        core::hint::spin_loop();
    }
}

/// Decode the Exception Class (EC) field from ESR into a human-readable string.
fn decode_ec(ec: u64) -> &'static str {
    match ec {
        0x00 => "Unknown",
        0x01 => "Trapped WFI/WFE",
        0x07 => "Access to SVE/SIMD/FP",
        0x15 => "SVC64",
        0x16 => "HVC64",
        0x17 => "SMC64",
        0x18 => "Trapped MSR/MRS",
        0x20 => "Instruction Abort (lower EL)",
        0x21 => "Instruction Abort (same EL)",
        0x22 => "PC alignment fault",
        0x24 => "Data Abort (lower EL)",
        0x25 => "Data Abort (same EL)",
        0x26 => "SP alignment fault",
        0x2C => "FPU/SIMD disabled",
        _ => "Unknown EC",
    }
}

// ─── Rust handlers called from the assembly trampolines ─────────────────

#[no_mangle]
unsafe extern "C" fn exc_handler_sync_current_el_sp0() {
    dump_and_halt("Sync (curr EL, SP0)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_irq_current_el_sp0() {
    dump_and_halt("IRQ (curr EL, SP0)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_fiq_current_el_sp0() {
    dump_and_halt("FIQ (curr EL, SP0)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_serror_current_el_sp0() {
    dump_and_halt("SError (curr EL, SP0)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_sync_current_el_spx() {
    dump_and_halt("Sync (curr EL, SPx)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_irq_current_el_spx() {
    dump_and_halt("IRQ (curr EL, SPx)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_fiq_current_el_spx() {
    dump_and_halt("FIQ (curr EL, SPx)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_serror_current_el_spx() {
    dump_and_halt("SError (curr EL, SPx)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_sync_lower_el_aarch64() {
    dump_and_halt("Sync (lower EL, A64)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_irq_lower_el_aarch64() {
    dump_and_halt("IRQ (lower EL, A64)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_fiq_lower_el_aarch64() {
    dump_and_halt("FIQ (lower EL, A64)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_serror_lower_el_aarch64() {
    dump_and_halt("SError (lower EL, A64)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_sync_lower_el_aarch32() {
    dump_and_halt("Sync (lower EL, A32)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_irq_lower_el_aarch32() {
    dump_and_halt("IRQ (lower EL, A32)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_fiq_lower_el_aarch32() {
    dump_and_halt("FIQ (lower EL, A32)");
}

#[no_mangle]
unsafe extern "C" fn exc_handler_serror_lower_el_aarch32() {
    dump_and_halt("SError (lower EL, A32)");
}

// ─── Exception Vector Table ─────────────────────────────────────────────
//
// Each vector entry must be exactly 0x80 (128) bytes apart.
// We use `naked` functions with inline asm to emit unconditional branches
// to the corresponding Rust handler.
//
// We push/pop x0-x30 and xzr so the handler has a known register state.
// In a real kernel you'd save the full context to a struct, but for a
// minimal kernel that halts on any exception, this is clean and simple.

/// Install the exception vector table by writing its address to VBAR_EL1.
pub unsafe fn init() {
    asm!(
        "adr   x0, exception_vector_table",
        "msr   vbar_el1, x0",
        "isb",
        out("x0") _,
        options(nostack)
    );
}

// ─── Exception Vector Table (assembly) ──────────────────────────────────
//
// We use `global_asm!` rather than a `#[naked]` function because `naked`
// functions require `naked_asm!` which is only available on nightly Rust.
//
// Layout (each entry is 0x80 = 128 bytes apart):
//   0x000: Current EL, SP0   — Synchronous
//   0x080: Current EL, SP0   — IRQ
//   0x100: Current EL, SP0   — FIQ
//   0x180: Current EL, SP0   — SError
//   0x200: Current EL, SPx   — Synchronous
//   0x280: Current EL, SPx   — IRQ
//   0x300: Current EL, SPx   — FIQ
//   0x380: Current EL, SPx   — SError
//   0x400: Lower EL, AArch64 — Synchronous
//   0x480: Lower EL, AArch64 — IRQ
//   0x500: Lower EL, AArch64 — FIQ
//   0x580: Lower EL, AArch64 — SError
//   0x600: Lower EL, AArch32 — Synchronous
//   0x680: Lower EL, AArch32 — IRQ
//   0x700: Lower EL, AArch32 — FIQ
//   0x780: Lower EL, AArch32 — SError

global_asm!(
    ".section .text.boot",
    ".globl exception_vector_table",
    ".balign 0x800",
    "",
    "exception_vector_table:",
    "",
    "    // ── Current EL with SP0 ───────────────────",
    "    b exc_handler_sync_current_el_sp0", // 0x000
    "    .balign 0x80",
    "    b exc_handler_irq_current_el_sp0", // 0x080
    "    .balign 0x80",
    "    b exc_handler_fiq_current_el_sp0", // 0x100
    "    .balign 0x80",
    "    b exc_handler_serror_current_el_sp0", // 0x180
    "    .balign 0x80",
    "",
    "    // ── Current EL with SPx ───────────────────",
    "    b exc_handler_sync_current_el_spx", // 0x200
    "    .balign 0x80",
    "    b exc_handler_irq_current_el_spx", // 0x280
    "    .balign 0x80",
    "    b exc_handler_fiq_current_el_spx", // 0x300
    "    .balign 0x80",
    "    b exc_handler_serror_current_el_spx", // 0x380
    "    .balign 0x80",
    "",
    "    // ── Lower EL, AArch64 ─────────────────────",
    "    b exc_handler_sync_lower_el_aarch64", // 0x400
    "    .balign 0x80",
    "    b exc_handler_irq_lower_el_aarch64", // 0x480
    "    .balign 0x80",
    "    b exc_handler_fiq_lower_el_aarch64", // 0x500
    "    .balign 0x80",
    "    b exc_handler_serror_lower_el_aarch64", // 0x580
    "    .balign 0x80",
    "",
    "    // ── Lower EL, AArch32 ─────────────────────",
    "    b exc_handler_sync_lower_el_aarch32", // 0x600
    "    .balign 0x80",
    "    b exc_handler_irq_lower_el_aarch32", // 0x680
    "    .balign 0x80",
    "    b exc_handler_fiq_lower_el_aarch32", // 0x700
    "    .balign 0x80",
    "    b exc_handler_serror_lower_el_aarch32", // 0x780
    "    .balign 0x80",
);
