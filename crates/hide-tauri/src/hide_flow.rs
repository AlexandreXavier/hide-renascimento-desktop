//! Where Ocultar is, as on the Mac (crates/hide-app/src/sections/hide/flow.rs): the cover as far
//! as it got, and the step of the message, from being written to the result leaving the app. The
//! interface shows what [`HideFlow::view`] says, and nothing else decides it.
//!
//! Opening a cover and hiding run off the interface's thread. Each is given a [`Ticket`], and its
//! answer counts only if nothing newer happened since: a new cover replaces one still opening and
//! cancels a hide under way, and starting over cancels both.

use hide_core::{CoverImage, HiddenImage, HideError, Size};
use serde::Serialize;

/// The cover image, as far as it got. A cover that did not open keeps the code of why: the
/// engine's, or `HEIC_UNSUPPORTED`.
#[derive(Debug, Default)]
enum CoverState {
    #[default]
    None,
    Opening,
    Ready(CoverImage),
    Failed(&'static str),
}

/// The message's step.
#[derive(Debug, Default)]
enum Stage {
    /// Being written, or changed after a result was closed.
    #[default]
    Editing,
    /// Being hidden: the message is read-only until the answer, so the result carries what is
    /// shown.
    Hiding,
    /// The hide failed; the message can be changed and hidden again.
    Failed(HideError),
    /// The image written, once it gave the message back, and whether it has left the app (saved,
    /// copied or dragged out). From then on the message is done with.
    Result { image: HiddenImage, delivered: bool },
}

/// What a thread's answer is for. It counts only while it is the flow's newest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ticket(u64);

#[derive(Debug, Default)]
pub(crate) struct HideFlow {
    /// Counts the covers chosen, the hides and the new starts.
    generation: u64,
    cover: CoverState,
    stage: Stage,
}

/// A size in pixels, as the interface shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct SizeView {
    pub width: usize,
    pub height: usize,
}

impl From<Size> for SizeView {
    fn from(size: Size) -> Self {
        SizeView {
            width: size.width,
            height: size.height,
        }
    }
}

/// The cover as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum CoverView {
    None,
    Opening,
    /// The size the message is written at, and the size it was reduced from, if it was.
    Ready {
        width: usize,
        height: usize,
        reduced_from: Option<SizeView>,
    },
    Failed {
        code: &'static str,
    },
}

/// The space in the cover for the message written, or what is missing to hide it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Space {
    /// No cover is open yet.
    NoCover,
    /// The cover has no room for any message.
    CoverTooSmall,
    /// Nothing is written yet; `capacity` bytes fit.
    EmptyMessage { capacity: usize },
    /// The message, of `bytes` bytes of UTF-8, has `by` more than the `capacity` of the cover.
    TooLong {
        bytes: usize,
        capacity: usize,
        by: usize,
    },
    /// The message fits.
    Fits { bytes: usize, capacity: usize },
}

impl Space {
    /// The space for a message of `bytes` bytes in a cover of `capacity`, if one is open.
    fn of(bytes: usize, capacity: Option<usize>) -> Space {
        match capacity {
            None => Space::NoCover,
            Some(0) => Space::CoverTooSmall,
            Some(capacity) if bytes == 0 => Space::EmptyMessage { capacity },
            Some(capacity) if bytes > capacity => Space::TooLong {
                bytes,
                capacity,
                by: bytes - capacity,
            },
            Some(capacity) => Space::Fits { bytes, capacity },
        }
    }
}

/// The result as the interface shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResultView {
    /// Which result it is: a new one has another.
    pub id: u64,
    pub width: usize,
    pub height: usize,
    /// Whether it has left the app.
    pub delivered: bool,
}

/// Everything Ocultar shows, for the message the interface holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HideView {
    pub cover: CoverView,
    pub space: Space,
    /// Whether the message can be changed: not while it is hidden.
    pub editable: bool,
    /// Whether «Ocultar mensagem» goes ahead now.
    pub can_hide: bool,
    /// Whether the message is being hidden.
    pub hiding: bool,
    /// The code of why the last hide failed, the engine's.
    pub failure: Option<&'static str>,
    pub result: Option<ResultView>,
}

impl HideFlow {
    /// The newest ticket: the result shown is the answer to it.
    fn ticket(&self) -> Ticket {
        Ticket(self.generation)
    }

    fn is_current(&self, ticket: Ticket) -> bool {
        ticket == self.ticket()
    }

    /// A new cover is opening: it replaces the one before, and a hide under way stops. `None`
    /// while the result is shown, which takes no cover.
    pub(crate) fn open_cover(&mut self) -> Option<Ticket> {
        if self.result().is_some() {
            return None;
        }
        let ticket = self.next();
        self.cover = CoverState::Opening;
        self.stage = Stage::Editing;
        Some(ticket)
    }

