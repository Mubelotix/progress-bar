use crate::clock::Clock;
use crate::eta::Remaining;
pub use crate::eta::EtaData;
use crate::output::Output;
use crate::style::*;
use crate::text::{write_decimal, write_filled, write_sized, write_spaces};
use core::cell::{Cell, RefCell};
use core::fmt::{self, Write};
use core::time::Duration;

#[cfg(feature = "std")]
use crate::{clock::StdClock, output::Stdout};

macro_rules! define_progress_bar {
    ($($generics:tt)*) => {
        /// A terminal progress bar.
        ///
        /// It renders to an [`Output`] (stdout by default) and uses a [`Clock`] for ETA estimation.
        /// Use [`ProgressBar::with_output`] to render somewhere else, e.g. a UART on `no_std` targets.
        ///
        /// The action text is stored as an `A`, so the caller decides how it is allocated: a `String`
        /// by default with `std`, or e.g. a `&'static str` or a `heapless::String` without allocator.
        pub struct ProgressBar<$($generics)*> {
            max: usize,
            progress: usize,
            width: usize,
            action: Option<A>,
            action_color: Color,
            action_style: Style,
            progress_style: ProgressStyle,
            action_width: usize,
            eta: Option<EtaData>,
            eta_color: Option<Color>,
            eta_style: Option<Style>,
            eta_update_period: Duration,
            colors: bool,
            ansi: bool,
            output: RefCell<W>,
            clock: C,
            redraw_period: Duration,
            /// When the bar was last drawn, if a redraw period is set.
            last_redraw: Cell<Option<Duration>>,
            /// Inclusive progress bounds that produce the last line. Reversed means invalid.
            bounds: Cell<(usize, usize)>,
            last_eta: Cell<Option<Remaining>>,
            pending: Cell<bool>,
        }
    };
}

/// Colors are enabled by default, unless disabled by the `NO_COLOR` environment variable.
///
/// See <https://no-color.org/>: colors are disabled when `NO_COLOR` is present and not empty.
fn default_colors() -> bool {
    #[cfg(feature = "std")]
    return std::env::var_os("NO_COLOR").as_deref().is_none_or(std::ffi::OsStr::is_empty);
    #[cfg(not(feature = "std"))]
    return true;
}

#[cfg(feature = "std")]
define_progress_bar!(W = Stdout, C = StdClock, A = String);
#[cfg(not(feature = "std"))]
define_progress_bar!(W, C, A);

/// Displays through a closure, so a whole line reaches the output as a single `write_fmt` call.
struct DisplayFn<F: Fn(&mut fmt::Formatter<'_>) -> fmt::Result>(F);

impl<F: Fn(&mut fmt::Formatter<'_>) -> fmt::Result> fmt::Display for DisplayFn<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (self.0)(f)
    }
}

/// Holds the product of two `usize` values. A `u128` division adds code to a 32-bit firmware, so it is
/// only used where `usize` needs it.
#[cfg(target_pointer_width = "64")]
type Product = u128;
#[cfg(not(target_pointer_width = "64"))]
type Product = u64;

/// Returns the number of filled columns of a bar `width` columns wide, and whether the last one is the `>` tip.
///
/// Column `i` is filled when `i * max / width < progress`, which is `i < progress * width / max`.
/// So `ceil(progress * width / max)` columns are filled. The last filled column is the tip, unless
/// `progress > max`. The products are computed in [`Product`], because they can overflow `usize`.
fn filled_columns(progress: usize, max: usize, width: usize) -> (usize, bool) {
    if progress == 0 || width == 0 {
        return (0, false);
    }
    let filled = if max == 0 {
        width
    } else {
        let scaled = progress as Product * width as Product;
        scaled.div_ceil(max as Product).min(width as Product) as usize
    };
    (filled, progress <= max)
}

const INVALID: (usize, usize) = (1, 0);

