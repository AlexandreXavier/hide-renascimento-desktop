//! Ajuda: the support page of HIDE para Windows or of HIDE para Linux, which the system opens in
//! the person's browser. The app itself uses no network, and its webview shows only its own pages
//! (ADR-0009).
//!
//! In a debug build, a UI test never opens that browser: with `HIDE_UI_TEST_IDENTITY` set, as every
//! UI test launches the app, the page is not opened, and the test reads its address instead
//! ([`crate::ui_test`]).

use tauri::AppHandle;

/// The support page of this system.
pub const SUPPORT_PAGE: &str = if cfg!(windows) {
    "https://www.hideapp.uk/support/windows"
} else {
    "https://www.hideapp.uk/support/linux"
};

/// Opens the support page. A command of its own, so that F1 in the window opens it too; it runs
/// on the main thread, where GTK opens it.
#[tauri::command]
pub(crate) fn help(app: AppHandle) {
    #[cfg(debug_assertions)]
    if crate::ui_test::keeps_from_the_browser(&app, SUPPORT_PAGE) {
        return;
    }
    let _ = app;
    browser::open(SUPPORT_PAGE);
}

/// Windows opens an address with the program chosen for it, the browser.
#[cfg(windows)]
#[allow(unsafe_code)]
mod browser {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    pub(super) fn open(page: &str) {
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (verb, page) = (wide("open"), wide(page));
        // SAFETY: both strings end with a nul and outlive the call; no window owns it, and no
        // parameters or folder are given.
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                page.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
}

/// Linux opens it as the desktop does, with the application chosen for https: GIO asks the
/// desktop portal or xdg-open.
#[cfg(target_os = "linux")]
mod browser {
    use gtk::gio;

    pub(super) fn open(page: &str) {
        let _ = gio::AppInfo::launch_default_for_uri(page, None::<&gio::AppLaunchContext>);
    }
}

/// The Mac builds the app only to work on the interface: it opens nothing.
#[cfg(not(any(windows, target_os = "linux")))]
mod browser {
    pub(super) fn open(_page: &str) {}
}
