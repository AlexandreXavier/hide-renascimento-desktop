//! HIDE para Mac's interface, in AppKit through the objc2 crates (ADR-0003).
//!
//! - `app`: the delegate and `hide_main`, the entry point of the Xcode wrapper (HIDE/main.m).
//! - `menu`: the menu bar.
//! - `about`: «Acerca da HIDE», with the notices of the third-party code in the app.
//! - `help`: Ajuda, the support page the system opens in the browser.
//! - `window`: the one window, with the sections in the toolbar.
//! - `sections`: one module per section, each giving the root view of its section; Ocultar's steps
//!   are its `HideFlow`.
//! - `received`: an image dragged in, pasted, dropped on the Dock or opened with «Abrir com».
//! - `links`: a contact link the app is opened with.
//! - `files`: the folders the app writes in its temporary folder, and the name of the result.
//! - `sharing`: Partilhar, the result of Ocultar handed to a sharing service as its file.
//! - `identity`: the identity of this Mac, in the Keychain.
//! - `contacts`: the contacts of this Mac, in `contactos.json`.
//! - `changes`: the sections that show the contacts and the identity follow each other's changes.
//! - `explanation`: the text of each error of the engine.
//! - `text`: `tr("…")`, the texts from HIDE/Localizable.xcstrings.
//!
//! AppKit runs only on the main thread; `MainThreadMarker` makes the compiler hold to that.

mod about;
mod app;
mod changes;
mod contacts;
mod explanation;
mod files;
mod help;
mod identity;
mod links;
mod menu;
mod received;
mod section;
mod sections;
mod sharing;
mod text;
mod window;

pub use app::hide_main;
pub use links::ContactLink;
pub use received::{Arrival, Dropped, FormField, FormPaste, Paste, PromisedFile, ReceivedImage};
pub use section::Section;
pub use sections::{Blocker, CoverState, HideFlow, HideStage, Ticket};
pub use sharing::Sharing;