/// Inclusive range of progress values with identical fill, tip and numeric label.
fn bounds(p: usize, max: usize, width: usize, style: &ProgressStyle) -> (usize, usize) {
    if matches!(style, ProgressStyle::Number) {
        return (p, p);
    }
    let m = max as Product;
    let w = width as Product;
    let (mut lo, mut hi) = if width == 0 {
        (0, usize::MAX)
    } else if p == 0 {
        (0, 0)
    } else if p > max {
        (max + 1, usize::MAX)
    } else {
        // ceil(p*w/m) == k iff (k-1)*m < p*w <= k*m.
        let k = (p as Product * w).div_ceil(m);
        (((k - 1) * m / w) as usize + 1, (k * m / w) as usize)
    };
    if max != 0 && matches!(style, ProgressStyle::Percentage) {
        // Intersect with the interval for the displayed (saturating) percentage.
        let limit = usize::MAX as Product;
        let q = (p as Product * 100 / m).min(limit);
        lo = lo.max((q * m).div_ceil(100) as usize);
        if q < limit {
            hi = hi.min((((q + 1) * m - 1) / 100).min(limit) as usize);
        }
    }
    (lo, hi)
}

#[cfg(feature = "std")]
impl ProgressBar {
    /// Creates a progress bar with the total number of actions.  
    /// You will need to call inc method when an action is completed and the bar progress will be incremented by 1.  
    /// Don't print things with print macro while the bar is running; use the print_info method instead.  
    /// Colors and styles are disabled when the `NO_COLOR` environment variable is set (see [ProgressBar::set_colors]).  
    /// On Linux, macOS, and Windows, stdout without ANSI support receives plain log lines and a final snapshot.
    /// 
    /// # Example
    /// 
    /// ```
    /// use progress_bar::{pb::ProgressBar, Color, Style};
    /// use std::{thread, time};
    /// 
    /// // if you have 81 pages to load
    /// let mut progress_bar = ProgressBar::new(81);
    /// progress_bar.set_action("Loading", Color::Blue, Style::Bold);
    ///
    /// for i in 0..81 {
    ///     // load page
    ///     thread::sleep(time::Duration::from_millis(10));
    /// 
    ///     // log the result
    ///     if i == 14 {
    ///         progress_bar.print_info("Failed", "https://zefzef.zef", Color::Red, Style::Blink);
    ///     } else {
    ///         progress_bar.print_info("Success", "https://example.com", Color::Red, Style::Blink);
    ///     }
    ///     
    ///     // increase the progress by 1
    ///     progress_bar.inc();
    /// }
    /// progress_bar.print_final_info("Loading", "Load complete", Color::LightGreen, Style::Bold);
    /// // Or, to leave the progress bar at 100%:
    /// // progress_bar.finalize();
    /// ```
    pub fn new(max: usize) -> Self {
        ProgressBar::with_output(max, Stdout, StdClock::default())
    }

    /// Same as [ProgressBar::new] but enabled ETA display.
    /// 
    /// Smoothing factor: A value between `0.1` and `0.3` works well.
    /// Higher value makes the estimate react faster to recent changes; lower makes it less jumpy.
    pub fn new_with_eta(smoothing_factor: f32, max: usize) -> Self {
        let mut progress_bar = ProgressBar::new(max);
        progress_bar.enable_eta(smoothing_factor);
        progress_bar
    }
}

#[cfg(feature = "std")]
impl<C: Clock> ProgressBar<Stdout, C> {
    /// Creates a progress bar using `clock` instead of the system clock for ETA estimation,
    /// e.g. to make the ETA deterministic in tests.
    ///
    /// Any `Fn() -> Duration` is a clock:
    ///
    /// ```
    /// use progress_bar::pb::ProgressBar;
    /// use std::{cell::Cell, time::Duration};
    ///
    /// let time = Cell::new(Duration::ZERO);
    /// let mut progress_bar = ProgressBar::with_clock(100, || time.get());
    /// progress_bar.enable_eta(0.2);
    /// time.set(Duration::from_secs(2));
    /// progress_bar.set_progress(10); // ETA 18s
    /// ```
    pub fn with_clock(max: usize, clock: C) -> Self {
        ProgressBar::with_output(max, Stdout, clock)
    }
}

#[cfg(feature = "std")]
impl<W: Output, C: Clock> ProgressBar<W, C, String> {
    /// Set the global action displayed before the progress bar.
    ///
    /// The action is copied into a `String`, and padded or truncated to the action width when the bar is drawn.
    pub fn set_action(&mut self, a: &str, c: Color, s: Style) {
        self.set_action_from(a, c, s);
    }
}

