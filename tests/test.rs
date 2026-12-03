#![cfg(feature = "std")]

use progress_bar::pb::ProgressBar;
use progress_bar::style::{Color, Style};
use std::time;
use std::thread;

#[test]
fn test() {
    let mut test = ProgressBar::new_with_eta(0.2, 100);
    test.set_action("Loading", Color::Blue, Style::Bold);
    
    for i in 0..100 {
        test.inc();
        if i == 14 {
            test.print_info("Failed", "to load a page", Color::Red, Style::Blink);
        } else if i == 48 {
            test.print_info("Found", "something interessant", Color::LightGreen, Style::Normal);
        } else if i == 75 {
            test.print_info("Warning", "empty page here", Color::Yellow, Style::Underlined);
        }
        thread::sleep(time::Duration::from_millis(2));
    }
    test.finalize();

    println!("Normal print macro");

    let mut test = ProgressBar::new(100);
    test.set_action("Loading", Color::Blue, Style::Bold);
    
    for i in 0..100 {
        test.inc();
        if i == 14 {
            test.print_info("Failed", "to load a page", Color::Red, Style::Blink);
        } else if i == 48 {
            test.print_info("Found", "something interessant", Color::LightGreen, Style::Normal);
        } else if i == 75 {
            test.print_info("Warning", "empty page here", Color::Yellow, Style::Underlined);
        }
        thread::sleep(time::Duration::from_millis(2));
    }
    test.print_final_info("Loading", "Load complete", Color::LightGreen, Style::Bold);
}

/// The signature of `set_action` is the one of version 1.6.0, so existing callers still compile.
#[test]
fn set_action_signature() {
    let set_action: fn(&mut ProgressBar, &str, Color, Style) = ProgressBar::set_action;
    let action: Box<str> = "Loading".into();
    let mut progress_bar = ProgressBar::new(10);
    set_action(&mut progress_bar, &action, Color::Blue, Style::Bold);
    progress_bar.set_action(&action, Color::Blue, Style::Bold);
}
