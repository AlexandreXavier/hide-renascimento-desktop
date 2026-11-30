//! Where Ocultar is: the cover as far as it got, and the step of the message, from being written
//! to the result leaving the app. The section shows what this says, and nothing else decides it.
//!
//! Opening a cover and hiding run on a thread of their own. Each is given a [`Ticket`], and its
//! answer counts only if nothing newer happened since: a new cover replaces one still opening and
//! cancels a hide under way, and starting over cancels both.

use hide_core::{Contact, CoverImage, HiddenImage, HideError};

/// The cover image, as far as it got.
#[derive(Debug, Default)]
pub enum CoverState {
    #[default]
    None,
    Opening,
    Ready(CoverImage),
    Failed(HideError),
}

/// The message's step.
#[derive(Debug, Default)]
pub enum HideStage {
    /// Being written, or changed after a result was closed.
    #[default]
    Editing,
    /// Being hidden: the message is read-only until the answer, so the result carries what is
    /// shown.
    Hiding,
    /// The hide failed; the message can be changed and hidden again.
    Failed(HideError),
    /// The image written, once it gave the message back, and whether it has left the app (saved,
    /// dragged out, copied or shared). From then on the message is done with.
    Result { image: HiddenImage, delivered: bool },
}

/// Why Ocultar cannot go ahead yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    NoCover,
    CoverTooSmall,
    EmptyMessage,
    TooLong { by: usize },
}

/// What a thread's answer is for. It counts only while it is the flow's newest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

#[derive(Debug, Default)]
pub struct HideFlow {
    /// Counts the covers chosen, the hides and the new starts.
    generation: u64,
    cover: CoverState,
    stage: HideStage,
    /// Whom the message is for: a contact, or anyone (`None`), as «Para» says.
    recipient: Option<Contact>,
}

impl HideFlow {
    pub fn cover(&self) -> &CoverState {
        &self.cover
    }

    pub fn stage(&self) -> &HideStage {
        &self.stage
    }

    /// The newest ticket: the result shown is the answer to it.
    pub fn ticket(&self) -> Ticket {
        Ticket(self.generation)
    }

    pub fn is_current(&self, ticket: Ticket) -> bool {
        ticket == self.ticket()
    }

    /// The result shown, if one is.
    pub fn result(&self) -> Option<&HiddenImage> {
        match &self.stage {
            HideStage::Result { image, .. } => Some(image),
            _ => None,
        }
    }

    /// A cover can be chosen at any time but while the result is shown.
    pub fn takes_a_cover(&self) -> bool {
        self.result().is_none()
    }

    /// The message can be changed while it is written, not while it is hidden.
    pub fn message_is_editable(&self) -> bool {
        matches!(self.stage, HideStage::Editing | HideStage::Failed(_))
    }

    /// A new cover is opening: it replaces the one before, and a hide under way stops. `None`
    /// while the result is shown, which takes no cover.
    pub fn open_cover(&mut self) -> Option<Ticket> {
        if !self.takes_a_cover() {
            return None;
        }
        let ticket = self.next();
        self.cover = CoverState::Opening;
        self.stage = HideStage::Editing;
        Some(ticket)
    }

    /// The cover opened, or why not. `false` when a newer one replaced it.
    pub fn cover_opened(&mut self, ticket: Ticket, opened: Result<CoverImage, HideError>) -> bool {
        if !self.is_current(ticket) {
            return false;
        }
        self.cover = match opened {
            Ok(cover) => CoverState::Ready(cover),
            Err(error) => CoverState::Failed(error),
        };
        true
    }

    /// The contact the message is addressed to, or `None` for an open message that anyone
    /// extracts.
    pub fn recipient(&self) -> Option<&Contact> {
        self.recipient.as_ref()
    }

    /// «Para»: a contact, or anyone.
    pub fn set_recipient(&mut self, recipient: Option<Contact>) {
        self.recipient = recipient;
    }

    /// How many bytes of UTF-8 the message can have in the cover, once it is open: fewer when it
    /// is addressed, for its envelope takes part of the space.
    pub fn capacity(&self) -> Option<usize> {
        match &self.cover {
            CoverState::Ready(cover) if self.recipient.is_some() => {
                Some(cover.addressed_capacity())
            }
            CoverState::Ready(cover) => Some(cover.open_capacity()),
            _ => None,
        }
    }

    /// Why a message of `text_bytes` cannot be hidden in the cover, or `None` when it can.
    pub fn blocker(&self, text_bytes: usize) -> Option<Blocker> {
        let Some(capacity) = self.capacity() else {
            return Some(Blocker::NoCover);
        };
        if capacity == 0 {
            Some(Blocker::CoverTooSmall)
        } else if text_bytes == 0 {
            Some(Blocker::EmptyMessage)
        } else if text_bytes > capacity {
            Some(Blocker::TooLong {
                by: text_bytes - capacity,
            })
        } else {
            None
        }
    }

    /// Whether «Ocultar mensagem» goes ahead now with a message of `text_bytes`.
    pub fn can_hide(&self, text_bytes: usize) -> bool {
        self.message_is_editable() && self.blocker(text_bytes).is_none()
    }

    /// The hide of a message of `text_bytes` begins, in the cover given back; `None` when it
    /// cannot go ahead.
    pub fn start_hiding(&mut self, text_bytes: usize) -> Option<(Ticket, CoverImage)> {
        if !self.can_hide(text_bytes) {
            return None;
        }
        let CoverState::Ready(cover) = &self.cover else {
            return None;
        };
        let cover = cover.clone();
        let ticket = self.next();
        self.stage = HideStage::Hiding;
        Some((ticket, cover))
    }

    /// The hide's answer. `false` when it was cancelled.
    pub fn hidden(&mut self, ticket: Ticket, hidden: Result<HiddenImage, HideError>) -> bool {
        if !self.is_current(ticket) || !matches!(self.stage, HideStage::Hiding) {
            return false;
        }
        self.stage = match hidden {
            Ok(image) => HideStage::Result {
                image,
                delivered: false,
            },
            Err(error) => HideStage::Failed(error),
        };
        true
    }

    /// The result shown left the app.
    pub fn delivered(&mut self) {
        if let HideStage::Result { delivered, .. } = &mut self.stage {
            *delivered = true;
        }
    }

    /// The result of `ticket` left the app, if it is still the one shown.
    pub fn delivered_for(&mut self, ticket: Ticket) {
        if self.is_current(ticket) {
            self.delivered();
        }
    }

    /// «Fechar» on the result. Once the image has left the app, Ocultar starts again from
    /// nothing, and this says `true`; before that, the cover and the message are kept to be
    /// changed.
    pub fn close_result(&mut self) -> bool {
        match self.stage {
            HideStage::Result {
                delivered: true, ..
            } => {
                self.start_over();
                true
            }
            HideStage::Result { .. } => {
                self.stage = HideStage::Editing;
                false
            }
            _ => false,
        }
    }

    /// No cover, anyone as the recipient and no result; whatever a thread is doing no longer
    /// counts.
    pub fn start_over(&mut self) {
        self.next();
        self.recipient = None;
        self.cover = CoverState::None;
        self.stage = HideStage::Editing;
    }

    fn next(&mut self) -> Ticket {
        self.generation += 1;
        self.ticket()
    }
}
