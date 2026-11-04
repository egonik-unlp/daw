//! `AppCore` is the one Rust API the interface talks to. The interface holds no song state: it sends
//! edits here and draws what it reads back, so undo, saving and rendering don't depend on it.

pub mod core;
pub mod entry;
pub mod export;
pub mod probe;
pub mod recent;
pub mod settings;
pub mod view;

pub use core::{Audio, AppCore};
