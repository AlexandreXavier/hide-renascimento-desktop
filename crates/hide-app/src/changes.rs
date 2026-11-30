//! The contacts and the identity are one for the whole app, and more than one section shows them:
//! «Para» in Ocultar, «De» in Extrair, and Contactos. When one section changes them, it announces
//! the change here, and every section that shows them follows. Only on the main thread.

use std::cell::RefCell;
use std::rc::Rc;

/// What changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    /// A contact was saved, renamed, verified or removed.
    Contacts,
    /// A contact's code was replaced: whoever had `from` is now `to`, under the same name.
    CodeReplaced { from: String, to: String },
    /// The identity of this Mac was created.
    Identity,
}

type Watcher = Rc<dyn Fn(&Change)>;

thread_local! {
    static WATCHERS: RefCell<Vec<Watcher>> = const { RefCell::new(Vec::new()) };
}

/// Runs `follow` after every change announced from now on. A section gives a closure that holds
/// it weakly, so that it does nothing once the section is gone.
pub(crate) fn watch(follow: impl Fn(&Change) + 'static) {
    WATCHERS.with(|watchers| watchers.borrow_mut().push(Rc::new(follow)));
}

/// Tells every section that shows the contacts or the identity that `change` happened.
pub(crate) fn announce(change: Change) {
    // Copied first, so that a watcher may watch or announce in its turn.
    let watchers: Vec<Watcher> = WATCHERS.with(|watchers| watchers.borrow().clone());
    for follow in watchers {
        follow(&change);
    }
}