    /// The cover opened, or the code of why not. `false` when a newer one replaced it.
    pub(crate) fn cover_opened(
        &mut self,
        ticket: Ticket,
        opened: Result<CoverImage, &'static str>,
    ) -> bool {
        if !self.is_current(ticket) {
            return false;
        }
        self.cover = match opened {
            Ok(cover) => CoverState::Ready(cover),
            Err(code) => CoverState::Failed(code),
        };
        true
    }

    /// What Ocultar shows with `text` as the message.
    /// The result shown, if one is.
    pub(crate) fn result(&self) -> Option<&HiddenImage> {
        match &self.stage {
            Stage::Result { image, .. } => Some(image),
            _ => None,
        }
    }

    /// The message can be changed while it is written, not while it is hidden.
    fn message_is_editable(&self) -> bool {
        matches!(self.stage, Stage::Editing | Stage::Failed(_))
    }

    /// The hide of `text` begins, in the cover given back; `None` when it cannot go ahead.
    pub(crate) fn start_hiding(&mut self, text: &str) -> Option<(Ticket, CoverImage)> {
        if !self.message_is_editable() {
            return None;
        }
        if !matches!(Space::of(text.len(), self.capacity()), Space::Fits { .. }) {
            return None;
        }
        let CoverState::Ready(cover) = &self.cover else {
            return None;
        };
        let cover = cover.clone();
        let ticket = self.next();
        self.stage = Stage::Hiding;
        Some((ticket, cover))
    }

    /// The hide's answer. `false` when it was cancelled.
    pub(crate) fn hidden(
        &mut self,
        ticket: Ticket,
        hidden: Result<HiddenImage, HideError>,
    ) -> bool {
        if !self.is_current(ticket) || !matches!(self.stage, Stage::Hiding) {
            return false;
        }
        self.stage = match hidden {
            Ok(image) => Stage::Result {
                image,
                delivered: false,
            },
            Err(error) => Stage::Failed(error),
        };
        true
    }

    /// The result shown left the app: saved, copied or dragged out.
    pub(crate) fn delivered(&mut self) {
        if let Stage::Result { delivered, .. } = &mut self.stage {
            *delivered = true;
        }
    }

    /// «Fechar» on the result. Once the image has left the app, Ocultar starts again from
    /// nothing, and this says `true`; before that, the cover and the message are kept to be
    /// changed.
    pub(crate) fn close_result(&mut self) -> bool {
        match self.stage {
            Stage::Result {
                delivered: true, ..
            } => {
                self.start_over();
                true
            }
            Stage::Result { .. } => {
                self.stage = Stage::Editing;
                false
            }
            _ => false,
        }
    }

    /// «Nova mensagem»: no cover and no result; whatever a thread is doing no longer counts.
    pub(crate) fn start_over(&mut self) {
        self.next();
        self.cover = CoverState::None;
        self.stage = Stage::Editing;
    }

    /// How many bytes of UTF-8 an open message can have in the cover, once it is open.
    fn capacity(&self) -> Option<usize> {
        match &self.cover {
            CoverState::Ready(cover) => Some(cover.open_capacity()),
            _ => None,
        }
    }

    pub(crate) fn view(&self, text: &str) -> HideView {
        let space = Space::of(text.len(), self.capacity());
        let cover = match &self.cover {
            CoverState::None => CoverView::None,
            CoverState::Opening => CoverView::Opening,
            CoverState::Ready(cover) => CoverView::Ready {
                width: cover.size().width,
                height: cover.size().height,
                reduced_from: cover.is_reduced().then(|| cover.original_size().into()),
            },
            CoverState::Failed(code) => CoverView::Failed { code },
        };
        let editable = self.message_is_editable();
        let result = match &self.stage {
            Stage::Result { image, delivered } => Some(ResultView {
                id: self.generation,
                width: image.size.width,
                height: image.size.height,
                delivered: *delivered,
            }),
            _ => None,
        };
        HideView {
            cover,
            space,
            editable,
            can_hide: editable && matches!(space, Space::Fits { .. }),
            hiding: matches!(self.stage, Stage::Hiding),
            failure: match self.stage {
                Stage::Failed(error) => Some(error.code()),
                _ => None,
            },
            result,
        }
    }