impl<W: Output, C: Clock, A: AsRef<str>> ProgressBar<W, C, A> {
    /// Creates a progress bar rendering to `output` and using `clock` for ETA estimation.
    ///
    /// This is the constructor to use on `no_std` targets.
    /// Pass [`NoClock`](crate::NoClock) if you don't need ETA.
    ///
    /// The type of the action text, `A`, usually has to be given explicitly:
    /// it is the type in which [`set_action_from`](ProgressBar::set_action_from) stores its argument.
    ///
    /// ```
    /// use core::fmt;
    /// use progress_bar::{pb::ProgressBar, Color, NoClock, Output, Style};
    ///
    /// #[derive(Default)]
    /// struct Buffer(String);
    ///
    /// impl fmt::Write for Buffer {
    ///     fn write_str(&mut self, text: &str) -> fmt::Result {
    ///         self.0.push_str(text);
    ///         Ok(())
    ///     }
    /// }
    ///
    /// impl Output for Buffer {}
    ///
    /// let mut progress_bar = ProgressBar::<_, _, &'static str>::with_output(10, Buffer::default(), NoClock);
    /// progress_bar.set_action_from("Loading", Color::Blue, Style::Bold);
    /// progress_bar.inc();
    /// assert!(progress_bar.into_output().0.contains("1/10"));
    /// ```
    pub fn with_output(max: usize, output: W, clock: C) -> Self {
        ProgressBar {
            max,
            progress: 0,
            width: 50,
            action: None,
            action_color: Color::Black,
            action_style: Style::Normal,
            progress_style: ProgressStyle::Number,
            action_width: 12,
            eta: None,
            eta_color: None,
            eta_style: None,
            eta_update_period: Duration::from_secs(1),
            colors: default_colors(),
            ansi: output.supports_ansi(),
            output: RefCell::new(output),
            clock,
            redraw_period: Duration::ZERO,
            last_redraw: Cell::new(None),
            bounds: Cell::new(INVALID),
            last_eta: Cell::new(None),
            pending: Cell::new(false),
        }
    }

    /// Consumes the progress bar and returns its output.
    pub fn into_output(self) -> W {
        self.output.into_inner()
    }

    pub fn progress(&self) -> usize {
        self.progress
    }

    pub fn max(&self) -> usize {
        self.max
    }

    /// Set the width of the progress bar in characters in console (default: 50)
    pub fn set_width(&mut self, w: usize) {
        self.width = w;
        self.display();
    }

    /// Set the width of the action in characters in the console (default: 12)
    pub fn set_action_width(&mut self, w: usize) {
        self.action_width = w;
        self.display();
    }

    /// Set the style of the progress indicator to the right of the progress bar (default: [ProgressStyle::Number])
    pub fn set_progress_style(&mut self, style: ProgressStyle) {
        self.progress_style = style;
        self.display();
    }

    #[deprecated(note = "Use set_progress instead")]
    pub fn set_progression(&mut self, p: usize) {
        self.set_progress(p)
    }

    /// Set the progress.
    ///
    /// The bar is drawn only if its line changed, at most once per [redraw period](ProgressBar::set_redraw_period).
    /// If something else wrote over the bar, call [`display`](ProgressBar::display) to draw it again.
    pub fn set_progress(&mut self, p: usize) {
        if let Some(eta) = &mut self.eta {
            if p < self.progress {
                eta.reset(p, self.clock.now());
            } else if self.progress < p {
                eta.update(p, self.clock.now(), self.eta_update_period);
            }
        }
        self.progress = p;
        self.redraw();
    }

    /// Set the maximum progress
    pub fn set_max(&mut self, m: usize) {
        self.max = m;
        self.display();
    }

    /// Increment the progress by 1
    pub fn inc(&mut self) {
        self.set_progress(self.progress + 1);
    }

    /// **Resets progress** and enables ETA.
    ///
    /// The ETA style and update period are kept, even if they were set before.
    pub fn enable_eta(&mut self, smoothing_factor: f32) {
        if self.bounds.get() != INVALID && (self.progress != 0 || self.last_eta.get().is_some()) {
            self.pending.set(true);
        }
        self.progress = 0;
        self.eta = Some(EtaData::new(smoothing_factor, self.clock.now()));
    }

    /// Disables ETA
    pub fn disable_eta(&mut self) {
        self.invalidate_eta();
        self.eta = None;
    }

