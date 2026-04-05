//! PL011 UART driver for the QEMU `virt` machine.
//!
//! The QEMU virt platform maps a PL011 UART at `0x0900_0000`.
//! On real MediaTek hardware (Ulefone), the UART base and clock
//! would differ — this module is isolated so it can be ported.

use core::ptr::{read_volatile, write_volatile};

// ---------------------------------------------------------------------------
// Board constants
// ---------------------------------------------------------------------------

/// MMIO base for the PL011 on QEMU virt.
pub const UART_BASE: usize = 0x0900_0000;

/// Input clock frequency (Hz). QEMU virt defaults to 24 MHz.
const UART_CLOCK_HZ: u32 = 24_000_000;

/// Desired baud rate.
const BAUD_RATE: u32 = 115_200;

// ---------------------------------------------------------------------------
// PL011 register offsets (from UART_BASE)
// ---------------------------------------------------------------------------

const DR: usize = 0x000; // Data Register
const _RSR_ECR: usize = 0x004; // Receive Status / Error Clear
const _FR: usize = 0x018; // Flag Register (read)
const _ILPR: usize = 0x020; // IrDA Low-Power Counter
const IBRD: usize = 0x024; // Integer Baud Rate Divisor
const FBRD: usize = 0x028; // Fractional Baud Rate Divisor
const LCR_H: usize = 0x02C; // Line Control Register
const CR: usize = 0x030; // Control Register
const _IFLS: usize = 0x034; // Interrupt FIFO Level Select
const _IMSC: usize = 0x038; // Interrupt Mask Set/Clear
const _RIS: usize = 0x03C; // Raw Interrupt Status
const _MIS: usize = 0x040; // Masked Interrupt Status
const ICR: usize = 0x044; // Interrupt Clear Register
const _DMACR: usize = 0x048; // DMA Control Register

// ---------------------------------------------------------------------------
// Flag Register bits
// ---------------------------------------------------------------------------

const FR_TXFF: u32 = 1 << 5; // TX FIFO full
const FR_RXFE: u32 = 1 << 4; // RX FIFO empty

// ---------------------------------------------------------------------------
// Control Register bits
// ---------------------------------------------------------------------------

const CR_UARTEN: u32 = 1 << 0; // UART enable
const CR_TXE: u32 = 1 << 8; // Transmit enable
const CR_RXE: u32 = 1 << 9; // Receive enable

// ---------------------------------------------------------------------------
// Line Control Register bits
// ---------------------------------------------------------------------------

const LCR_H_FEN: u32 = 1 << 4; // Enable FIFOs
const LCR_H_WLEN_8BIT: u32 = 0b11 << 5; // 8-bit word length

// ---------------------------------------------------------------------------
// Internal helpers — volatile register access
// ---------------------------------------------------------------------------

#[inline(always)]
fn reg_read(offset: usize) -> u32 {
    unsafe { read_volatile((UART_BASE + offset) as *const u32) }
}

#[inline(always)]
fn reg_write(offset: usize, value: u32) {
    unsafe { write_volatile((UART_BASE + offset) as *mut u32, value) }
}

/// Spin until the TX FIFO has room for another byte.
#[inline(always)]
fn wait_tx_ready() {
    while reg_read(_FR) & FR_TXFF != 0 {
        core::hint::spin_loop();
    }
}

/// Spin until the RX FIFO has at least one byte.
#[inline(always)]
fn wait_rx_ready() {
    while reg_read(_FR) & FR_RXFE != 0 {
        core::hint::spin_loop();
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Initialize the PL011 UART.
///
/// On QEMU virt the UART is already usable at power-on, but we program
/// the divisor and format registers anyway so the code is realistic and
/// portable to real hardware.
pub fn init() {
    // 1. Disable UART while we configure it.
    reg_write(CR, 0);

    // 2. Clear pending interrupts.
    reg_write(ICR, 0x7FF);

    // 3. Set baud rate divisor.
    //    BAUDDIV = UART_CLOCK_HZ / (16 * BAUD_RATE)
    //    Integer part   → IBRD
    //    Fractional part → FBRD = ((fraction * 64) + 0.5)
    let baud_divisor: f64 = UART_CLOCK_HZ as f64 / (16.0 * BAUD_RATE as f64);
    let int_div = baud_divisor as u32;
    let frac_div = ((baud_divisor - int_div as f64) * 64.0 + 0.5) as u32;

    reg_write(IBRD, int_div);
    reg_write(FBRD, frac_div);

    // 4. Configure line: 8 data bits, no parity, 1 stop bit, enable FIFOs.
    reg_write(LCR_H, LCR_H_WLEN_8BIT | LCR_H_FEN);

    // 5. Mask all interrupts (we poll, no IRQ handling yet).
    reg_write(_IMSC, 0);

    // 6. Enable UART, TX, and RX.
    reg_write(CR, CR_UARTEN | CR_TXE | CR_RXE);
}

/// Transmit a single byte. Blocks until the TX FIFO has room.
#[inline(always)]
pub fn putc(c: u8) {
    wait_tx_ready();
    reg_write(DR, c as u32);
}

/// Transmit a `\0`-terminated byte string.
pub fn puts(s: &[u8]) {
    for &byte in s {
        if byte == 0 {
            break;
        }
        // Translate `\n` → `\r\n` so newlines render on terminals.
        if byte == b'\n' {
            putc(b'\r');
        }
        putc(byte);
    }
}

/// Receive a single byte. Blocks until data is available in the RX FIFO.
pub fn getc() -> u8 {
    wait_rx_ready();
    reg_read(DR) as u8
}

/// Flush the transmit FIFO (wait until the TX FIFO and shift register
/// are both empty). Useful before powering off or resetting.
pub fn flush() {
    // PL011 Flag Register bit 7 (TXFE) indicates TX FIFO empty,
    // and bit 3 (BUSY) indicates the UART is still transmitting.
    const FR_TXFE: u32 = 1 << 7;
    const FR_BUSY: u32 = 1 << 3;
    loop {
        let fr = reg_read(_FR);
        if fr & FR_BUSY == 0 && fr & FR_TXFE != 0 {
            break;
        }
        core::hint::spin_loop();
    }
}
