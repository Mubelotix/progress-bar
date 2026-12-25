// Some README examples need the logger. Test them together when it is enabled.
#![cfg_attr(any(not(doctest), feature = "logger"), doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(all(test, not(feature = "std")))]
extern crate std;

pub mod pb;
pub mod style;
pub mod output;
pub mod clock;
mod eta;
mod text;

#[cfg(feature = "std")]
pub mod global;

#[cfg(feature = "logger")]
pub(crate) mod logger;

pub use style::*;
pub use output::*;
pub use clock::*;

#[cfg(feature = "std")]
pub use global::*;

#[cfg(feature = "logger")]
pub use logger::*;