    fn next(&mut self) -> Ticket {
        self.generation += 1;
        self.ticket()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hide_core::Hide;
    use hide_pc::PcDecoder;

    fn hide() -> Hide {
        Hide::new(PcDecoder)
    }

    /// A photo of `width` × `height` as a PNG: a gentle pattern, as a photo has.
    fn photo(width: usize, height: usize) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let r = (x * 255 / width.max(1)) as u8;
                let g = (y * 255 / height.max(1)) as u8;
                let b = ((x * 7 + y * 13) % 64 + 96) as u8;
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&rgba).unwrap();
        writer.finish().unwrap();
        file
    }

    /// A flow whose cover is the photo of `width` × `height`.
    fn with_cover(width: usize, height: usize) -> HideFlow {
        let mut flow = HideFlow::default();
        let ticket = flow.open_cover().unwrap();
        let cover = hide_pc::cover(&hide(), &photo(width, height)).map_err(|e| e.code());
        assert!(flow.cover_opened(ticket, cover));
        flow
    }

    #[test]
    fn ocultar_starts_with_no_cover() {
        let view = HideFlow::default().view("");
        assert_eq!(view.cover, CoverView::None);
        assert_eq!(view.space, Space::NoCover);
        assert!(!view.can_hide);
        assert!(view.editable);
        assert_eq!(view.result, None);
    }

    #[test]
    fn a_cover_opening_then_open_shows_the_size_it_is_written_at() {
        let mut flow = HideFlow::default();
        let ticket = flow.open_cover().unwrap();
        assert_eq!(flow.view("").cover, CoverView::Opening);

        let cover = hide_pc::cover(&hide(), &photo(640, 480)).map_err(|e| e.code());
        assert!(flow.cover_opened(ticket, cover));
        assert_eq!(
            flow.view("").cover,
            CoverView::Ready {
                width: 640,
                height: 480,
                reduced_from: None
            }
        );
    }

    #[test]
    fn a_cover_longer_than_1280_px_says_from_what_size_it_was_reduced() {
        let view = with_cover(2000, 1500).view("");
        assert_eq!(
            view.cover,
            CoverView::Ready {
                width: 1280,
                height: 960,
                reduced_from: Some(SizeView {
                    width: 2000,
                    height: 1500
                })
            }
        );
    }

    #[test]
    fn a_cover_that_does_not_open_says_why() {
        let mut flow = HideFlow::default();
        let ticket = flow.open_cover().unwrap();
        assert!(flow.cover_opened(ticket, Err("HEIC_UNSUPPORTED")));
        let view = flow.view("Olá");
        assert_eq!(
            view.cover,
            CoverView::Failed {
                code: "HEIC_UNSUPPORTED"
            }
        );
        assert_eq!(view.space, Space::NoCover);
    }

    /// 578 bytes fit in a cover of 640 × 480, as the HIDE web counts them.
    const CAPACITY_640: usize = 578;

    #[test]
    fn the_space_says_what_fits_and_what_is_missing() {
        let flow = with_cover(640, 480);
        let empty = flow.view("");
        assert_eq!(
            empty.space,
            Space::EmptyMessage {
                capacity: CAPACITY_640
            }
        );
        assert!(!empty.can_hide, "an empty message is not hidden");

        // Bytes of UTF-8: «ç» and «ã» take two each.
        let written = flow.view("Olá — ação");
        assert_eq!(
            written.space,
            Space::Fits {
                bytes: 15,
                capacity: CAPACITY_640
            }
        );
        assert!(written.can_hide);

        let too_long = flow.view(&"a".repeat(CAPACITY_640 + 3));
        assert_eq!(
            too_long.space,
            Space::TooLong {
                bytes: CAPACITY_640 + 3,
                capacity: CAPACITY_640,
                by: 3
            }
        );
        assert!(!too_long.can_hide);
        assert!(
            flow.view(&"a".repeat(CAPACITY_640)).can_hide,
            "a full cover"
        );
    }

    #[test]
    fn a_cover_too_small_for_any_message_says_so() {
        let view = with_cover(64, 64).view("Olá");
        assert_eq!(view.space, Space::CoverTooSmall);
        assert!(!view.can_hide);
    }

    /// `text` hidden in the flow's cover, as the app does it off the interface's thread.
    fn hidden(flow: &mut HideFlow, text: &str) {
        let (ticket, cover) = flow.start_hiding(text).expect("Ocultar goes ahead");
        let image = hide().hide(text, &cover);
        assert!(flow.hidden(ticket, image));
    }

    #[test]
    fn the_message_is_hidden_and_the_result_shown_with_its_size() {
        let mut flow = with_cover(640, 480);
        let (ticket, cover) = flow.start_hiding("Olá").expect("Ocultar goes ahead");
        let hiding = flow.view("Olá");
        assert!(hiding.hiding);
        assert!(
            !hiding.editable,
            "the message is read-only while it is hidden"
        );
        assert!(!hiding.can_hide);

        assert!(flow.hidden(ticket, hide().hide("Olá", &cover)));
        let view = flow.view("Olá");
        assert!(!view.hiding);
        let result = view.result.expect("the result is shown");
        assert_eq!((result.width, result.height), (640, 480));
        assert!(!result.delivered, "it has not left the app yet");
        let png = &flow.result().unwrap().png;
        assert_eq!(
            hide().extract(png).unwrap().text,
            "Olá",
            "the image gives the message back"
        );
    }

    #[test]
    fn a_message_that_cannot_be_hidden_does_not_start() {
        let mut flow = with_cover(640, 480);
        assert!(flow.start_hiding("").is_none());
        assert!(flow.start_hiding(&"a".repeat(CAPACITY_640 + 1)).is_none());
        assert!(
            HideFlow::default().start_hiding("Olá").is_none(),
            "no cover"
        );
    }

    #[test]
    fn a_hide_that_fails_says_why_and_the_message_can_be_changed() {
        let mut flow = with_cover(640, 480);
        let (ticket, _) = flow.start_hiding("Olá").unwrap();
        assert!(flow.hidden(ticket, Err(HideError::VerificationFailed)));
        let view = flow.view("Olá");
        assert_eq!(view.failure, Some("VERIFICATION_FAILED"));
        assert!(view.editable);
        assert!(view.can_hide, "it can be tried again");
        assert_eq!(view.result, None);
    }

    #[test]
    fn a_new_cover_stops_a_hide_under_way() {
        let mut flow = with_cover(640, 480);
        let (ticket, cover) = flow.start_hiding("Olá").unwrap();
        flow.open_cover().unwrap();
        assert!(!flow.hidden(ticket, hide().hide("Olá", &cover)));
        assert_eq!(flow.view("Olá").result, None);
        assert!(!flow.view("Olá").hiding);
    }

    #[test]
    fn closing_the_result_before_it_leaves_keeps_the_cover_and_the_message() {
        let mut flow = with_cover(640, 480);
        hidden(&mut flow, "Olá");
        assert!(!flow.close_result(), "it does not start over");
        let view = flow.view("Olá");
        assert_eq!(view.result, None);
        assert!(matches!(view.cover, CoverView::Ready { width: 640, .. }));
        assert!(view.editable);
        assert!(view.can_hide, "it can be hidden again");
    }

    #[test]
    fn once_the_result_has_left_closing_it_starts_over() {
        let mut flow = with_cover(640, 480);
        hidden(&mut flow, "Olá");
        flow.delivered();
        assert!(flow.view("Olá").result.unwrap().delivered);
        assert!(flow.close_result(), "it starts over");
        assert_eq!(flow.view("").cover, CoverView::None);
        assert_eq!(flow.view("").result, None);
    }

    #[test]
    fn a_new_message_starts_from_nothing() {
        let mut flow = with_cover(640, 480);
        hidden(&mut flow, "Olá");
        flow.delivered();
        flow.start_over();
        assert_eq!(flow.view(""), HideFlow::default().view(""));
    }

    #[test]
    fn starting_over_stops_what_is_under_way() {
        let mut flow = HideFlow::default();
        let opening = flow.open_cover().unwrap();
        flow.start_over();
        let late = hide_pc::cover(&hide(), &photo(640, 480)).map_err(|e| e.code());
        assert!(!flow.cover_opened(opening, late));
        assert_eq!(flow.view("").cover, CoverView::None);
    }

    #[test]
    fn the_result_shown_takes_no_cover_and_leaves_only_once_shown() {
        let mut flow = with_cover(640, 480);
        flow.delivered();
        assert!(!flow.close_result(), "there is no result to leave");
        hidden(&mut flow, "Olá");
        assert!(
            flow.open_cover().is_none(),
            "no cover while the result is shown"
        );
        assert!(matches!(flow.view("Olá").cover, CoverView::Ready { .. }));
    }

    #[test]
    fn a_newer_cover_replaces_one_still_opening() {
        let mut flow = HideFlow::default();
        let first = flow.open_cover().unwrap();
        let second = flow.open_cover().unwrap();
        let late = hide_pc::cover(&hide(), &photo(640, 480)).map_err(|e| e.code());
        assert!(
            !flow.cover_opened(first, late),
            "the first one no longer counts"
        );
        assert_eq!(flow.view("").cover, CoverView::Opening);
        let cover = hide_pc::cover(&hide(), &photo(320, 240)).map_err(|e| e.code());
        assert!(flow.cover_opened(second, cover));
        assert!(matches!(
            flow.view("").cover,
            CoverView::Ready { width: 320, .. }
        ));
    }
}
