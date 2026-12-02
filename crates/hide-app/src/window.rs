//! The one window: the three sections in a segmented control of the toolbar.

use std::cell::OnceCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSBackingStoreType, NSMenuItem, NSPasteboard, NSResponder,
    NSSegmentSwitchTracking, NSSegmentedControl, NSTabView, NSTabViewItem, NSTabViewType,
    NSToolbar, NSToolbarDelegate, NSToolbarItem, NSToolbarItemIdentifier, NSView, NSWindow,
    NSWindowController, NSWindowStyleMask, NSWindowToolbarStyle,
};
use objc2_foundation::{
    NSArray, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string,
};

use crate::sections::{self, ContactsView, ExtractView};
use crate::text::tr;
use crate::{ContactLink, ReceivedImage, Section};

/// The accessibility identifier of the segmented control, as on the iPhone, for the UI tests.
const SECTIONS_IDENTIFIER: &str = "seccoes";

fn sections_item_identifier() -> &'static NSToolbarItemIdentifier {
    ns_string!("uk.hideapp.hide.sections")
}

#[derive(Default)]
pub(crate) struct Ivars {
    tabs: OnceCell<Retained<NSTabView>>,
    segmented: OnceCell<Retained<NSSegmentedControl>>,
}

define_class!(
    #[unsafe(super(NSWindowController, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HIDEMainWindowController"]
    #[ivars = Ivars]
    pub(crate) struct MainWindowController;

    impl MainWindowController {
        /// The action of the segmented control and of ⌘1, ⌘2 and ⌘3 in the Janela menu.
        #[unsafe(method(selectSection:))]
        fn select_section(&self, sender: Option<&AnyObject>) {
            let index = match sender {
                Some(s) => match s.downcast_ref::<NSSegmentedControl>() {
                    Some(control) => control.selectedSegment(),
                    None => s.downcast_ref::<NSMenuItem>().map_or(-1, |item| item.tag()),
                },
                None => -1,
            };
            if let Some(section) = Section::at(index) {
                self.show(section);
            }
        }

        /// Ficheiro → Abrir… (⌘O) goes to the section shown, when it opens images.
        #[unsafe(method(openDocument:))]
        fn open_document(&self, sender: Option<&AnyObject>) {
            if let Some(view) = self.shown_view_answering(sel!(openDocument:)) {
                // SAFETY: the view answers openDocument:, which takes the sender.
                let () = unsafe { msg_send![&*view, openDocument: sender] };
            }
        }

        /// Ficheiro → Guardar… (⌘S) goes to the section shown, when it saves a result.
        #[unsafe(method(saveDocument:))]
        fn save_document(&self, sender: Option<&AnyObject>) {
            if let Some(view) = self.shown_view_answering(sel!(saveDocument:)) {
                // SAFETY: the view answers saveDocument:, which takes the sender.
                let () = unsafe { msg_send![&*view, saveDocument: sender] };
            }
        }

        /// Editar → Colar (⌘V) goes to the section shown, when it takes images and nothing in it
        /// is the first responder. In Contactos, an image goes to Extrair, unless «Adicionar
        /// contacto» is open there.
        #[unsafe(method(paste:))]
        fn paste(&self, sender: Option<&AnyObject>) {
            if self.pasted_image_goes_elsewhere() {
                if let Some(image) = ReceivedImage::from_pasteboard(&NSPasteboard::generalPasteboard())
                {
                    self.receive(image);
                }
            } else if let Some(view) = self.shown_view_answering(sel!(paste:)) {
                // SAFETY: the view answers paste:, which takes the sender.
                let () = unsafe { msg_send![&*view, paste: sender] };
            }
        }

        /// Editar → Copiar (⌘C) goes to the section shown, when it copies something and nothing
        /// in it is the first responder: the result of Ocultar.
        #[unsafe(method(copy:))]
        fn copy(&self, sender: Option<&AnyObject>) {
            if let Some(view) = self.shown_view_answering(sel!(copy:)) {
                // SAFETY: the view answers copy:, which takes the sender.
                let () = unsafe { msg_send![&*view, copy: sender] };
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            match item.action() {
                Some(action) if action == sel!(paste:) && self.pasted_image_goes_elsewhere() => {
                    ReceivedImage::is_offered_by(&NSPasteboard::generalPasteboard())
                }
                Some(action)
                    if action == sel!(openDocument:)
                        || action == sel!(saveDocument:)
                        || action == sel!(paste:)
                        || action == sel!(copy:) =>
                {
                    // The section says whether it can, now.
                    self.shown_view_answering(action)
                        .is_some_and(|view| validates(&view, item))
                }
                _ => true,
            }
        }
    }

    unsafe impl NSObjectProtocol for MainWindowController {}

    unsafe impl NSToolbarDelegate for MainWindowController {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn toolbar_item(
            &self,
            _toolbar: &NSToolbar,
            identifier: &NSToolbarItemIdentifier,
            _will_be_inserted: bool,
        ) -> Option<Retained<NSToolbarItem>> {
            (identifier == sections_item_identifier()).then(|| self.sections_item())
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn default_identifiers(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSToolbarItemIdentifier>> {
            NSArray::from_slice(&[sections_item_identifier()])
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed_identifiers(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSToolbarItemIdentifier>> {
            NSArray::from_slice(&[sections_item_identifier()])
        }
    }
);

/// The size of the window's content: 900 × 600 points. In a Debug build launched by a UI test
/// (`HIDE_UI_TEST_IDENTITY` set), `HIDE_UI_TEST_WINDOW=<width>x<height>` says another, so the
/// Mac App Store screenshots show the window as large as their canvas wants.
fn content_size() -> NSSize {
    #[cfg(debug_assertions)]
    if std::env::var_os("HIDE_UI_TEST_IDENTITY").is_some()
        && let Ok(size) = std::env::var("HIDE_UI_TEST_WINDOW")
        && let Some((width, height)) = size.split_once('x')
        && let (Ok(width), Ok(height)) = (width.parse::<f64>(), height.parse::<f64>())
        && width >= 720.
        && height >= 480.
    {
        return NSSize::new(width, height);
    }
    NSSize::new(900., 600.)
}

impl MainWindowController {
    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: the window controller owns the window, so it is not released when closed.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0., 0.), content_size()),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        window.setTitle(&tr("HIDE"));
        window.setContentMinSize(NSSize::new(720., 480.));

        // One tab per section, without tabs: switching keeps each section's views and state.
        let tabs = NSTabView::new(mtm);
        tabs.setTabViewType(NSTabViewType::NoTabsNoBorder);
        for section in Section::ALL {
            let item = NSTabViewItem::new();
            item.setView(Some(&sections::view(section, mtm)));
            tabs.addTabViewItem(&item);
        }
        window.setContentView(Some(&tabs));

        let this = Self::alloc(mtm).set_ivars(Ivars::default());
        // SAFETY: initWithWindow: is NSWindowController's designated initialiser.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithWindow: &*window] };
        let _ = this.ivars().tabs.set(tabs);

        let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), ns_string!("main"));
        toolbar.setDelegate(Some(ProtocolObject::from_ref(&*this)));
        // centeredItemIdentifiers (plural) needs macOS 13.
        #[allow(deprecated)]
        toolbar.setCenteredItemIdentifier(Some(sections_item_identifier()));
        window.setToolbar(Some(&toolbar));
        window.setToolbarStyle(NSWindowToolbarStyle::Unified);
        window.center();
        this.show(Section::default());
        this
    }

    fn sections_item(&self) -> Retained<NSToolbarItem> {
        let mtm = self.mtm();
        let labels: Vec<Retained<NSString>> =
            Section::ALL.iter().map(|s| tr(s.title_key())).collect();
        // SAFETY: the target is self, which answers selectSection:.
        let control = unsafe {
            NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                &NSArray::from_retained_slice(&labels),
                NSSegmentSwitchTracking::SelectOne,
                Some(self),
                Some(sel!(selectSection:)),
                mtm,
            )
        };
        control.setAccessibilityIdentifier(Some(&NSString::from_str(SECTIONS_IDENTIFIER)));
        let selected = self.ivars().tabs.get().map_or(0, |tabs| {
            tabs.selectedTabViewItem()
                .map_or(0, |item| tabs.indexOfTabViewItem(&item))
        });
        control.setSelectedSegment(selected);
        let _ = self.ivars().segmented.set(control.clone());

        let item = NSToolbarItem::initWithItemIdentifier(
            NSToolbarItem::alloc(mtm),
            sections_item_identifier(),
        );
        item.setView(Some(&control));
        item
    }

    /// An image dropped on the Dock icon, opened with «Abrir com» or pasted in Contactos: the
    /// window comes forward on Extrair, which extracts it. The other sections keep what they had.
    pub(crate) fn receive(&self, image: ReceivedImage) {
        self.show(Section::Extract);
        let extract = self
            .section_view(Section::Extract)
            .and_then(|view| view.downcast::<ExtractView>().ok());
        if let Some(extract) = extract {
            extract.receive(image.into());
        }
        // SAFETY: a nil sender is allowed.
        unsafe { self.showWindow(None) };
    }

    /// A contact link the app was opened with: the window comes forward on Contactos, with
    /// «Adicionar contacto» filled in from it, in place of one already open. The other sections
    /// keep what they had.
    pub(crate) fn open_link(&self, link: &ContactLink) {
        self.show(Section::Contacts);
        if let Some(contacts) = self.contacts_view() {
            contacts.add_contact(link.text());
        }
        // SAFETY: a nil sender is allowed.
        unsafe { self.showWindow(None) };
    }

    fn contacts_view(&self) -> Option<Retained<ContactsView>> {
        self.section_view(Section::Contacts)?
            .downcast::<ContactsView>()
            .ok()
    }

    fn section_view(&self, section: Section) -> Option<Retained<NSView>> {
        let tabs = self.ivars().tabs.get()?;
        tabs.tabViewItemAtIndex(section.index()).view(self.mtm())
    }

    /// The section shown.
    fn shown(&self) -> Option<Section> {
        let tabs = self.ivars().tabs.get()?;
        let item = tabs.selectedTabViewItem()?;
        Section::at(tabs.indexOfTabViewItem(&item))
    }

    /// Whether an image pasted now goes to another section than the one shown.
    fn pasted_image_goes_elsewhere(&self) -> bool {
        let adding_contact = self
            .contacts_view()
            .is_some_and(|contacts| contacts.is_adding_contact());
        self.shown()
            .is_some_and(|shown| shown.where_a_pasted_image_goes(adding_contact) != shown)
    }

    /// The root view of the section shown, if it answers `action`.
    fn shown_view_answering(&self, action: Sel) -> Option<Retained<NSView>> {
        let view = self
            .ivars()
            .tabs
            .get()?
            .selectedTabViewItem()?
            .view(self.mtm())?;
        view.respondsToSelector(action).then_some(view)
    }

    fn show(&self, section: Section) {
        if let Some(tabs) = self.ivars().tabs.get() {
            tabs.selectTabViewItemAtIndex(section.index());
        }
        if let Some(control) = self.ivars().segmented.get() {
            control.setSelectedSegment(section.index());
        }
    }
}

/// Whether `view` enables `item`, when it validates its items at all.
fn validates(view: &NSView, item: &NSMenuItem) -> bool {
    if !view.respondsToSelector(sel!(validateMenuItem:)) {
        return true;
    }
    // SAFETY: the view answers validateMenuItem:, which takes the item and returns a BOOL.
    unsafe { msg_send![view, validateMenuItem: item] }
}
