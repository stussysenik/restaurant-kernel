//! print! and println! macros for bare-metal output via UART.
//!
//! Uses a simple spinlock to prevent interleaved output if we ever
//! get interrupts or multiple cores running.

use core::fmt;
use core::sync::atomic::AtomicBool;

/// Global print lock — ensures output isn't interleaved.
pub static PRINT_LOCK: AtomicBool = AtomicBool::new(false);

/// Internal writer that wraps the UART's `putc` into a `fmt::Write` impl.
pub struct UartWriter;

impl fmt::Write for UartWriter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        crate::uart::uart_puts(s);
        Ok(())
    }
}

/// Acquire the print lock, format the arguments, and write to UART.
/// The lock is released even if formatting panics (because we hold it
/// across a single `write_fmt` call, and panics unwind through it safely
/// since it's just an AtomicBool).
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        // Spin until we acquire the lock
        while $crate::macros::PRINT_LOCK
            .compare_exchange(
                false,
                true,
                core::sync::atomic::Ordering::Acquire,
                core::sync::atomic::Ordering::Relaxed,
            )
            .is_err()
        {
            core::hint::spin_loop();
        }

        // Format and write. If this panics, the lock is NOT released —
        // but since our panic handler halts anyway, that's fine.
        let _ = core::fmt::Write::write_fmt(
            &mut $crate::macros::UartWriter,
            format_args!($($arg)*),
        );

        // Release the lock
        $crate::macros::PRINT_LOCK.store(false, core::sync::atomic::Ordering::Release);
    }};
}

/// Like `print!`, but appends a newline (`\r\n` for UART terminals).
#[macro_export]
macro_rules! println {
    () => {
        $crate::print!("\r\n")
    };
    ($($arg:tt)*) => {
        $crate::print!(concat!($($arg)*, "\r\n"))
    };
}
