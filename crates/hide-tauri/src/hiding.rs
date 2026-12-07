//! The commands of Ocultar. The cover and the result stay here, in the app, and where Ocultar is
//! lives in one [`HideFlow`]: each command changes it and tells the window ([`HIDE_CHANGED`]),
//! which asks what to show for the message it holds ([`hide_state`]).
//!
//! «Para» is a contact, named by its code ([`choose_recipient`]), or anyone. A message for a contact
//! is sealed for them with the identity of this PC, which the first one creates: the window asks
//! the person before it ([`hide_message`]).
//!
//! Opening a cover and hiding run off the interface's thread. The result leaves the app as a PNG
//! through «Guardar…», «Copiar» or dragged out of the window, and any of them counts as it
//! leaving. The only copy the app writes of it is the one dragged out on Linux ([`drag_out`]).

use std::sync::{Mutex, MutexGuard, PoisonError};

use hide_core::HideError;
use serde::{Deserialize, Serialize};
use tauri::ipc::{Request, Response};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::contacts::MyContacts;
use crate::hide_flow::{HideFlow, HideView};
use crate::identity::MyIdentity;
use crate::{Engine, NO_IMAGE, bytes, clipboard, drag_out, on_main_thread, save_panel};

/// The event that tells the window Ocultar changed; it then asks what to show with `hide_state`.
const HIDE_CHANGED: &str = "ocultar-mudou";

/// Ocultar: the flow, and the copy of the result dragged out on Linux, while there is one.
#[derive(Default)]
pub(crate) struct Ocultar {
    flow: Mutex<HideFlow>,
    dragged: drag_out::Dragged,
}

impl Ocultar {
    fn flow(&self) -> MutexGuard<'_, HideFlow> {
        self.flow.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The PNG of the result shown, if one is.
    fn result_png(&self) -> Option<Vec<u8>> {
        self.flow().result().map(|hidden| hidden.png.clone())
    }

    /// The result left the app.
    fn delivered(&self, app: &AppHandle) {
        self.flow().delivered();
        changed(app);
    }

    /// Removes the copy dragged out, if there is one. The app calls it when it quits too.
    pub(crate) fn discard_dragged(&self) {
        self.dragged.discard();
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit_to("main", HIDE_CHANGED, ());
}

/// The name of the result wherever it goes, which says nothing about what it carries: «imagem.png»,
/// «image.png» or «imagen.png» in the language of the interface, `asked`.
pub(crate) fn result_name(asked: &str) -> &'static str {
    ["imagem.png", "image.png", "imagen.png"]
        .into_iter()
        .find(|name| *name == asked)
        .unwrap_or("image.png")
}

/// What Ocultar shows, with `text` as the message.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Shown {
    #[serde(flatten)]
    view: HideView,
    /// Whether the result can be dragged out of the window here.
    drag_out: bool,
}

#[tauri::command]
pub(crate) fn hide_state(text: String, ocultar: State<'_, Ocultar>) -> Shown {
    Shown {
        view: ocultar.flow().view(&text),
        drag_out: drag_out::available(),
    }
}

/// Opens the image in the request's body, the file's own bytes, as the cover, off the interface's
/// thread. It replaces the cover before, and stops a hide under way; not while the result is
/// shown.
#[tauri::command]
pub(crate) async fn open_cover(
    request: Request<'_>,
    app: AppHandle,
    engine: State<'_, Engine>,
    ocultar: State<'_, Ocultar>,
) -> Result<(), String> {
    let file = bytes(request.body()).unwrap_or_default();
    let Some(ticket) = ocultar.flow().open_cover() else {
        return Ok(());
    };
    changed(&app);
    let hide = engine.0.clone();
    let opened = tauri::async_runtime::spawn_blocking(move || {
        hide_pc::cover(&hide, &file).map_err(|error| error.code())
    })
    .await
    .unwrap_or(Err(HideError::InvalidImage.code()));
    if ocultar.flow().cover_opened(ticket, opened) {
        changed(&app);
    }
    Ok(())
}

/// «Para»: the contact saved with `code`, or anyone for `None`. A code no longer saved is anyone.
#[tauri::command]
pub(crate) async fn choose_recipient(
    code: Option<String>,
    app: AppHandle,
    contacts: State<'_, MyContacts>,
    ocultar: State<'_, Ocultar>,
) -> Result<(), String> {
    let recipient = match code {
        Some(code) => {
            let contacts = contacts.contacts().clone();
            tauri::async_runtime::spawn_blocking(move || contacts.contact_with_code(&code))
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
        }
        None => None,
    };
    ocultar.flow().set_recipient(recipient);
    changed(&app);
    Ok(())
}

/// A contact given a new code: the code it had and the one it has now.
#[derive(Deserialize)]
pub(crate) struct Replaced {
    from: String,
    to: String,
}

/// The contacts changed somewhere in the app: «Para» follows the recipient renamed or given a new
/// code (`replaced`), and goes back to anyone once it is removed.
#[tauri::command]
pub(crate) async fn follow_contacts(
    replaced: Option<Replaced>,
    app: AppHandle,
    contacts: State<'_, MyContacts>,
) -> Result<(), String> {
    let contacts = contacts.contacts().clone();
    let handle = app.clone();
    // The file is read off the interface's thread.
    tauri::async_runtime::spawn_blocking(move || {
        let replaced = replaced.as_ref().map(|r| (r.from.as_str(), r.to.as_str()));
        handle
            .state::<Ocultar>()
            .flow()
            .follow_contacts(&contacts, replaced);
    })
    .await
    .map_err(|_| "STORAGE_UNAVAILABLE".to_string())?;
    changed(&app);
    Ok(())
}

