// The window of HIDE para Windows and HIDE para Linux: Ocultar, Extrair and Contactos in a tab
// list, chosen with a click, Ctrl+1, Ctrl+2 and Ctrl+3, or the arrows on the tabs. Each section
// keeps what it has while another is shown: it is only hidden.
//
// The texts are in the system's language, which the app asks for before the window is shown. An
// image opened on a command line, at launch or later, opens in Extrair, and the other sections
// keep what they have.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as extract from "./extract.ts";
import * as myCode from "./my-code.ts";
import { commandForShortcut, sections, sectionForShortcut, sectionNextTo, type Section } from "./sections.ts";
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

document.addEventListener("keydown", (event) => {
  const section = sectionForShortcut(event);
  if (section !== undefined) {
    event.preventDefault();
    choose(section);
    return;
  }
  const command = commandForShortcut(event);
  if (command === "colar" && takesText(event.target)) return;
  if (command === undefined || chosen !== "extrair") return;
  event.preventDefault();
  if (command === "abrir") extract.chooseImage();
  else void extract.pasteImage();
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
  myCode.start();
  document.documentElement.classList.add("pronta");
  await listen(IMAGE_OPENED, openedImage);
  await openedImage();
}

void start();
