// The menus of the window, which the system draws: Ficheiro, Secções and Ajuda. The app makes them
// (crates/hide-tauri/src/menu.rs) with the texts given here, in the app's language, each by the
// identifier of its menu or item. An item chosen comes back as the event "menu", with that
// identifier (main.ts).
import { invoke } from "@tauri-apps/api/core";
import { tr } from "./text.ts";

/** The text of each menu and item, by its identifier. */
export function texts(): Record<string, string> {
  return {
    ficheiro: tr("Ficheiro"),
    abrir: tr("Abrir…"),
    guardar: tr("Guardar…"),
    sair: tr("Sair da HIDE"),
    seccoes: tr("Secções"),
    ocultar: tr("Ocultar"),
    extrair: tr("Extrair"),
    contactos: tr("Contactos"),
    ajuda: tr("Ajuda"),
    "ajuda-da-hide": tr("Ajuda da HIDE"),
    acerca: tr("Acerca da HIDE"),
  };
}

/** Gives the window its menus. Without them, the keys still do all they do. */
export async function start() {
  await invoke("window_menu", { texts: texts() }).catch(() => undefined);
}
