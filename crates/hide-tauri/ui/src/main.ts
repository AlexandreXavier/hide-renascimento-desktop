// The window of HIDE para Windows and HIDE para Linux: Ocultar, Extrair and Contactos in a tab
// list, chosen with a click, Ctrl+1, Ctrl+2 and Ctrl+3, or the arrows on the tabs. Each section
// keeps what it has while another is shown: it is only hidden.
//
// The menus of the window do what the keys do: Ficheiro opens and saves, Secções chooses a section,
// and Ajuda opens the support page (also F1) or shows «Acerca da HIDE».
//
// The texts are in the system's language, which the app asks for before the window is shown. An
// image opened on a command line, at launch or later, opens in Extrair once no dialog is over the
// window, and the other sections keep what they have.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as about from "./about.ts";
import * as addContact from "./add-contact.ts";
import * as contacts from "./contacts.ts";
import * as extract from "./extract.ts";
import * as hide from "./hide.ts";
import * as menus from "./menus.ts";
import * as myCode from "./my-code.ts";
import {
  actionForMenuItem,
  actionForShortcut,
  sections,
  sectionNextTo,
  type Action,
  type Command,
  type Section,
} from "./sections.ts";
import { speak, translatePage } from "./text.ts";

/** The event of an image opened on a command line while the window is open. */
const IMAGE_OPENED = "imagem-aberta";

/** The event of an item of the window's menus chosen (menus.ts). */
const MENU = "menu";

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

/**
 * Does `action`, from a key typed into `target` or an item of the menus; whether it did something.
 * A dialog keeps the window as it is until it closes: no other section, nothing behind it, and no
 * second dialog; Ajuda still opens.
 */
function perform(action: Action, target: EventTarget | null): boolean {
  if (action === "ajuda") {
    void invoke("help");
    return true;
  }
  const dialogOpen = document.querySelector("dialog[open]") !== null;
  if (action === "acerca") {
    if (!dialogOpen) void about.show();
    return true;
  }
  if ("section" in action) {
    if (!dialogOpen) choose(action.section);
    return true;
  }
  const { command } = action;
  if ((command === "colar" || command === "copiar") && takesText(target)) return false;
  if (dialogOpen) return dialogCommand(command);
  return chosen === "extrair"
    ? extractCommand(command)
    : chosen === "ocultar"
      ? hideCommand(command)
      : contactsCommand(command);
}

/**
 * The action a key last did, and when. A key that is also an item's may reach both the window and
 * the menus, as it can on Windows: the menus' does not do it again.
 */
let lastKeyed: { action: string; at: number } | undefined;

document.addEventListener("keydown", (event) => {
  // Esc closes the result of Ocultar, as it leaves a sheet.
  if (event.key === "Escape" && !document.querySelector("dialog[open]") && chosen === "ocultar" && hide.showsResult()) {
    event.preventDefault();
    void hide.closeResult();
    return;
  }
  const action = actionForShortcut(event);
  if (action === undefined) return;
  if (perform(action, event.target)) {
    event.preventDefault();
    lastKeyed = { action: JSON.stringify(action), at: Date.now() };
  }
});

/** An item of the menus chosen, with a click or with its key. */
function menuItemChosen(id: string) {
  const action = actionForMenuItem(id);
  if (action === undefined) return;
  const echo = lastKeyed?.action === JSON.stringify(action) && Date.now() - lastKeyed.at < 500;
  if (!echo) perform(action, document.activeElement);
}

// A file dropped outside a section that takes it is not opened by the webview.
for (const name of ["dragover", "drop"]) {
  document.addEventListener(name, (event) => event.preventDefault());
}

/** Whether an image was opened while a dialog was over the window, and waits for it to close. */
let waitingImage = false;

/**
 * The image opened on a command line, in Extrair. A dialog keeps the window as it is, as `perform`
 * does for the keys: the image waits until the dialog closes, as on the Mac, where an image
 * opened during a modal panel arrives when it ends. The app keeps the last one opened.
 */
async function openedImage() {
  if (document.querySelector("dialog[open]") !== null) {
    waitingImage = true;
    return;
  }
  waitingImage = false;
  if (await extract.openedImage()) choose("extrair");
}

// A dialog closed: the image that waited for it opens, once no other dialog is over the window.
document.addEventListener(
  "close",
  (event) => {
    if (!(event.target instanceof HTMLDialogElement) || !waitingImage) return;
    if (document.querySelector("dialog[open]") === null) void openedImage();
  },
  true,
);

async function start() {
  speak(await invoke<string[]>("languages").catch(() => []));
  translatePage();
  extract.start();
  hide.start();
  myCode.start();
  addContact.start();
  contacts.start();
  document.documentElement.classList.add("pronta");
  await listen<string>(MENU, (event) => menuItemChosen(event.payload));
  await menus.start();
  await listen(IMAGE_OPENED, openedImage);
  await openedImage();
}

void start();
