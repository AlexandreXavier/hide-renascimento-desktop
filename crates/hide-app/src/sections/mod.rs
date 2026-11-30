//! The content of each section. Each module gives the root view of its section; the window keeps
//! the three alive, so a section keeps its state when another one is shown.

mod add_contact;
mod background;
mod contact_list;
mod contacts;
mod controls;
mod dragged_out;
mod extract;
mod hide;

pub(crate) use contacts::ContactsView;
pub(crate) use extract::ExtractView;
pub use hide::flow::{Blocker, CoverState, HideFlow, HideStage, Ticket};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::NSView;

use crate::Section;

pub(crate) fn view(section: Section, mtm: MainThreadMarker) -> Retained<NSView> {
    match section {
        Section::Hide => hide::view(mtm),
        Section::Extract => extract::view(mtm),
        Section::Contacts => contacts::view(mtm),
    }
}
