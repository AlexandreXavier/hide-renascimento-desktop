//! HIDE para Windows and HIDE para Linux: one window with Ocultar, Extrair and Contactos, in the
//! system's webview (ADR-0006). The interface is in `ui/`, plain TypeScript built by Vite into
//! `ui/dist`, which is embedded in the app: the webview loads nothing else (ADR-0009).
//!
//! The commands the interface calls are thin: they take the bytes of an image, call the engine
//! with hide-pc's decoder off the interface's thread, and give back the result or the code of the
//! error, the HIDE web's. No rule of the domain lives in the interface.
//!
//! An image reaches Extrair from the interface (chosen, dropped), from the clipboard
//! ([`clipboard`]), or from a command line ([`image_on_command_line`]): there is one instance, and
//! a second launch hands its command line to the window already open.
//!
//! Ocultar's cover and result stay on this side ([`hiding`]): the result leaves the app through
//! «Guardar…» ([`save_panel`]), «Copiar» ([`clipboard`]) or dragged out of the window
//! ([`drag_out`]).
//!
//! The identity of this PC and this account is in the system's vault, and «O meu código» shows it
//! ([`identity`]). The contacts are in `contactos.json`, in the account's data folder
//! ([`contacts`]).
//!
//! The window has menus, Ficheiro, Secções and Ajuda ([`menu`]): Ajuda opens the support page in
//! the browser ([`help`]), and «Acerca da HIDE» shows the version and the notices of the
//! third-party code in the app ([`about`]). It is light or dark as the system is ([`theme`]).
//!
//! The webview runs incognito, and keeps nothing of what the person hides or reveals on disk
//! ([`webview_data`]).
// Only the calls to the system's API are unsafe: on Windows, in the clipboard, the panel of
// «Guardar…», the drag out of the window, and the browser Ajuda opens; on Linux, the statfs that
// says whether the runtime folder is in memory.
#![deny(unsafe_code)]

mod about;
mod clipboard;
mod command_line;
mod contacts;
mod drag_out;
mod help;
mod hide_flow;
mod hiding;
mod identity;
mod menu;
mod save_panel;
mod theme;
#[cfg(debug_assertions)]
mod ui_test;
mod webview_data;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use hide_core::{Hide, Kind};
use hide_pc::PcDecoder;
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, Url};

use clipboard::{Pasted, SystemClipboard};
pub use command_line::image_on_command_line;
use hiding::Ocultar;

/// The event that tells the window an image was opened while it was open; it then asks for it with
/// `opened_image`.
const IMAGE_OPENED: &str = "imagem-aberta";

/// What a command answers when there is no image to give: not an error to explain.
const NO_IMAGE: &str = "NO_IMAGE";

/// The engine, with the PC's decoder.
struct Engine(Hide);

/// The image last opened on a command line, until the window takes it.
struct Opened(Mutex<Option<PathBuf>>);

impl Opened {
    fn put(&self, image: PathBuf) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(image);
    }

    fn take(&self) -> Option<PathBuf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Whether `url` is one of the app's own files, the only pages the webview may show. Tauri serves
