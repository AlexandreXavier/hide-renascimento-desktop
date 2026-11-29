//! HIDE para Mac's interface, in AppKit through the objc2 crates (ADR-0003).
//!
//! - `app`: the delegate and `hide_main`, the entry point of the Xcode wrapper (HIDE/main.m).
//! - `menu`: the menu bar.
//! - `window`: the one window, with the sections in the toolbar.
//! - `sections`: one module per section, each giving the root view of its section.
//! - `received`: an image dragged in, pasted, dropped on the Dock or opened with «Abrir com».
//! - `sharing`: Partilhar, the result of Ocultar handed to a sharing service as its file.
//! - `explanation`: the text of each error of the engine.
//! - `text`: `tr("…")`, the texts from HIDE/Localizable.xcstrings.
//!
//! AppKit runs only on the main thread; `MainThreadMarker` makes the compiler hold to that.

mod app;
mod explanation;
mod menu;
mod received;
mod section;
mod sections;
mod sharing;
mod text;
mod window;

pub use app::hide_main;
pub use received::{Paste, ReceivedImage};
pub use section::Section;
pub use sharing::Sharing;
