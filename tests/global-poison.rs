#![cfg(feature = "std")]

use progress_bar::*;

/// A panic while the global progress bar is locked must not make every later call panic.
#[test]
fn global_progress_bar_survives_poisoning() {
    let result = std::thread::spawn(|| {
        let _guard = CURRENT_PROGRESS_BAR.lock().unwrap();
        panic!("poison the global progress bar");
    })
    .join();
    assert!(result.is_err());
    assert!(CURRENT_PROGRESS_BAR.is_poisoned());

    init_progress_bar(10);
    inc_progress_bar();
    assert_eq!(get_progress_bar_progress(), Some(1));
    finalize_progress_bar();
    assert!(!has_progress_bar());
}