/// them at tauri://localhost on Linux and at http://tauri.localhost on Windows.
pub fn is_own_page(url: &Url) -> bool {
    let host = match url.scheme() {
        "tauri" => "localhost",
        "http" | "https" => "tauri.localhost",
        _ => return false,
    };
    url.host_str() == Some(host)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

/// Opens the window and runs the app until it is closed.
pub fn run() {
    let folder = std::env::current_dir().unwrap_or_default();
    let launched = image_on_command_line(std::env::args_os(), &folder);
    let builder = tauri::Builder::default()
        // The first plugin: a second launch hands over its command line before anything starts.
        .plugin(tauri_plugin_single_instance::init(
            |app, arguments, folder| {
                let arguments = arguments.into_iter().map(OsString::from);
                let image = image_on_command_line(arguments, Path::new(&folder));
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
                if let Some(image) = image {
                    app.state::<Opened>().put(image);
                    let _ = app.emit_to("main", IMAGE_OPENED, ());
                }
            },
        ))
        .plugin(own_pages())
        .on_menu_event(|app, event| menu::chosen(app, event.id().as_ref()))
        .setup(|app| {
            // Only the instance that opens the window: a second launch never touches the vault.
            let identity = identity::MyIdentity::new();
            app.manage(contacts::MyContacts::new(identity.identity().clone()));
            app.manage(identity);
            drag_out::remove_leftovers();
            webview_data::remove();
            open_window(app.handle())?;
            Ok(())
        })
        .manage(Engine(Hide::new(PcDecoder)))
        .manage(Opened(Mutex::new(launched)))
        .manage(Ocultar::default());
    #[cfg(debug_assertions)]
    let builder = builder.manage(ui_test::OpenedLinks::default());
    builder
        .invoke_handler(tauri::generate_handler![
            languages,
            about::about,
            help::help,
            menu::window_menu,
            #[cfg(debug_assertions)]
            ui_test::ui_test_opened_links,
            #[cfg(debug_assertions)]
            ui_test::ui_test_menus,
            #[cfg(debug_assertions)]
            ui_test::ui_test_choose_menu_item,
            extract,
            opened_image,
            pasted_image,
            hiding::hide_state,
            hiding::open_cover,
            hiding::choose_recipient,
            hiding::follow_contacts,
            hiding::hide_message,
            hiding::result_image,
            hiding::save_result,
            hiding::copy_result,
            hiding::drag_result,
            hiding::close_result,
            hiding::new_message,
            identity::my_code,
            identity::create_identity,
            identity::qr,
            contacts::contacts,
            contacts::contact_with_code,
            contacts::check_new_code,
            contacts::add_contact,
            contacts::rename_contact,
            contacts::replace_code,
            contacts::set_verified,
            contacts::remove_contact,
            contacts::verification_number,
            contacts::read_qr,
        ])
        .build(tauri::generate_context!())
        .expect("HIDE could not start")
        .run(|app, event| {
            // The copy of the result dragged out on Linux goes with the app, and WebView2's folder.
            if let RunEvent::Exit = event {
                app.state::<Ocultar>().discard_dragged();
                webview_data::remove();
            }
        });
}

/// Runs `work` on the main thread, where the system's windows, its clipboard on Linux and its
/// drags are, and gives back what it gave.
async fn on_main_thread<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    app.run_on_main_thread(move || {
        let _ = sender.try_send(work());
    })
    .ok()?;
    receiver.recv().await
}

/// Opens the one window, as tauri.conf.json describes it.
fn open_window(app: &AppHandle) -> tauri::Result<()> {
    let config = app.config().app.windows.first().cloned();
    let config = config.expect("tauri.conf.json describes the window");
    let mut window = tauri::WebviewWindowBuilder::from_config(app, &config)?
        .incognito(webview_data::incognito());
    #[cfg(windows)]
    {
        window = window.data_directory(webview_data::folder());
    }
    #[cfg(all(windows, debug_assertions))]
    if let Some(arguments) = webdriver_arguments() {
        window = window.additional_browser_args(&arguments);
    }
    if let Some(theme) = theme::for_ui_test() {
        window = window.theme(Some(theme));
    }
    #[cfg(debug_assertions)]
    if let Some((width, height)) = size_for_ui_test() {
        window = window.inner_size(width, height);
    }
    let window = window.build()?;
    theme::follow_system(&window);
    Ok(())
}

/// The size of the window a UI test asks for with `HIDE_UI_TEST_WINDOW_SIZE`, such as «480x640».
#[cfg(debug_assertions)]
fn size_for_ui_test() -> Option<(f64, f64)> {
    let size = std::env::var("HIDE_UI_TEST_WINDOW_SIZE").ok()?;
    let (width, height) = size.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

/// What msedgedriver asks of WebView2 to drive it, when tauri-driver starts a debug build for the
/// UI tests: WebView2 takes these arguments only from the app, which otherwise gives its own.
#[cfg(all(windows, debug_assertions))]
fn webdriver_arguments() -> Option<String> {
    if std::env::var("TAURI_WEBVIEW_AUTOMATION").as_deref() != Ok("true") {
        return None;
    }
    let driver = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").ok()?;
    // wry's own arguments, then the driver's.
    Some(format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection {driver}"
    ))
}

