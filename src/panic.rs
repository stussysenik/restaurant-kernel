//! panic.rs — Global panic handler for the restaurant-kernel.
//!
//! On panic we dump the location and message to the PL011 UART,
//! then spin forever. No unwinding, no heap, no std.

use core::panic::PanicInfo;

/// Low-level write to the PL011 Data Register (QEMU virt @ 0x0900_0000).
/// We inline this so the panic handler is self-contained —
/// we can't rely on higher-level abstractions during a panic.
#[inline(always)]
fn uart_putc(c: u8) {
    const UART0_BASE: usize = 0x0900_0000;
    const UART0_DR: usize = UART0_BASE;

    // Safety: We're writing to a known MMIO address. In a panic context
    // this is acceptable — worst case the character is dropped.
    unsafe {
        core::ptr::write_volatile(UART0_DR as *mut u8, c);
    }
}

/// Write a byte slice to UART, character by character.
fn uart_write_bytes(s: &[u8]) {
    for &byte in s {
        if byte == b'\n' {
            uart_putc(b'\r');
        }
        uart_putc(byte);
    }
}

/// Write a `&str` to UART.
fn uart_write_str(s: &str) {
    uart_write_bytes(s.as_bytes());
}

/// Format a `usize` as hexadecimal and write it out.
fn uart_write_hex(value: usize) {
    const HEX: &[u8; 16] = b"0123456789abcdef";

    uart_write_str("0x");
    if value == 0 {
        uart_putc(b'0');
        return;
    }

    // Find the highest nibble that's set so we don't print leading zeros.
    let mut started = false;
    let mut shift: i32 = (core::mem::size_of::<usize>() as i32 * 4) - 4;
    while shift >= 0 {
        let nibble = ((value >> shift as usize) & 0xF) as u8;
        if nibble != 0 || started {
            uart_putc(HEX[nibble as usize]);
            started = true;
        }
        shift -= 4;
    }
}

/// Spin forever — used after we finish dumping the panic info.
fn halt() -> ! {
    loop {
        // WFI saves power on real hardware; on QEMU it's a hint.
        core::hint::spin_loop();
        // Also do a WFE so we don't spin-hot on real silicon.
        unsafe {
            core::arch::asm!("wfe");
        }
    }
}

/// The global panic handler. The Rust compiler requires exactly one of these
/// in a `#![no_std]` binary.
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // Visual separator so it stands out on the serial console.
    uart_write_str("\n\n");
    uart_write_str("╔══════════════════════════════════════════════════╗\n");
    uart_write_str("║                 KERNEL PANIC                    ║\n");
    uart_write_str("╚══════════════════════════════════════════════════╝\n\n");

    // Print the file and line if available.
    if let Some(loc) = info.location() {
        uart_write_str("  Location: ");
        uart_write_str(loc.file());
        uart_write_str(":");
        uart_write_hex(loc.line() as usize);
        uart_write_str("\n");
    }

    // Print the panic message if there is one.
    // `PanicInfo::message()` returns a `PanicMessage`; `as_str()` yields
    // `Some(&str)` when the panic was created with a literal format string.
    if let Some(msg) = info.message().as_str() {
        uart_write_str("  Message:  ");
        uart_write_str(msg);
        uart_write_str("\n");
    }

    uart_write_str("\n  Halting CPU.\n\n");

    halt()
}