    fn invalidate_eta(&self) {
        if self.last_eta.get().is_some() && self.bounds.get() != INVALID {
            self.bounds.set(INVALID);
            self.pending.set(true);
        }
    }

    /// Sets the ETA style. It applies even if the ETA is enabled later.
    pub fn set_eta_style(&mut self, color: Color, style: Style) {
        self.invalidate_eta();
        self.eta_color = Some(color);
        self.eta_style = Some(style);
    }

    /// Resets ETA style
    pub fn reset_eta_style(&mut self) {
        self.invalidate_eta();
        self.eta_color = None;
        self.eta_style = None;
    }

    /// Sets the update period for ETA calculations.
    /// This controls how frequently the speed is estimated, but ETA number will still be updated on every display.
    /// Default is 1 second. It applies even if the ETA is enabled later.
    pub fn set_eta_update_period(&mut self, period: Duration) {
        self.eta_update_period = period;
    }

    /// Draws the bar at most once per `period` when the progress changes (default: zero, no limit).
    ///
    /// A long loop of fast updates then spends less time drawing the bar, for example on a slow UART.
    /// The bar shows the latest progress after the next update that follows the period, or when
    /// [`finalize`](ProgressBar::finalize) is called. The other setters, [`print_info`](ProgressBar::print_info)
    /// and [`display`](ProgressBar::display) always draw the bar.
    ///
    /// This needs a clock that advances: with [`NoClock`](crate::NoClock), progress updates don't draw the bar.
    pub fn set_redraw_period(&mut self, period: Duration) {
        self.redraw_period = period;
    }

    /// Enables or disables colors and styles.
    ///
    /// By default, they are enabled unless the [`NO_COLOR`](https://no-color.org/) environment variable is set
    /// to a non-empty value (checked with the `std` feature only).
    /// Use this to apply a user preference (like a `--color` flag) that takes precedence.
    /// Plain output sinks never emit styling.
    pub fn set_colors(&mut self, enabled: bool) {
        self.colors = enabled;
        self.display();
    }

    /// Writes the SGR escape sequence `code`, unless colors are disabled.
    fn write_sgr(&self, out: &mut dyn Write, code: &str) -> fmt::Result {
        // don't pass an empty string on, as a driver could start an empty transfer
        if self.ansi && self.colors { out.write_str(code) } else { Ok(()) }
    }

    #[cfg(feature = "logger")]
    pub(crate) fn supports_ansi(&self) -> bool {
        self.ansi
    }

    /// Set the global action displayed before the progress bar, stored as an `A`.
    ///
    /// Use it when the action is not a `String`, e.g. a `&'static str` or a `heapless::String`.
    /// The action is padded or truncated to the action width when the bar is drawn.
    /// If the action changes through interior mutability, call [`display`](Self::display) to refresh it.
    pub fn set_action_from(&mut self, a: impl Into<A>, c: Color, s: Style) {
        self.action = Some(a.into());
        self.action_color = c;
        self.action_style = s;
        self.display();
    }

    fn write_info(&self, info_name: &str, text: impl fmt::Display, info_color: Color, info_style: Style) {
        let line = DisplayFn(|f| {
            self.write_sgr(f, info_style.code())?;
            self.write_sgr(f, info_color.code())?;
            write_sized(f, info_name, self.action_width)?;
            self.write_sgr(f, RESET)?;
            f.write_char(' ')?;
            fmt::Display::fmt(&text, f)?;
            f.write_str(if self.ansi { "\x1B[K\n" } else { "\n" })
        });
        let _ = write!(self.output.borrow_mut(), "{line}");
        // the info line replaced the bar
        self.bounds.set(INVALID);
        self.pending.set(false);
    }

    /// Log something, without display update
    pub fn print_final_info(&mut self, info_name: &str, text: impl fmt::Display, info_color: Color, info_style: Style) {
        self.write_info(info_name, text, info_color, info_style);
        self.output.get_mut().flush();
        self.progress = 0;
        if let Some(eta) = &mut self.eta {
            eta.reset(0, self.clock.now());
        }
    }

    /// Log something
    pub fn print_info(&mut self, info_name: &str, text: impl fmt::Display, info_color: Color, info_style: Style) {
        self.write_info(info_name, text, info_color, info_style);
        self.display();
    }