/// Keeps every webview on the app's own pages: a link or a redirection elsewhere is not followed.
fn own_pages<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("own-pages")
        .on_navigation(|_, url| is_own_page(url))
        .build()
}

/// The languages the system prefers, the first first, which choose the app's. A debug build takes
/// the one `HIDE_UI_TEST_LANGUAGE` names instead, for the UI tests: Windows has no language of its
/// own for one program.
#[tauri::command]
fn languages() -> Vec<String> {
    #[cfg(debug_assertions)]
    if let Ok(language) = std::env::var("HIDE_UI_TEST_LANGUAGE") {
        return vec![language];
    }
    sys_locale::get_locales().collect()
}

/// What Extrair shows of a message.
#[derive(Serialize)]
struct Message {
    /// The text exactly as it was written.
    text: String,
    addressed: bool,
    /// The code of whoever addressed it; none for an open message, which names nobody.
    sender: Option<String>,
}

/// Extracts the message the image in the request's body carries, the file's own bytes, off the
/// interface's thread, as the identity of this PC: an addressed message opens only for the one it
/// was addressed to, and is `NOT_FOR_YOU` for any other, or before there is one; on a Linux with no
/// Secret Service it is `NO_SECRET_SERVICE`. Any other error is the engine's code.
#[tauri::command]
async fn extract(
    request: Request<'_>,
    engine: State<'_, Engine>,
    identity: State<'_, identity::MyIdentity>,
) -> Result<Message, String> {
    let file = bytes(request.body()).ok_or_else(|| "INVALID_IMAGE".to_string())?;
    let hide = engine.0.clone();
    let (identity, vault) = (identity.identity().clone(), identity.vault().clone());
    tauri::async_runtime::spawn_blocking(move || {
        hide.extract_as(&file, &identity)
            .map_err(|error| identity::why_here(error, &vault))
    })
    .await
    .map_err(|_| "INVALID_IMAGE".to_string())?
    .map(|message| Message {
        text: message.text,
        addressed: message.kind == Kind::Addressed,
        sender: message.sender_code,
    })
    .map_err(str::to_string)
}

/// The bytes the interface sent. The webview's other way to the app, used when the first fails,
/// sends them as a list of numbers.
fn bytes(body: &InvokeBody) -> Option<Vec<u8>> {
    match body {
        InvokeBody::Raw(bytes) => Some(bytes.clone()),
        InvokeBody::Json(value) => serde_json::from_value(value.clone()).ok(),
    }
}

/// The image last opened on a command line, read from its file; `NO_IMAGE` when there is none
/// left to take.
#[tauri::command]
async fn opened_image(opened: State<'_, Opened>) -> Result<Response, String> {
    let image = opened.take().ok_or_else(|| NO_IMAGE.to_string())?;
    read(image).await
}

/// The image on the clipboard, the original when there is one; `NO_IMAGE` when it holds none.
#[tauri::command]
async fn pasted_image(app: AppHandle) -> Result<Response, String> {
    match clipboard_image(&app).await {
        Some(Pasted::File(file)) => read(file).await,
        Some(Pasted::Data(data)) => Ok(Response::new(data)),
        None => Err(NO_IMAGE.to_string()),
    }
}

/// The file itself, read off the interface's thread. One that cannot be read is an image that does
/// not open, as on the Mac.
async fn read(file: PathBuf) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || std::fs::read(file))
        .await
        .ok()
        .and_then(Result::ok)
        .map(Response::new)
        .ok_or_else(|| "INVALID_IMAGE".to_string())
}

fn clipboard_now() -> Option<Pasted> {
    SystemClipboard::open().and_then(|mut offer| clipboard::pasted(&mut offer))
}

/// GTK's clipboard is read on the main thread.
#[cfg(target_os = "linux")]
async fn clipboard_image(app: &AppHandle) -> Option<Pasted> {
    on_main_thread(app, clipboard_now).await.flatten()
}

/// Windows's clipboard is read on any thread.
#[cfg(not(target_os = "linux"))]
async fn clipboard_image(_app: &AppHandle) -> Option<Pasted> {
    tauri::async_runtime::spawn_blocking(clipboard_now)
        .await
        .ok()
        .flatten()
}
