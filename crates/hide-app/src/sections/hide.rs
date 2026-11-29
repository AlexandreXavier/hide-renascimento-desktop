//! Ocultar: a message hidden in a cover image. Still empty.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::NSView;

pub(super) fn view(mtm: MainThreadMarker) -> Retained<NSView> {
    NSView::new(mtm)
}