    /// Redraw the bar on ANSI-capable output and flush any pending output.
    pub fn display(&self) {
        if self.ansi {
            self.draw(self.remaining());
        } else {
            self.output.borrow_mut().flush();
        }
    }

    /// Draws the bar after a progress update, unless the line is the same as the one already drawn,
    /// or the redraw period has not elapsed.
    fn redraw(&self) {
        if !self.ansi {
            return;
        }
        let (lo, hi) = self.bounds.get();
        let remaining = self.remaining();
        if self.progress >= lo && self.progress <= hi && self.last_eta.get() == remaining {
            self.pending.set(false);
            return;
        }
        if !self.redraw_period.is_zero()
            && let Some(last_redraw) = self.last_redraw.get()
            && self.clock.now().saturating_sub(last_redraw) < self.redraw_period
        {
            self.pending.set(true);
            return;
        }
        self.draw(remaining);
    }

    fn remaining(&self) -> Option<Remaining> {
        self.eta.as_ref()?.remaining(self.progress, self.max)
    }

    fn draw(&self, remaining: Option<Remaining>) {
        let out = &mut *self.output.borrow_mut();
        let drawn = write!(out, "{}", DisplayFn(|f| self.render(f, remaining))).is_ok();
        out.flush();
        // after a failed write, the next update draws the bar again
        self.pending.set(!drawn);
        self.last_eta.set(remaining);
        self.bounds.set(if !drawn {
            INVALID
        } else {
            bounds(self.progress, self.max, self.width, &self.progress_style)
        });
        if !self.redraw_period.is_zero() {
            self.last_redraw.set(Some(self.clock.now()));
        }
    }

    /// Writes the bar line.
    fn render(&self, out: &mut dyn Write, remaining: Option<Remaining>) -> fmt::Result {
        self.write_sgr(out, self.action_style.code())?;
        self.write_sgr(out, self.action_color.code())?;
        if let Some(action) = &self.action {
            write_sized(out, action.as_ref(), self.action_width)?;
        }
        if self.ansi {
            self.write_sgr(out, RESET)?;
            out.write_str("\x1B[K")?;
        }

        out.write_str(" [")?;
        let (filled, tip) = filled_columns(self.progress, self.max, self.width);
        write_filled(out, filled - usize::from(tip))?;
        if tip {
            out.write_char('>')?;
        }
        write_spaces(out, self.width - filled)?;

        out.write_str("] ")?;
        match self.progress_style {
            ProgressStyle::Number => {
                write_decimal(out, self.progress)?;
                out.write_char('/')?;
                write_decimal(out, self.max)?;
            }
            ProgressStyle::Percentage => if self.max != 0 {
                let percentage = self.progress as Product * 100 / self.max as Product;
                write_decimal(out, usize::try_from(percentage).unwrap_or(usize::MAX))?;
                out.write_char('%')?;
            }
            ProgressStyle::Empty => (),
        }

        if let Some(remaining) = remaining {
            let styled = self.ansi && self.colors && (self.eta_color.is_some() || self.eta_style.is_some());
            out.write_char(' ')?;
            if styled {
                if let Some(style) = self.eta_style {
                    out.write_str(style.code())?;
                }
                if let Some(color) = self.eta_color {
                    out.write_str(color.code())?;
                }
            }

            out.write_str("(ETA ")?;
            remaining.write(out)?;
            out.write_char(')')?;

            if styled {
                out.write_str(RESET)?;
            }
        }
        out.write_str(if self.ansi { "\n\x1B[1A" } else { "\n" })
    }
    
