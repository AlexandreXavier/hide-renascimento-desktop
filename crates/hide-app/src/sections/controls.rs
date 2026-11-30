//! The small pieces the sections are built from: buttons, labels, spinners, stacks, the two
//! columns and how a view fills its section.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{AllocAnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSButton, NSColor, NSFont, NSImage, NSImageView, NSLayoutAttribute,
    NSLayoutConstraintOrientation, NSProgressIndicator, NSProgressIndicatorStyle, NSStackView,
    NSStackViewDistribution, NSTextField, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSArray, NSData, NSEdgeInsets, NSString};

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

/// A spinner, shown only while it turns ([`animate`]).
pub(super) fn spinner(mtm: MainThreadMarker) -> Retained<NSProgressIndicator> {
    let spinner = NSProgressIndicator::new(mtm);
    spinner.setStyle(NSProgressIndicatorStyle::Spinning);
    spinner.setDisplayedWhenStopped(false);
    spinner
}

pub(super) fn animate(spinner: &NSProgressIndicator, on: bool) {
    // SAFETY: a nil sender is allowed.
    unsafe {
        if on {
            spinner.startAnimation(None);
        } else {
            spinner.stopAnimation(None);
        }
    }
    spinner.setHidden(!on);
}

/// An image file as AppKit shows it; `None` when it cannot.
pub(super) fn image(file: &[u8]) -> Option<Retained<NSImage>> {
    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(file))
}

/// The image as wide as its column, at a fixed height.
pub(super) fn image_box(image: &NSImageView, column: &NSStackView) {
    // An image view asks for the image's own size, and a photo's pixels would push the columns
    // past the window: it takes the box it is given and scales the image into it.
    for orientation in [
        NSLayoutConstraintOrientation::Horizontal,
        NSLayoutConstraintOrientation::Vertical,
    ] {
        image.setContentCompressionResistancePriority_forOrientation(250.0, orientation);
    }
    for constraint in [
        image
            .widthAnchor()
            .constraintEqualToAnchor(&column.widthAnchor()),
        image.heightAnchor().constraintEqualToConstant(240.0),
    ] {
        constraint.setActive(true);
    }
}

/// Two columns side by side in `row`, as on a wide iPad.
pub(super) fn columns(row: &NSStackView, views: &[&NSStackView]) {
    for view in views {
        row.addArrangedSubview(view);
        // A wrapping label otherwise asks for its whole text on one line, and pushes the
        // columns past the window.
        let items = view.arrangedSubviews();
        for index in 0..items.count() {
            items
                .objectAtIndex(index)
                .widthAnchor()
                .constraintLessThanOrEqualToAnchor(&view.widthAnchor())
                .setActive(true);
        }
    }
    row.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    row.setDistribution(NSStackViewDistribution::FillEqually);
    row.setAlignment(NSLayoutAttribute::Top);
    row.setSpacing(24.0);
    row.setEdgeInsets(NSEdgeInsets {
        top: 20.0,
        left: 20.0,
        bottom: 20.0,
        right: 20.0,
    });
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

/// A label for what went wrong, in red, hidden until there is something to say.
pub(super) fn failure_label(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let failure = label(&NSString::new(), false, mtm);
    failure.setTextColor(Some(&NSColor::systemRedColor()));
    failure.setHidden(true);
    failure
}

/// The small title over a group of controls.
pub(super) fn header(text: &NSString, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let header = NSTextField::labelWithString(text, mtm);
    header.setFont(Some(&NSFont::boldSystemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    header.setTextColor(Some(&NSColor::secondaryLabelColor()));
    header
}

/// A vertical stack whose views are as wide as it is.
pub(super) fn column(views: &[&NSView], mtm: MainThreadMarker) -> Retained<NSStackView> {
    let column = stack(views, NSUserInterfaceLayoutOrientation::Vertical, mtm);
    column.setAlignment(NSLayoutAttribute::Leading);
    for view in views {
        view.widthAnchor()
            .constraintLessThanOrEqualToAnchor(&column.widthAnchor())
            .setActive(true);
    }
    column
}
