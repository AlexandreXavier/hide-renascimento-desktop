//! The drag out of the window on Linux, through GTK, from the window that holds the webview. The
//! file goes as a `text/uri-list`, which file managers and browsers take, and the PNG itself as
//! `image/png`, for apps that take an image. GTK runs on the main thread, and only there.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};

/// What the drag offers, as `info` tells the data asked for.
const URI_LIST: u32 = 0;
const PNG: u32 = 1;

/// Begins the drag of `file`, the copy of `png`, from `window`. `taken` hears, once it ends,
/// whether something took it.
pub(super) fn start(
    window: &tauri::WebviewWindow,
    file: &Path,
    png: Vec<u8>,
    taken: impl FnOnce(bool) + 'static,
) {
    let (Ok(source), Ok(uri)) = (window.gtk_window(), glib::filename_to_uri(file, None)) else {
        return taken(false);
    };
    let targets = gtk::TargetList::new(&[
        gtk::TargetEntry::new("text/uri-list", gtk::TargetFlags::OTHER_APP, URI_LIST),
        gtk::TargetEntry::new("image/png", gtk::TargetFlags::OTHER_APP, PNG),
    ]);

    // Something asked for the data: it was dropped there, unless the drag then failed.
    let given = Rc::new(Cell::new(false));
    let failed = Rc::new(Cell::new(false));
    let handlers = Rc::new(RefCell::new(Vec::new()));
    let taken = RefCell::new(Some(taken));

    let asked = given.clone();
    handlers.borrow_mut().push(
        source.connect_drag_data_get(move |_, _, selection, info, _| {
            asked.set(true);
            match info {
                URI_LIST => {
                    selection.set_uris(&[uri.as_str()]);
                }
                PNG => selection.set(&gdk::Atom::intern("image/png"), 8, &png),
                _ => {}
            }
        }),
    );
    let refused = failed.clone();
    handlers
        .borrow_mut()
        .push(source.connect_drag_failed(move |_, _, _| {
            refused.set(true);
            glib::Propagation::Proceed
        }));
    let own = handlers.clone();
    let end = source.connect_drag_end(move |source, _| {
        for handler in own.borrow_mut().drain(..) {
            source.disconnect(handler);
        }
        if let Some(taken) = taken.borrow_mut().take() {
            taken(given.get() && !failed.get());
        }
    });
    handlers.borrow_mut().push(end);

    // The button held is the first; GTK takes the pointer from the webview.
    let begun =
        source.drag_begin_with_coordinates(&targets, gdk::DragAction::COPY, 1, None, -1, -1);
    if begun.is_none() {
        for handler in handlers.borrow_mut().drain(..) {
            source.disconnect(handler);
        }
    }
}