/// «Ocultar mensagem»: `text` hidden in the cover, off the interface's thread: as an open message,
/// or for the contact in «Para», sealed with the identity of this PC, which the first one creates.
/// The result is shown only once the image written was reopened and gave back what was hidden.
#[tauri::command]
pub(crate) async fn hide_message(
    text: String,
    app: AppHandle,
    engine: State<'_, Engine>,
    identity: State<'_, MyIdentity>,
    ocultar: State<'_, Ocultar>,
) -> Result<(), String> {
    let Some((ticket, cover, recipient)) = ocultar.flow().start_hiding(&text) else {
        return Ok(());
    };
    changed(&app);
    let hide = engine.0.clone();
    let (sender, vault) = (identity.identity().clone(), identity.vault().clone());
    let hidden = tauri::async_runtime::spawn_blocking(move || {
        match &recipient {
            Some(contact) => hide.hide_for(&text, &cover, contact, &sender),
            None => hide.hide(&text, &cover),
        }
        .map_err(|error| crate::identity::why_here(error, &vault))
    })
    .await
    .unwrap_or(Err(HideError::VerificationFailed.code()));
    if ocultar.flow().hidden(ticket, hidden) {
        changed(&app);
    }
    Ok(())
}

/// The PNG of the result shown, for the window to draw; `NO_IMAGE` when there is none.
#[tauri::command]
pub(crate) fn result_image(ocultar: State<'_, Ocultar>) -> Result<Response, String> {
    let png = ocultar.result_png().ok_or_else(|| NO_IMAGE.to_string())?;
    Ok(Response::new(png))
}

/// «Guardar…» (Ctrl+S): the PNG itself, where the person says, with the name `name` proposed. A
/// panel closed without a place saves nothing; `SAVE_FAILED` when the file cannot be written.
#[tauri::command]
pub(crate) async fn save_result(
    name: String,
    app: AppHandle,
    ocultar: State<'_, Ocultar>,
) -> Result<(), String> {
    let png = ocultar.result_png().ok_or_else(|| NO_IMAGE.to_string())?;
    let Some(path) = save_panel::choose(&app, result_name(&name)).await else {
        return Ok(());
    };
    tauri::async_runtime::spawn_blocking(move || std::fs::write(path, png))
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or_else(|| "SAVE_FAILED".to_string())?;
    ocultar.delivered(&app);
    Ok(())
}

/// «Copiar»: the PNG on the clipboard, and nothing else. `COPY_FAILED` when the clipboard does not
/// take it.
#[tauri::command]
pub(crate) async fn copy_result(app: AppHandle, ocultar: State<'_, Ocultar>) -> Result<(), String> {
    let png = ocultar.result_png().ok_or_else(|| NO_IMAGE.to_string())?;
    let copied = on_main_thread(&app, move || clipboard::put_png(png)).await;
    if copied != Some(true) {
        return Err("COPY_FAILED".to_string());
    }
    ocultar.delivered(&app);
    Ok(())
}

/// The result dragged out of the window, as a file named `name`, while the button is held. It
/// has left once something took it.
#[tauri::command]
pub(crate) async fn drag_result(
    name: String,
    app: AppHandle,
    ocultar: State<'_, Ocultar>,
) -> Result<(), String> {
    let png = ocultar.result_png().ok_or_else(|| NO_IMAGE.to_string())?;
    let name = result_name(&name);
    let handle = app.clone();
    let taken = move |taken: bool| {
        if taken {
            handle.state::<Ocultar>().delivered(&handle);
        }
    };
    let window = app.clone();
    on_main_thread(&app, move || {
        let ocultar = window.state::<Ocultar>();
        drag_out::start(&window, &ocultar.dragged, png, name, taken);
    })
    .await;
    Ok(())
}

/// «Fechar» on the result. Once the image has left the app, Ocultar starts again from nothing,
/// and this says `true`, for the window to empty the message; before that, the cover and the
/// message are kept to be changed.
#[tauri::command]
pub(crate) fn close_result(app: AppHandle, ocultar: State<'_, Ocultar>) -> bool {
    let started_over = ocultar.flow().close_result();
    ocultar.discard_dragged();
    changed(&app);
    started_over
}

/// «Nova mensagem»: no cover, no result.
#[tauri::command]
pub(crate) fn new_message(app: AppHandle, ocultar: State<'_, Ocultar>) {
    ocultar.flow().start_over();
    ocultar.discard_dragged();
    changed(&app);
}

#[cfg(test)]
mod tests {
    use super::result_name;

    #[test]
    fn the_result_is_named_in_the_language_of_the_interface() {
        assert_eq!(result_name("imagem.png"), "imagem.png");
        assert_eq!(result_name("image.png"), "image.png");
        assert_eq!(result_name("imagen.png"), "imagen.png");
    }

    /// The window names the file; nothing it sends puts it elsewhere or names it otherwise.
    #[test]
    fn any_other_name_is_the_english_one() {
        assert_eq!(result_name("../imagem.png"), "image.png");
        assert_eq!(result_name("segredo.png"), "image.png");
        assert_eq!(result_name(""), "image.png");
    }
}
