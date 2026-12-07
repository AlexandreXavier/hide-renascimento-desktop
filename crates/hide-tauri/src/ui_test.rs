//! What only a debug build gives the UI tests, which WebDriver cannot reach otherwise: the menus of
//! the window, which the system draws, and the pages Ajuda would open in the browser.
//!
//! Nothing of this is in the app that ships.

use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use tauri::menu::MenuItemKind;
use tauri::{AppHandle, Manager, Runtime, State, WebviewWindow};

/// The pages the app would have opened in the browser, in order.
#[derive(Default)]
pub(crate) struct OpenedLinks(Mutex<Vec<String>>);

/// Whether this is a UI test's app, whose pages are kept for the test instead of opened: one with
/// `HIDE_UI_TEST_IDENTITY` set, as every UI test launches it.
pub(crate) fn keeps_from_the_browser<R: Runtime>(app: &AppHandle<R>, page: &str) -> bool {
    if std::env::var_os("HIDE_UI_TEST_IDENTITY").is_none() {
        return false;
    }
    if let Some(opened) = app.try_state::<OpenedLinks>() {
        opened
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(page.to_string());
    }
    true
}

#[tauri::command]
pub(crate) fn ui_test_opened_links(opened: State<'_, OpenedLinks>) -> Vec<String> {
    opened
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// A menu of the window as the person sees it: its title, and its items' texts; a separator is
/// «—».
#[derive(Serialize)]
pub(crate) struct Menu {
    title: String,
    items: Vec<String>,
}

#[tauri::command]
pub(crate) fn ui_test_menus<R: Runtime>(window: WebviewWindow<R>) -> Vec<Menu> {
    let Some(menu) = window.menu() else {
        return Vec::new();
    };
    let items = menu.items().unwrap_or_default();
    items
        .iter()
        .filter_map(|item| match item {
            MenuItemKind::Submenu(submenu) => Some(Menu {
                title: submenu.text().unwrap_or_default(),
                items: submenu
                    .items()
                    .unwrap_or_default()
                    .iter()
                    .map(|item| match item {
                        MenuItemKind::MenuItem(item) => item.text().unwrap_or_default(),
                        _ => "—".to_string(),
                    })
                    .collect(),
            }),
            _ => None,
        })
        .collect()
}

/// Chooses the item `id` of the window's menus, as a click on it does; an item the menus do not
/// have is an error.
#[tauri::command]
pub(crate) fn ui_test_choose_menu_item<R: Runtime>(
    window: WebviewWindow<R>,
    id: String,
) -> Result<(), String> {
    let menu = window.menu().ok_or("the window has no menus")?;
    let found = menu
        .items()
        .unwrap_or_default()
        .iter()
        .any(|item| match item {
            MenuItemKind::Submenu(submenu) => submenu.get(id.as_str()).is_some(),
            _ => false,
        });
    if !found {
        return Err(format!("no item {id} in the menus"));
    }
    crate::menu::chosen(window.app_handle(), &id);
    Ok(())
}
