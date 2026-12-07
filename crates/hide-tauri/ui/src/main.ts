// The window of HIDE para Windows and HIDE para Linux: Ocultar, Extrair and Contactos in a tab
// list, chosen with a click, Ctrl+1, Ctrl+2 and Ctrl+3, or the arrows on the tabs. Each section
// keeps what it has while another is shown: it is only hidden.
//
// The texts are in the system's language, which the app asks for before the window is shown. An
// image opened on a command line, at launch or later, opens in Extrair, and the other sections
// keep what they have.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as addContact from "./add-contact.ts";
import * as contacts from "./contacts.ts";
import * as extract from "./extract.ts";
import * as hide from "./hide.ts";
import * as myCode from "./my-code.ts";
import {
  commandForShortcut,
  sections,
  sectionForShortcut,
  sectionNextTo,
  type Command,
  type Section,
} from "./sections.ts";
import { speak, translatePage } from "./text.ts";

/** The event of an image opened on a command line while the window is open. */
const IMAGE_OPENED = "imagem-aberta";

const tab = (section: Section) => document.getElementById(`separador-${section}`) as HTMLButtonElement;
const panel = (section: Section) => document.getElementById(section) as HTMLElement;

let chosen: Section = "ocultar";

function choose(section: Section, focus = false) {
  chosen = section;
  for (const each of sections) {
    const isChosen = each === section;
    tab(each).setAttribute("aria-selected", String(isChosen));
    tab(each).tabIndex = isChosen ? 0 : -1;
    panel(each).hidden = !isChosen;
  }
  if (focus) tab(section).focus();
}

/** Whether keys typed into `target` are text: Ctrl+V there pastes text, not an image. */
function takesText(target: EventTarget | null): boolean {
  if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return !target.readOnly;
  return target instanceof HTMLElement && target.isContentEditable;
}

for (const section of sections) {
  tab(section).addEventListener("click", () => choose(section));
  tab(section).addEventListener("keydown", (event) => {
    const next = sectionNextTo(chosen, event.key);
    if (next === undefined) return;
    event.preventDefault();
    choose(next, true);
  });
}

/** Whether text is selected, which Ctrl+C copies. */
function textSelected(): boolean {
  return (document.getSelection()?.toString() ?? "") !== "";
}

/** What Ctrl+O, Ctrl+V, Ctrl+S and Ctrl+C do in Extrair. */
function extractCommand(command: Command): boolean {
  switch (command) {
    case "abrir":
      extract.chooseImage();
      return true;
    case "colar":
      void extract.pasteImage();
      return true;
    default:
      return false;
  }
}

/** What they do in Ocultar: the cover, while the message is written; the result once it is shown. */
function hideCommand(command: Command): boolean {
  switch (command) {
    case "abrir":
      hide.chooseCover();
      return true;
    case "colar":
      void hide.pasteCover();
      return true;
    case "guardar":
      void hide.saveResult();
      return hide.showsResult();
    case "copiar":
      if (!hide.showsResult() || textSelected()) return false;
      void hide.copyResult();
      return true;
  }
}

/**
 * What they do in Contactos: while «Adicionar contacto» is open, the image whose QR it reads; else
 * an image pasted goes to Extrair, as on the Mac.
 */
function contactsCommand(command: Command): boolean {
  switch (command) {
    case "abrir":
      if (!addContact.isOpen()) return false;
      addContact.chooseQrImage();
      return true;
    case "colar":
      if (addContact.isOpen()) {
        void addContact.pasteQr();
      } else {
        void extract.pasteImage().then((pasted) => pasted && choose("extrair"));
      }
      return true;
    default:
      return false;
  }
}

/**
 * What they do while a dialog is over the window: in «Adicionar contacto», opened from Ocultar or
 * Extrair, the image whose QR it reads; in any other, nothing.
 */
function dialogCommand(command: Command | undefined): boolean {
  if (!addContact.isAsking()) return false;
  switch (command) {
    case "abrir":
      addContact.chooseQrImage();
      return true;
    case "colar":
      void addContact.pasteQr();
      return true;
    default:
      return false;
  }
}

document.addEventListener("keydown", (event) => {
  // A dialog keeps the window as it is until it closes: no other section, nothing behind it.
  if (document.querySelector("dialog[open]")) {
    if (sectionForShortcut(event) !== undefined) {
      event.preventDefault();
      return;
    }
    const command = commandForShortcut(event);
    if ((command === "colar" || command === "copiar") && takesText(event.target)) return;
    if (dialogCommand(command)) event.preventDefault();
    return;
  }
  const section = sectionForShortcut(event);
  if (section !== undefined) {
    event.preventDefault();
    choose(section);
    return;
  }
  // Esc closes the result of Ocultar, as it leaves a sheet.
  if (event.key === "Escape" && chosen === "ocultar" && hide.showsResult()) {
    event.preventDefault();
    void hide.closeResult();
    return;
  }
  const command = commandForShortcut(event);
  if (command === undefined) return;
  if ((command === "colar" || command === "copiar") && takesText(event.target)) return;
  const done =
    chosen === "extrair"
      ? extractCommand(command)
      : chosen === "ocultar"
        ? hideCommand(command)
        : contactsCommand(command);
  if (done) event.preventDefault();
});

// A file dropped outside a section that takes it is not opened by the webview.
for (const name of ["dragover", "drop"]) {
  document.addEventListener(name, (event) => event.preventDefault());
}

async function openedImage() {
  if (await extract.openedImage()) choose("extrair");
}

async function start() {
  speak(await invoke<string[]>("languages").catch(() => []));
  translatePage();
  extract.start();
  hide.start();
  myCode.start();
  addContact.start();
  contacts.start();
  document.documentElement.classList.add("pronta");
  await listen(IMAGE_OPENED, openedImage);
  await openedImage();
}

void start();
