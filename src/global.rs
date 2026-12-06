use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use crate::{pb::ProgressBar, style::{Color, Style}, ProgressStyle};

pub static CURRENT_PROGRESS_BAR: LazyLock<Mutex<Option<ProgressBar>>> = LazyLock::new(|| Mutex::new(None));

/// Locks the global progress bar.
///
/// A panic while the lock is held (for example a write to a closed stdout) poisons the mutex.
/// The progress bar stays usable, so the poison is ignored instead of making every later call panic.
fn current() -> MutexGuard<'static, Option<ProgressBar>> {
    CURRENT_PROGRESS_BAR.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Calls `f` with the global progress bar, or prints an error that names `action` if there is none.
fn with_progress_bar(action: &str, f: impl FnOnce(&mut ProgressBar)) {
    match current().as_mut() {
        Some(progress_bar) => f(progress_bar),
        None => eprintln!("ERROR: Unable to {action} (no progress bar)"),
    }
}

pub fn has_progress_bar() -> bool {
    current().is_some()
}

pub fn set_progress_bar(progress_bar: ProgressBar) {
    *current() = Some(progress_bar);
}

pub fn init_progress_bar(max: usize) {
    let progress_bar = ProgressBar::new(max);
    set_progress_bar(progress_bar);
}

/// Uses [ProgressBar::new_with_eta] to initialize a progress bar.
/// 
/// Smoothing factor: A value between `0.1` and `0.3` works well.
/// Higher value makes the estimate react faster to recent changes; lower makes it less jumpy.
pub fn init_progress_bar_with_eta(smoothing_factor: f64, max: usize) {
    let progress_bar = ProgressBar::new_with_eta(smoothing_factor, max);
    set_progress_bar(progress_bar);
}

pub fn get_progress_bar_progress() -> Option<usize> {
    current().as_ref().map(|progress_bar| progress_bar.progress())
}

pub fn get_progress_bar_max() -> Option<usize> {
    current().as_ref().map(|progress_bar| progress_bar.max())
}

#[deprecated(note = "Use set_progress_bar_progress instead")]
pub fn set_progress_bar_progression(progress: usize) {
    set_progress_bar_progress(progress);
}

pub fn set_progress_bar_progress(progress: usize) {
    with_progress_bar("set progress bar progress", |progress_bar| progress_bar.set_progress(progress));
}

pub fn inc_progress_bar() {
    with_progress_bar("increase progress bar progress", |progress_bar| progress_bar.inc());
}

pub fn set_progress_bar_width(width: usize) {
    with_progress_bar("set progress bar width", |progress_bar| progress_bar.set_width(width));
}

pub fn set_action_width(width: usize) {
    with_progress_bar("set action width", |progress_bar| progress_bar.set_action_width(width));
}

pub fn set_progress_bar_max(max: usize) {
    with_progress_bar("set progress bar max", |progress_bar| progress_bar.set_max(max));
}

/// Warning: This resets progress to 0
pub fn enable_eta(smoothing_factor: f64) {
    with_progress_bar("enable ETA", |progress_bar| progress_bar.enable_eta(smoothing_factor));
}

pub fn disable_eta() {
    with_progress_bar("disable ETA", |progress_bar| progress_bar.disable_eta());
}

pub fn set_eta_style(color: Color, style: Style) {
    with_progress_bar("set ETA style", |progress_bar| progress_bar.set_eta_style(color, style));
}

pub fn reset_eta_style() {
    with_progress_bar("reset ETA style", |progress_bar| progress_bar.reset_eta_style());
}

pub fn set_eta_update_period(period: std::time::Duration) {
    with_progress_bar("set ETA update period", |progress_bar| progress_bar.set_eta_update_period(period));
}

/// See [ProgressBar::set_redraw_period]
pub fn set_progress_bar_redraw_period(period: std::time::Duration) {
    with_progress_bar("set progress bar redraw period", |progress_bar| progress_bar.set_redraw_period(period));
}

pub fn set_progress_style(style: ProgressStyle) {
    with_progress_bar("set progress bar style", |progress_bar| progress_bar.set_progress_style(style));
}

/// See [ProgressBar::set_colors]
pub fn set_progress_bar_colors(enabled: bool) {
    with_progress_bar("set progress bar colors", |progress_bar| progress_bar.set_colors(enabled));
}

pub fn print_progress_bar_info(info_name: &str, text: &str, info_color: Color, info_style: Style) {
    with_progress_bar("print progress bar info", |progress_bar| progress_bar.print_info(info_name, text, info_color, info_style));
}

pub fn set_progress_bar_action(action: &str, color: Color, style: Style) {
    with_progress_bar("set progress bar action", |progress_bar| progress_bar.set_action(action, color, style));
}

pub fn print_progress_bar_final_info(info_name: &str, text: &str, info_color: Color, info_style: Style) {
    with_progress_bar("print progress bar final info", |progress_bar| progress_bar.print_final_info(info_name, text, info_color, info_style));
}

pub fn finalize_progress_bar() {
    match current().take() {
        Some(mut progress_bar) => progress_bar.finalize(),
        None => eprintln!("ERROR: Unable to finalize progress bar (no progress bar)"),
    }
}
