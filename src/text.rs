//! Small text writers.
//!
//! They replace `core::fmt` padding and integer formatting, which support options that this crate
//! doesn't use and add about 1 KB of code to a firmware.

use core::fmt::{self, Write};

const FILLED: &str = "================================================================";
const SPACES: &str = "                                                                ";

/// Writes `count` times the ASCII character that fills `run`.
fn write_run(out: &mut dyn Write, run: &str, mut count: usize) -> fmt::Result {
    while count > 0 {
        let chunk = count.min(run.len());
        // `get` can't fail, because `run` is ASCII. Unlike indexing, it has no panic path.
        out.write_str(run.get(..chunk).unwrap_or(run))?;
        count -= chunk;
    }
    Ok(())
}

/// Writes `count` times `=`.
pub(crate) fn write_filled(out: &mut dyn Write, count: usize) -> fmt::Result {
    write_run(out, FILLED, count)
}

/// Writes `count` spaces.
pub(crate) fn write_spaces(out: &mut dyn Write, count: usize) -> fmt::Result {
    write_run(out, SPACES, count)
}

/// Right-aligns `text`, padded or truncated to exactly `width` characters.
pub(crate) fn write_sized(out: &mut dyn Write, text: &str, width: usize) -> fmt::Result {
    let mut chars = 0;
    for (index, _) in text.char_indices() {
        if chars == width {
            // `index` is a character boundary, so `get` can't fail
            return out.write_str(text.get(..index).unwrap_or(text));
        }
        chars += 1;
    }
    write_spaces(out, width - chars)?;
    out.write_str(text)
}

/// Writes `value` in decimal.
///
/// The number is written in one call, so that a driver doesn't start one transfer per digit.
pub(crate) fn write_decimal(out: &mut dyn Write, mut value: usize) -> fmt::Result {
    // `usize::MAX` has 20 digits on 64-bit targets
    let mut digits = [0; 20];
    let mut start = digits.len();
    for (index, digit) in digits.iter_mut().enumerate().rev() {
        *digit = b'0' + (value % 10) as u8;
        start = index;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    // `get` can't fail, because `start` is in bounds.
    // SAFETY: the buffer only holds zeros and ASCII digits, which are valid UTF-8. The checked
    // conversion would link the UTF-8 validator, about 600 bytes on a Cortex-M4.
    let text = digits.get(start..).map(|digits| unsafe { core::str::from_utf8_unchecked(digits) });
    out.write_str(text.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::String;

    #[test]
    fn sized_text() {
        let mut out = String::new();
        write_sized(&mut out, "Loading", 12).unwrap();
        write_sized(&mut out, "A very long action", 12).unwrap();
        write_sized(&mut out, "Exactly12chr", 12).unwrap();
        write_sized(&mut out, "Échec", 3).unwrap();
        write_sized(&mut out, "Écriture télémétrie", 12).unwrap();
        assert_eq!(out, "     LoadingA very long Exactly12chrÉchÉcriture tél");
    }

    #[test]
    fn runs() {
        let mut out = String::new();
        write_filled(&mut out, 150).unwrap();
        write_spaces(&mut out, 3).unwrap();
        assert_eq!(out, "=".repeat(150) + "   ");
    }

    #[test]
    fn decimal() {
        let mut out = String::new();
        for value in [0, 7, 10, 1234, usize::MAX] {
            write_decimal(&mut out, value).unwrap();
            out.push(' ');
        }
        assert_eq!(out, std::format!("0 7 10 1234 {} ", usize::MAX));
    }
}
