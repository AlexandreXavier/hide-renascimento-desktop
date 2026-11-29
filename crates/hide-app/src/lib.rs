//! HIDE para Mac's interface, in AppKit through the objc2 crates (ADR-0003).
//!
//! - `app`: the delegate and `hide_main`, the entry point of the Xcode wrapper (HIDE/main.m).
//! - `menu`: the menu bar.
//! - `window`: the one window, with the sections in the toolbar.
//! - `sections`: one module per section, each giving the root view of its section.
//! - `explanation`: the text of each error of the engine.
//! - `text`: `tr("…")`, the texts from HIDE/Localizable.xcstrings.
//!
//! AppKit runs only on the main thread; `MainThreadMarker` makes the compiler hold to that.

mod app;
mod explanation;
mod menu;
mod section;
mod sections;
mod text;
mod window;

pub use app::hide_main;
pub use section::Section;
