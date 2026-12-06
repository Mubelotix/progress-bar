//! A module containing style and color enums.

use core::fmt;

#[derive(Debug, Copy, Clone)]
pub enum Color {
    White,
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    LightGray,
    DarkGray,
    LightRed,
    LightGreen,
    LightYellow,
    LightBlue,
    LightMagenta,
    LightCyan
}

impl Color {
    /// The SGR escape sequence of this color.
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Color::White => "\x1B[97m",
            Color::Black => "\x1B[30m",
            Color::Red => "\x1B[31m",
            Color::Green => "\x1B[32m",
            Color::Yellow => "\x1B[33m",
            Color::Blue => "\x1B[34m",
            Color::Magenta => "\x1B[35m",
            Color::Cyan => "\x1B[36m",
            Color::LightGray => "\x1B[37m",
            Color::DarkGray => "\x1B[90m",
            Color::LightRed => "\x1B[91m",
            Color::LightGreen => "\x1B[92m",
            Color::LightYellow => "\x1B[93m",
            Color::LightBlue => "\x1B[94m",
            Color::LightMagenta => "\x1B[95m",
            Color::LightCyan => "\x1B[96m",
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

#[derive(Debug, Copy, Clone)]
pub enum Style {
    Normal, 
    Bold,
    Dim,
    Italic,
    Underlined,
    Blink,
    Reverse,
    Hidden,
    StrikeThrough,
}

impl Style {
    /// The SGR escape sequence of this style.
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Style::Normal => "\x1B[0m",
            Style::Bold => "\x1B[1m",
            Style::Dim => "\x1B[2m",
            Style::Italic => "\x1B[3m",
            Style::Underlined => "\x1B[4m",
            Style::Blink => "\x1B[5m",
            Style::Reverse => "\x1B[7m",
            Style::Hidden => "\x1B[8m",
            Style::StrikeThrough => "\x1B[9m",
        }
    }
}

impl fmt::Display for Style {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

#[derive(Debug, Copy, Clone)]
pub enum ProgressStyle {
    /// A number that shows how many actions have been finished and how many actions there are. Example: 23/57
    Number,
    /// A percentage of the completed work is shown. Example: 32%
    Percentage,
    /// No indication of progression is shown next to the progress bar.
    Empty
}

/// Resets all colors and styles.
pub(crate) const RESET: &str = "\x1B[0m";

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;

    #[test]
    fn codes() {
        assert_eq!(Color::Red.to_string(), "\x1B[31m");
        assert_eq!(Style::Bold.to_string(), "\x1B[1m");
    }
}
