//! The menus of the window: Ficheiro, Secções and Ajuda, with the keys of the window beside their
//! items. The interface gives their texts, in its language, once it has chosen it.
//!
//! Each item is passed to the window as the event `menu`, with the item's identifier, and the
//! window does what the same key does: so a dialog over the window keeps the menus from changing
//! what is behind it, as it keeps the keys. Only «Sair da HIDE» is done here.

use std::collections::HashMap;

use tauri::menu::{IsMenuItem, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow};

/// The event that passes an item of the menus to the window.
const MENU: &str = "menu";

/// An item of a menu: its identifier and its key; `None` is a separator.
type Item = Option<(&'static str, Option<&'static str>)>;

/// The menus: each with its identifier, and its items.
const MENUS: [(&str, &[Item]); 3] = [
    (
        "ficheiro",
        &[
            Some(("abrir", Some("CmdOrCtrl+O"))),
            Some(("guardar", Some("CmdOrCtrl+S"))),
            None,
            Some(("sair", None)),
        ],
    ),
    (
        "seccoes",
        &[
            Some(("ocultar", Some("CmdOrCtrl+1"))),
            Some(("extrair", Some("CmdOrCtrl+2"))),
            Some(("contactos", Some("CmdOrCtrl+3"))),
        ],
    ),
    (
        "ajuda",
        &[
            Some(("ajuda-da-hide", Some("F1"))),
            None,
            Some(("acerca", None)),
        ],
    ),
];

/// Gives the window its menus, with `texts`, each by its identifier; an item the interface gave no
/// text keeps its identifier.
#[tauri::command]
pub(crate) fn window_menu<R: Runtime>(
    window: WebviewWindow<R>,
    texts: HashMap<String, String>,
) -> Result<(), String> {
    let text = |id: &str| texts.get(id).map_or(id, String::as_str).to_string();
    let app = window.app_handle();
    let mut submenus = Vec::new();
    for (menu, items) in MENUS {
        let mut submenu = SubmenuBuilder::with_id(app, menu, text(menu));
        for item in items {
            submenu = match item {
                None => submenu.separator(),
                Some((id, key)) => {
                    let mut item = MenuItemBuilder::with_id(*id, text(id));
                    if let Some(key) = key {
                        item = item.accelerator(*key);
                    }
                    submenu.item(&item.build(app).map_err(|e| e.to_string())?)
                }
            };
        }
        submenus.push(submenu.build().map_err(|e| e.to_string())?);
    }
    let items: Vec<&dyn IsMenuItem<R>> = submenus.iter().map(|s| s as &dyn IsMenuItem<R>).collect();
    let menu = MenuBuilder::new(app)
        .items(&items)
        .build()
        .map_err(|e| e.to_string())?;
    window.set_menu(menu).map_err(|e| e.to_string())?;
    Ok(())
}

/// Does what the item `id` of the menus does.
pub(crate) fn chosen<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if id == "sair" {
        app.exit(0);
    } else {
        let _ = app.emit_to("main", MENU, id);
    }
}
