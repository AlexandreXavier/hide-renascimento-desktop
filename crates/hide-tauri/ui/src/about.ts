// «Acerca da HIDE», from the Ajuda menu: the version and the copyright of the app, and the notices
// of the third-party code in it, which scripts/notices-pc.sh writes, in a dialog of the window. Esc
// or «Fechar» closes it, and the keys of the window wait until it is closed.
import { invoke } from "@tauri-apps/api/core";
import { tr } from "./text.ts";

/** What the app says of itself (crates/hide-tauri/src/about.rs). */
interface About {
  version: string;
  copyright: string | null;
  notices: string;
}

const dialog = () => document.getElementById("dialogo-acerca") as HTMLDialogElement;
const text = (id: string) => document.getElementById(id) as HTMLElement;

let asking = false;

/** Shows «Acerca da HIDE», unless it, or another dialog, is already open. */
export async function show() {
  if (asking || document.querySelector("dialog[open]")) return;
  asking = true;
  try {
    const about = await invoke<About>("about");
    text("versao-da-hide").textContent = tr("Versão %@", about.version);
    text("direitos-da-hide").textContent = about.copyright ?? "";
    text("direitos-da-hide").hidden = about.copyright === null;
    text("avisos-de-licencas").textContent = about.notices;
    if (!document.querySelector("dialog[open]")) {
      dialog().showModal();
      text("avisos-de-licencas").scrollTop = 0;
    }
  } finally {
    asking = false;
  }
}
