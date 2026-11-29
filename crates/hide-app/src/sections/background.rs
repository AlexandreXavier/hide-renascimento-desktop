//! Work a section does off the main thread, so the window keeps responding. The answer comes back
//! to the main thread, and is used only if nothing newer happened in the section meanwhile.

use std::sync::Arc;

use dispatch2::{DispatchQueue, MainThreadBound};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, Message};

/// A section whose threads' answers count only while they are the newest.
pub(super) trait Answers: MainThreadOnly + Message + 'static {
    /// What an answer is for, given when the work was asked.
    type Ticket: Send + 'static;

    /// Whether nothing newer happened since `ticket` was given.
    fn is_current(&self, ticket: &Self::Ticket) -> bool;
}

/// A section, as a thread holds it to answer on the main thread.
pub(super) struct Bound<V>(Arc<MainThreadBound<Retained<V>>>);

impl<V> Clone for Bound<V> {
    fn clone(&self) -> Self {
        Bound(Arc::clone(&self.0))
    }
}

impl<V: Answers> Bound<V> {
    pub(super) fn new(view: &V) -> Self {
        Bound(Arc::new(MainThreadBound::new(view.retain(), view.mtm())))
    }

    /// Runs `work` on the main thread with the section, unless something newer happened there
    /// since `ticket`.
    pub(super) fn on_main(&self, ticket: V::Ticket, work: impl FnOnce(&V) + Send + 'static) {
        let view = Arc::clone(&self.0);
        DispatchQueue::main().exec_async(move || {
            let mtm = MainThreadMarker::new().expect("the main queue runs on the main thread");
            let view = view.get(mtm);
            if view.is_current(&ticket) {
                work(view);
            }
        });
    }
}
