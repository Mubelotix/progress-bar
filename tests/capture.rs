//! `cargo test` only captures output written with `print!` and friends. Writing to `io::stdout()`
//! directly bypasses it, and the bar would then leak into the test output.

#![cfg(feature = "std")]

use progress_bar::{pb::ProgressBar, Color, Style};
use std::process::Command;

const CHILD: &str = "PROGRESS_BAR_CAPTURE_CHILD";

#[test]
fn draw_bar() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let mut progress_bar = ProgressBar::new(3);
    progress_bar.set_action("LEAKED_ACTION", Color::Blue, Style::Bold);
    progress_bar.inc();
    progress_bar.print_info("LEAKED_INFO", "text", Color::Red, Style::Bold);
    progress_bar.finalize();
    progress_bar.print_final_info("LEAKED_FINAL", "text", Color::Red, Style::Bold);

    #[cfg(feature = "logger")]
    {
        let logger = env_logger::Builder::new()
            .filter_level(log::LevelFilter::Info)
            .write_style(env_logger::WriteStyle::Never)
            .build();
        progress_bar::init_logger_with_inner(logger).unwrap();
        log::info!("LEAKED_LOG");
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn redirected_stdout_is_plain() {
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["draw_bar", "--exact", "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .env_remove("NO_COLOR")
        .output()
        .unwrap();
    assert!(child.status.success());
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(!stdout.contains('\x1B'), "{stdout:?}");
    assert!(stdout.contains("LEAKED_INFO text"), "{stdout:?}");
    assert_eq!(stdout.matches("1/3").count(), 1, "{stdout:?}");
    assert!(!stdout.contains("0/3"), "{stdout:?}");
    let stderr = String::from_utf8_lossy(&child.stderr);
    assert!(!stderr.contains('\x1B'), "{stderr:?}");
    #[cfg(feature = "logger")]
    assert!(stderr.contains("LEAKED_LOG"), "{stderr:?}");
}

#[test]
fn output_is_captured() {
    // Runs `draw_bar` in a child test process, with output capture enabled.
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["draw_bar", "--exact", "--test-threads=1"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(child.status.success());
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(!stdout.contains("LEAKED"), "the bar was not captured:\n{stdout}");
}
