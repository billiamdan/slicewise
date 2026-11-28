//! macOS glue for Slicewise that needs the Objective-C runtime, kept in a crate
//! of its own because the rest of the workspace forbids `unsafe` code.
//!
//! Finder and the Dock ask an application to open folders and files with the
//! open-documents Apple Event: for a drop on the Dock icon, for "Open With",
//! and for `open -a Slicewise <path>`, whether Slicewise is running or not.
//! `listen_for_documents` (macOS only) passes the paths of each event to a
//! callback, and [`Documents`] holds them until the window exists, because on a
//! cold launch the event arrives before it does. `turn_off_window_tabs`
//! removes the window tabs, and their menu items, that a single-window
//! application has no use for.
//!
//! Only `src/macos.rs` contains unsafe code; the rest builds and is tested on
//! every platform.

mod documents;
#[cfg(target_os = "macos")]
mod macos;

pub use documents::Documents;
#[cfg(target_os = "macos")]
pub use macos::{listen_for_documents, turn_off_window_tabs};
