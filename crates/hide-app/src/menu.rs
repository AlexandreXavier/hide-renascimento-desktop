//! The menu bar: the app menu, Ficheiro, Editar, Janela and Ajuda.
//!
//! The items have no target: AppKit sends each action along the responder chain, so the text
//! fields get the Editar commands, the window controller gets `selectSection:` and the
//! application's delegate gets `showAbout:` and `openSupportPage:`.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::{NSString, ns_string};

use crate::Section;
use crate::text::tr;

pub(crate) fn install(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    let services = NSMenu::new(mtm);
    let window = window_menu(mtm);
    let help = help_menu(mtm);

    let bar = NSMenu::new(mtm);
    for menu in [
        &app_menu(mtm, &services),
        &file_menu(mtm),
        &edit_menu(mtm),
        &window,
        &help,
    ] {
        let top = NSMenuItem::new(mtm);
        top.setSubmenu(Some(menu));
        bar.addItem(&top);
    }
    app.setMainMenu(Some(&bar));
    app.setServicesMenu(Some(&services));
    app.setWindowsMenu(Some(&window));
    app.setHelpMenu(Some(&help));
}

fn app_menu(mtm: MainThreadMarker, services: &NSMenu) -> Retained<NSMenu> {
    // macOS shows the app's name as this menu's title.
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("HIDE"));
    menu.addItem(&item(mtm, &tr("Acerca da HIDE"), sel!(showAbout:), ""));
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    let services_item = NSMenuItem::new(mtm);
    services_item.setTitle(&tr("Serviços"));
    services_item.setSubmenu(Some(services));
    menu.addItem(&services_item);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.addItem(&item(mtm, &tr("Ocultar a HIDE"), sel!(hide:), "h"));
    let others = item(
        mtm,
        &tr("Ocultar as outras"),
        sel!(hideOtherApplications:),
        "h",
    );
    others
        .setKeyEquivalentModifierMask(NSEventModifierFlags::Command | NSEventModifierFlags::Option);
    menu.addItem(&others);
    menu.addItem(&item(
        mtm,
        &tr("Mostrar tudo"),
        sel!(unhideAllApplications:),
        "",
    ));
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.addItem(&item(mtm, &tr("Sair da HIDE"), sel!(terminate:), "q"));
    menu
}

fn file_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &tr("Ficheiro"));
    menu.addItem(&item(mtm, &tr("Abrir…"), sel!(openDocument:), "o"));
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.addItem(&item(mtm, &tr("Fechar"), sel!(performClose:), "w"));
    menu.addItem(&item(mtm, &tr("Guardar…"), sel!(saveDocument:), "s"));
    menu
}

fn edit_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &tr("Editar"));
    menu.addItem(&item(mtm, &tr("Desfazer"), sel!(undo:), "z"));
    // An upper-case key equivalent adds ⇧.
    menu.addItem(&item(mtm, &tr("Refazer"), sel!(redo:), "Z"));
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.addItem(&item(mtm, &tr("Cortar"), sel!(cut:), "x"));
    menu.addItem(&item(mtm, &tr("Copiar"), sel!(copy:), "c"));
    menu.addItem(&item(mtm, &tr("Colar"), sel!(paste:), "v"));
    menu.addItem(&item(mtm, &tr("Selecionar tudo"), sel!(selectAll:), "a"));
    menu
}

fn window_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &tr("Janela"));
    menu.addItem(&item(mtm, &tr("Minimizar"), sel!(performMiniaturize:), "m"));
    menu.addItem(&item(mtm, &tr("Zoom"), sel!(performZoom:), ""));
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    for section in Section::ALL {
        let it = item(
            mtm,
            &tr(section.title_key()),
            sel!(selectSection:),
            section.key_equivalent(),
        );
        it.setTag(section.index());
        menu.addItem(&it);
    }
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.addItem(&item(
        mtm,
        &tr("Trazer tudo para a frente"),
        sel!(arrangeInFront:),
        "",
    ));
    menu
}

fn help_menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &tr("Ajuda"));
    // ⌘?, the shortcut of a Mac app's help.
    menu.addItem(&item(
        mtm,
        &tr("Ajuda da HIDE"),
        sel!(openSupportPage:),
        "?",
    ));
    menu
}

/// An item sent along the responder chain, with ⌘ and `key` as its shortcut ("" for none).
fn item(mtm: MainThreadMarker, title: &NSString, action: Sel, key: &str) -> Retained<NSMenuItem> {
    // SAFETY: `action` is a selector the responder chain answers, and the item has no target.
    unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            title,
            Some(action),
            &NSString::from_str(key),
        )
    }
}
