//! Output sinks the progress bar can render to.

use core::fmt;

/// Something a [`ProgressBar`](crate::pb::ProgressBar) can write to.
///
/// Any [`fmt::Write`] implementor can be used (a UART, an RTT channel, a `String`...):
/// implement this trait for it, overriding [`Output::flush`] if your sink is buffered.
///
/// ```
/// use core::fmt;
/// use progress_bar::Output;
///
/// struct Uart;
///
/// impl fmt::Write for Uart {
///     fn write_str(&mut self, s: &str) -> fmt::Result {
///         // send `s` over the wire
///         Ok(())
///     }
/// }
///
/// impl Output for Uart {}
/// ```
///
/// If your sink implements [`embedded_io::Write`](https://docs.rs/embedded-io) instead,
/// wrap it in `EmbeddedIo` (requires the `embedded-io` feature).
pub trait Output: fmt::Write {
    /// Whether this sink supports ANSI styling and cursor movement.
    ///
    /// Defaults to `true`. A plain sink receives log lines and a final progress
    /// snapshot instead of live redraws. This is checked when the bar is created.
    fn supports_ansi(&self) -> bool {
        true
    }

    /// Flushes buffered output, called after each full redraw of the bar.
    fn flush(&mut self) {}
}

#[cfg(feature = "std")]
impl Output for std::string::String {}

/// Writes to the process' standard output. This is the default output.
///
/// It goes through `print!` rather than `io::stdout()`, so that `cargo test` captures the output.
#[cfg(feature = "std")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Stdout;

#[cfg(feature = "std")]
impl fmt::Write for Stdout {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        std::print!("{s}");
        Ok(())
    }

    // A single `print!` takes the stdout lock once, so a line can't be interleaved with other threads' output.
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> fmt::Result {
        std::print!("{args}");
        Ok(())
    }
}

#[cfg(feature = "std")]
impl Output for Stdout {
    fn supports_ansi(&self) -> bool {
        terminal_supports_ansi(&std::io::stdout())
    }

    fn flush(&mut self) {
        use std::io::Write;
        let _ = std::io::stdout().flush();
    }
}

/// Returns whether `stream` is a terminal and `TERM` is not `dumb`.
///
/// On targets without terminals, such as `wasm32-unknown-unknown`, `is_terminal` returns `false`.
#[cfg(all(feature = "std", not(windows)))]
pub(crate) fn terminal_supports_ansi(stream: &impl std::io::IsTerminal) -> bool {
    stream.is_terminal() && std::env::var_os("TERM").as_deref() != Some(std::ffi::OsStr::new("dumb"))
}

#[cfg(all(feature = "std", windows))]
pub(crate) fn terminal_supports_ansi(stream: &(impl std::os::windows::io::AsHandle + std::io::IsTerminal)) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Console::{
        ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, SetConsoleMode,
    };

    let handle = stream.as_handle().as_raw_handle();
    let mut mode = 0;
    // The stream owns the borrowed handle, and `mode` is writable for the duration of the call.
    if unsafe { GetConsoleMode(handle, &mut mode) } == 0 {
        // Rust also recognizes MSYS/Cygwin terminal pipes, which already interpret ANSI.
        return stream.is_terminal();
    }

    let ansi_mode = mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
    // Keep all existing console flags. Leave ANSI enabled since the console is shared with the host.
    mode == ansi_mode || unsafe { SetConsoleMode(handle, ansi_mode) != 0 }
}

/// Adapter rendering to any [`embedded_io::Write`] implementor (UARTs from most embedded HALs).
///
/// The bar can't detect whether the other end is a terminal, so it always uses ANSI sequences.
/// A write error interrupts the current line, and a flush error is ignored, because [`Output::flush`]
/// can't report it.
///
/// ```
/// use progress_bar::{pb::ProgressBar, EmbeddedIo, NoClock};
///
/// let mut buf = [0u8; 256];
/// let mut progress_bar = ProgressBar::<_, _, &str>::with_output(10, EmbeddedIo(&mut buf[..]), NoClock);
/// progress_bar.inc();
/// ```
#[cfg(feature = "embedded-io")]
#[derive(Debug, Default, Clone, Copy)]
pub struct EmbeddedIo<T>(pub T);

#[cfg(feature = "embedded-io")]
impl<T> EmbeddedIo<T> {
    /// Returns the wrapped writer.
    pub fn into_inner(self) -> T {
        self.0
    }
}

#[cfg(feature = "embedded-io")]
impl<T: embedded_io::Write> fmt::Write for EmbeddedIo<T> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.write_all(s.as_bytes()).map_err(|_| fmt::Error)
    }
}

#[cfg(feature = "embedded-io")]
impl<T: embedded_io::Write> Output for EmbeddedIo<T> {
    fn flush(&mut self) {
        let _ = self.0.flush();
    }
}

#[cfg(all(test, feature = "embedded-io"))]
mod tests {
    use super::*;
    use crate::{pb::ProgressBar, NoClock};

    #[test]
    fn embedded_io_output() {
        let mut buf = [0u8; 256];
        let mut progress_bar = ProgressBar::<_, _, &str>::with_output(4, EmbeddedIo(&mut buf[..]), NoClock);
        progress_bar.set_width(4);
        progress_bar.inc();
        let remaining = progress_bar.into_output().into_inner().len();
        let written = core::str::from_utf8(&buf[..256 - remaining]).unwrap();
        assert!(written.ends_with(" [>   ] 1/4\n\x1B[1A"));
    }
}