    /// Mark the end of the progress bar. On plain sinks, writes a final snapshot.
    pub fn finalize(&mut self) {
        if !self.ansi {
            let _ = write!(self.output.borrow_mut(), "{}", DisplayFn(|f| self.render(f, self.remaining())));
        } else if self.pending.get() {
            self.draw(self.remaining());
        }
        self.progress = 0;
        self.eta = None;
        self.bounds.set(INVALID);
        self.pending.set(false);
        self.last_redraw.set(None);
        let out = self.output.get_mut();
        if self.ansi {
            let _ = out.write_char('\n');
        }
        out.flush();
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use crate::NoClock;

    #[test]
    fn eta_after_final_info() {
        use core::cell::Cell;
        let time = Cell::new(Duration::ZERO);
        let mut progress_bar = ProgressBar::with_clock(100, || time.get());
        progress_bar.enable_eta(0.2);
        time.set(Duration::from_secs(2));
        progress_bar.set_progress(50);
        progress_bar.print_final_info("Done", "first batch", Color::Green, Style::Bold);
        time.set(Duration::from_secs(4));
        // used to underflow: the ETA still remembered progress 50
        progress_bar.set_progress(10);
    }

    #[test]
    fn colors_disabled() {
        let mut pb = ProgressBar::<_, _, &str>::with_output(4, String::new(), NoClock);
        pb.set_colors(false);
        pb.set_width(4);
        pb.set_action_from("Loading", Color::Blue, Style::Bold);
        pb.print_info("Hi", "there", Color::Red, Style::Normal);
        let out = pb.into_output();
        assert!(out.ends_with("          Hi there\x1B[K\n     Loading\x1B[K [    ] 0/4\n\x1B[1A"));
    }

    #[test]
    fn plain_output_logs_and_shows_only_final_progress() {
        #[derive(Default)]
        struct Plain(String);

        impl fmt::Write for Plain {
            fn write_str(&mut self, text: &str) -> fmt::Result {
                self.0.write_str(text)
            }
        }

        impl Output for Plain {
            fn supports_ansi(&self) -> bool {
                false
            }
        }

        let mut pb = ProgressBar::<_, _, &str>::with_output(4, Plain::default(), NoClock);
        pb.set_colors(true);
        pb.set_width(4);
        pb.set_action_from("Loading", Color::Blue, Style::Bold);
        pb.inc();
        pb.print_info("Hi", "there", Color::Red, Style::Normal);
        pb.inc();
        pb.finalize();
        assert_eq!(pb.progress(), 0);
        assert_eq!(pb.into_output().0, "          Hi there\n     Loading [=>  ] 2/4\n");
    }

    #[test]
    fn action_is_padded_and_truncated() {
        let mut pb: ProgressBar<_, _> = ProgressBar::with_output(4, String::new(), NoClock);
        pb.set_width(4);
        pb.set_action("A very long action", Color::Blue, Style::Bold);
        pb.inc();
        pb.set_colors(true);
        pb.print_info("Hi", "there", Color::Red, Style::Normal);
        let out = pb.into_output();
        assert!(out.contains("A very long \x1B[0m\x1B[K [>   ] 1/4"));
        assert!(out.contains("          Hi\x1B[0m there\x1B[K\n"));
    }

    /// The closed form gives the same bar as checking each column, as the bar was drawn before.
    #[test]
    fn filled_columns_match_each_column() {
        let column_start = |column: usize, max: usize, width: usize| column as u128 * max as u128 / width as u128;
        for width in 0..12 {
            for max in 0..30 {
                for progress in 0..35 {
                    let mut expected = String::new();
                    for i in 0..width {
                        if column_start(i, max, width) < progress as u128 {
                            expected.push(if column_start(i + 1, max, width) >= progress as u128 { '>' } else { '=' });
                        } else {
                            expected.push(' ');
                        }
                    }
                    let (filled, tip) = filled_columns(progress, max, width);
                    let mut actual = String::new();
                    write_filled(&mut actual, filled - usize::from(tip)).unwrap();
                    if tip {
                        actual.push('>');
                    }
                    write_spaces(&mut actual, width - filled).unwrap();
                    assert_eq!(actual, expected, "progress {progress}, max {max}, width {width}");
                }
            }
        }
    }

    #[test]
    fn percentage_is_exact() {
        let mut pb = ProgressBar::<_, _, &str>::with_output(100, String::new(), NoClock);
        pb.set_colors(false);
        pb.set_progress_style(ProgressStyle::Percentage);
        // `29.0 / 100.0 * 100.0` is `28.999999999999996` in `f64`
        pb.set_progress(29);
        assert!(pb.into_output().ends_with("] 29%\n\x1B[1A"));
    }

    #[test]
    fn large_total() {
        for max in [100_000_000, usize::MAX] {
            let mut pb = ProgressBar::<_, _, &str>::with_output(max, String::new(), NoClock);
            pb.set_colors(false);
            pb.set_progress_style(ProgressStyle::Empty);
            pb.set_progress(max / 2);
            let out = pb.into_output();
            let bar = format!(" [{}>{}] ", "=".repeat(24), " ".repeat(25));
            assert!(out.ends_with(&format!("{bar}\n\x1B[1A")), "{out:?}");
        }
    }

    #[test]
    fn eta_settings_survive_enable() {
        use core::cell::Cell;
        let time = Cell::new(Duration::ZERO);
        let mut pb = ProgressBar::<_, _, &str>::with_output(100, String::new(), || time.get());
        pb.set_colors(true);
        pb.set_eta_style(Color::Red, Style::Bold);
        pb.set_eta_update_period(Duration::from_secs(5));
        pb.enable_eta(0.2);
        time.set(Duration::from_secs(2));
        pb.set_progress(10); // less than 5 seconds: no speed yet
        assert!(pb.output.borrow().ends_with("10/100\n\x1B[1A"));
        time.set(Duration::from_secs(5));
        pb.set_progress(25); // 5 items/s, 75 remaining
        assert!(pb.into_output().ends_with("25/100 \x1B[1m\x1B[31m(ETA 15s)\x1B[0m\n\x1B[1A"));
    }

    #[test]
    fn threshold_matches_visible_progress() {
        let mut values: Vec<usize> = (0..=35).collect();
        values.extend([49, 50, 51, 99, 100, 101, 200, 999, 1000]);
        values.extend([usize::MAX / 100, usize::MAX / 2, usize::MAX - 1, usize::MAX]);
        for &max in &values {
            for width in [0, 1, 2, 3, 7, 50, 100, 101, usize::MAX] {
                for style in [ProgressStyle::Number, ProgressStyle::Percentage, ProgressStyle::Empty] {
                    let visible = |p: usize| {
                        let label = match style {
                            ProgressStyle::Number => p,
                            ProgressStyle::Percentage if max != 0 => {
                                (p as u128 * 100 / max as u128).min(usize::MAX as u128) as usize
                            }
                            _ => 0,
                        };
                        (filled_columns(p, max, width), label)
                    };
                    for &p in &values {
                        let (lo, hi) = bounds(p, max, width, &style);
                        assert!(lo <= p && p <= hi);
                        let edges = [lo, hi, lo.saturating_sub(1), hi.saturating_add(1)];
                        for &q in values.iter().chain(&edges) {
                            assert_eq!((lo..=hi).contains(&q), visible(q) == visible(p), "{max} {width} {p} {q}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn redraw_tracks_configuration_and_backward_jumps() {
        let mut pb = ProgressBar::<_, _, &str>::with_output(1000, String::new(), NoClock);
        pb.set_progress_style(ProgressStyle::Percentage);
        pb.set_progress(425);
        pb.set_width(10);
        pb.set_action_from("Copy", Color::Blue, Style::Bold);
        pb.set_colors(false);
        let before = pb.output.borrow().len();
        pb.set_progress(420);
        assert_eq!(pb.output.borrow().len(), before);
        pb.set_progress(419);
        assert!(pb.output.borrow().ends_with("Copy\x1B[K [====>     ] 41%\n\x1B[1A"));
        pb.set_max(2000);
        pb.set_progress(420);
        assert!(pb.output.borrow().ends_with("] 21%\n\x1B[1A"));
        pb.set_progress_style(ProgressStyle::Number);
        pb.inc();
        assert!(pb.into_output().ends_with("] 421/2000\n\x1B[1A"));
    }

    #[test]
    fn redraw_tracks_rounded_eta_and_style() {
        let time = Cell::new(Duration::ZERO);
        let mut pb = ProgressBar::<_, _, &str>::with_output(1000, String::new(), || time.get());
        pb.set_colors(true);
        pb.set_progress_style(ProgressStyle::Empty);
        pb.set_width(1);
        pb.enable_eta(0.2);
        time.set(Duration::from_secs(1));
        pb.set_progress(100);
        let before = pb.output.borrow().len();
        pb.inc(); // 8.99 seconds still displays as 9s
        assert_eq!(pb.output.borrow().len(), before);
        pb.set_progress(200);
        assert!(pb.output.borrow().ends_with("(ETA 8s)\n\x1B[1A"));
        pb.set_eta_style(Color::Red, Style::Bold);
        pb.inc();
        assert!(pb.output.borrow().ends_with("\x1B[31m(ETA 8s)\x1B[0m\n\x1B[1A"));
        pb.disable_eta();
        pb.finalize();
        assert!(pb.into_output().ends_with("] \n\x1B[1A\n"));
    }

    #[test]
    fn pending_after_info() {
        let mut pb = ProgressBar::<_, _, &str>::with_output(100, String::new(), NoClock);
        pb.set_redraw_period(Duration::from_secs(1));
        pb.inc();
        pb.print_final_info("Done", "batch", Color::Green, Style::Bold);
        pb.inc();
        pb.finalize();
        assert!(pb.into_output().ends_with("1/100\n\x1B[1A\n"));
    }

    #[test]
    fn identical_lines_are_drawn_once() {
        let mut pb = ProgressBar::<_, _, &str>::with_output(1000, String::new(), NoClock);
        pb.set_colors(true);
        pb.set_progress_style(ProgressStyle::Percentage);
        let before = pb.output.borrow().matches('%').count();
        for _ in 0..1000 {
            pb.inc();
        }
        // the line changes 100 times with the percentage and 50 times with the fill, at other progress values
        assert_eq!(pb.output.borrow().matches('%').count() - before, 150);

        // an info line replaces the bar, so the same line is drawn again after it
        pb.print_final_info("Done", "first batch", Color::Green, Style::Bold);
        pb.set_progress(1000);
        assert!(pb.into_output().ends_with("Done\x1B[0m first batch\x1B[K\n\x1B[0m\x1B[30m\x1B[0m\x1B[K [=================================================>] 100%\n\x1B[1A"));
    }

    #[test]
    fn numbers_are_written_whole_and_nothing_empty() {
        #[derive(Default)]
        struct Writes(std::vec::Vec<String>);
        impl Write for Writes {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                self.0.push(s.into());
                Ok(())
            }
        }
        impl Output for Writes {}

        let mut pb = ProgressBar::<_, _, &str>::with_output(100_000, Writes::default(), NoClock);
        pb.set_colors(false);
        pb.set_action_from("Copy", Color::Blue, Style::Bold);
        pb.set_progress(12_345);
        pb.print_info("Done", "batch", Color::Green, Style::Bold);
        let writes = pb.into_output().0;
        assert!(writes.iter().all(|s| !s.is_empty()), "{writes:?}");
        assert!(writes.iter().any(|s| s == "12345"), "{writes:?}");
        assert!(writes.iter().any(|s| s == "100000"), "{writes:?}");
    }

    #[test]
    fn redraw_period() {
        let time = Cell::new(Duration::ZERO);
        let mut pb = ProgressBar::<_, _, &str>::with_output(100, String::new(), || time.get());
        pb.set_colors(false);
        pb.set_redraw_period(Duration::from_millis(50));
        pb.inc();
        time.set(Duration::from_millis(10));
        pb.inc();
        assert!(pb.output.borrow().ends_with("1/100\n\x1B[1A"));
        time.set(Duration::from_millis(60));
        pb.inc();
        assert!(pb.output.borrow().ends_with("3/100\n\x1B[1A"));
        assert!(!pb.output.borrow().contains("2/100"));

        // `display` always draws
        time.set(Duration::from_millis(70));
        pb.set_progress(4);
        pb.display();
        assert!(pb.output.borrow().ends_with("4/100\n\x1B[1A"));

        // `finalize` draws the progress that the period skipped
        time.set(Duration::from_millis(80));
        pb.set_progress(100);
        assert!(pb.output.borrow().ends_with("4/100\n\x1B[1A"));
        pb.finalize();
        assert!(pb.into_output().ends_with("100/100\n\x1B[1A\n"));
    }

    #[test]
    fn eta_with_custom_clock() {
        use core::cell::Cell;
        let time = Cell::new(Duration::ZERO);
        let mut pb = ProgressBar::<_, _, &str>::with_output(100, String::new(), || time.get());
        pb.enable_eta(0.2);
        time.set(Duration::from_secs(2));
        pb.set_progress(10); // 5 items/s, 90 remaining
        assert!(pb.output.borrow().ends_with("10/100 (ETA 18s)\n\x1B[1A"));

        // a clock that didn't advance doesn't produce an infinite speed
        pb.set_progress(20);
        assert!(pb.into_output().ends_with("20/100 (ETA 16s)\n\x1B[1A"));
    }
}
