//! The small pieces the sections are built from: buttons, labels, stacks and how a view fills
//! its section.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2_app_kit::{
    NSButton, NSColor, NSLayoutConstraintOrientation, NSStackView, NSTextField,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSArray, NSString};

/// A push button sending `action`; the caller sets its target.
pub(super) fn button(title: &NSString, action: Sel, mtm: MainThreadMarker) -> Retained<NSButton> {
    // SAFETY: the caller sets the target to an object that answers `action`.
    unsafe { NSButton::buttonWithTitle_target_action(title, None, Some(action), mtm) }
}

/// A label that wraps and can be selected, in the secondary colour when `secondary`.
pub(super) fn label(
    text: &NSString,
    secondary: bool,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let label = NSTextField::wrappingLabelWithString(text, mtm);
    label.setSelectable(true);
    // It wraps to the width it is given instead of asking for its whole text on one line.
    label.setContentCompressionResistancePriority_forOrientation(
        250.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    if secondary {
        label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    }
    label
}

pub(super) fn stack(
    views: &[&NSView],
    orientation: NSUserInterfaceLayoutOrientation,
    mtm: MainThreadMarker,
) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    stack.setOrientation(orientation);
    stack
}

/// `view` fills `container`.
pub(super) fn pin(view: &NSView, container: &NSView) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    for constraint in [
        view.leadingAnchor()
            .constraintEqualToAnchor(&container.leadingAnchor()),
        view.trailingAnchor()
            .constraintEqualToAnchor(&container.trailingAnchor()),
        view.topAnchor()
            .constraintEqualToAnchor(&container.topAnchor()),
        view.bottomAnchor()
            .constraintLessThanOrEqualToAnchor(&container.bottomAnchor()),
    ] {
        constraint.setActive(true);
    }
}
