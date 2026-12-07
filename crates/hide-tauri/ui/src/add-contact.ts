// «Adicionar contacto», as on the Mac (crates/hide-app/src/sections/add_contact.rs): a code and a
// name, saved as a contact. Contactos shows it in its column; Ocultar and Extrair show the same form
// over the window, in a dialog (`ask`).
//
// It takes a link, a code alone or any text that holds one, pasted or typed. The app checks the
// code as soon as it changes, and the name is asked for only once the code can be saved: an invalid
// code, one already saved (with its name) or this PC's own is explained first. While a code is
// being typed, «not valid» waits until it was pasted whole or the field is left.
//
// The code also comes from the QR the other person shows, read by the app in an image: chosen with
// «Ler QR de uma imagem…» or Ctrl+O, dropped on the form, or pasted with Ctrl+V when what is on the
// clipboard is an image and not words. A newer image, or anything typed, makes one still being read
// no longer wanted.
import { invoke } from "@tauri-apps/api/core";
import { announce } from "./changes.ts";
import { explanation, refusal, type Refusal } from "./explanation.ts";
import { tr } from "./text.ts";

/** A contact as the app shows it. */
export interface Contact {
  code: string;
  name: string;
  verified: boolean;
}

/** What a command answers when it has no image to give. */
const NO_IMAGE = "NO_IMAGE";

/** The refusals of a code, which are said under the code rather than under the form. */
const CODE_REFUSALS = ["INVALID_CODE", "DUPLICATE_CONTACT", "OWN_CODE"];

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const form = element<HTMLFormElement>("adicionar-contacto-formulario");
const code = element<HTMLInputElement>("codigo-do-contacto");
const chooser = element<HTMLInputElement>("qr-ficheiro");
const hint = element<HTMLElement>("dica-do-codigo");
const problem = element<HTMLElement>("problema-do-codigo");
const name = element<HTMLInputElement>("nome-do-contacto");
const failure = element<HTMLElement>("falha-ao-guardar");
const save = element<HTMLButtonElement>("guardar-contacto");
const dialog = element<HTMLDialogElement>("dialogo-adicionar-contacto");

/** Runs once the form closes: with the contact saved, or with nothing for «Cancelar». */
let done: ((saved: Contact | null) => void) | undefined;
/** Counts the checks of the code: only the answer to the last one is shown. */
let checks = 0;
/** Counts the images read: only the code of the last one, still wanted, goes into the form. */
let reading = 0;

/** What the app answered, as a refusal: a command that failed before the engine gives its code. */
export function asRefusal(answer: unknown): Refusal {
  if (typeof answer === "object" && answer !== null && "code" in answer) return answer as Refusal;
  return { code: String(answer), savedAs: null };
}

export function start() {
  element<HTMLButtonElement>("ler-qr").addEventListener("click", chooseQrImage);
  element<HTMLButtonElement>("cancelar-contacto").addEventListener("click", () => finish(null));
  chooser.addEventListener("change", async () => {
    const file = chooser.files?.[0];
    const bytes = file && new Uint8Array(await file.arrayBuffer());
    // The same file chosen again is a change too.
    chooser.value = "";
    if (bytes) readQr(bytes);
  });
  code.addEventListener("input", (event) => {
    stopReading();
    const inputType = (event as InputEvent).inputType ?? "";
    check(inputType === "insertFromPaste" || inputType === "insertFromDrop");
  });
  code.addEventListener("change", () => check(true));
  name.addEventListener("input", updateSave);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    void saveContact();
  });
  form.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    finish(null);
  });
  // Esc on the dialog itself is «Cancelar» too: the form goes back to Contactos.
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    close();
  });
  // Words go into the field; an image, or a file, is read for its QR.
  form.addEventListener("paste", (event) => {
    const types = event.clipboardData?.types ?? [];
    const file = types.includes("Files") || types.includes("text/uri-list");
    if (!file && types.includes("text/plain")) return;
    event.preventDefault();
    void pasteQr();
  });
  form.addEventListener("dragover", (event) => {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  });
  form.addEventListener("drop", async (event) => {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    const file = event.dataTransfer.files[0];
    if (file) readQr(new Uint8Array(await file.arrayBuffer()));
  });
}

/** Whether the form is open. */
export function isOpen(): boolean {
  return !form.hidden;
}

/**
 * Opens the form empty, or with `text` in it as a code that arrives whole; one already open starts
 * again. `whenDone` runs once, when it is saved or cancelled.
 */
export function open(text: string | undefined, whenDone: (saved: Contact | null) => void) {
  stopReading();
  done = whenDone;
  form.hidden = false;
  code.value = text ?? "";
  name.value = "";
  name.disabled = true;
  failure.hidden = true;
  showProblem(null);
  updateSave();
  if (text) check(true);
  code.focus();
}

/**
 * Opens the form over the window, in a dialog, as the Mac's sheet: from Ocultar («Adicionar
 * contacto…» beside «Para») and from Extrair («Guardar como contacto», with the sender's code). A
 * form open in Contactos is cancelled first; the form goes back there once it is saved or cancelled,
 * and `whenDone` runs then.
 */
export function ask(text: string | undefined, whenDone: (saved: Contact | null) => void) {
  close();
  const home = form.parentElement!;
  const next = form.nextSibling;
  dialog.append(form);
  dialog.showModal();
  open(text, (saved) => {
    dialog.close();
    home.insertBefore(form, next);
    whenDone(saved);
  });
}

/** Whether the form is open in its dialog, over Ocultar or Extrair. */
export function isAsking(): boolean {
  return dialog.open;
}

/** Closes the form with nothing saved, as «Cancelar». */
export function close() {
  if (isOpen()) finish(null);
}

/** The open panel of the system, for the image whose QR is read. */
export function chooseQrImage() {
  chooser.click();
}

/** Reads the QR of the image on the clipboard, if it holds one. */
export async function pasteQr() {
  let file: ArrayBuffer;
  try {
    file = await invoke<ArrayBuffer>("pasted_image");
  } catch (answer) {
    if (answer !== NO_IMAGE) showProblem(asRefusal(answer));
    return;
  }
  readQr(new Uint8Array(file));
}

function finish(saved: Contact | null) {
  stopReading();
  checks++;
  form.hidden = true;
  const whenDone = done;
  done = undefined;
  whenDone?.(saved);
}

/**
 * Checks the code as it is now. One that cannot be saved is explained, and the name is asked for
 * only once it can; «not valid» waits for a code that is `whole`: pasted, or a field that was left.
 */
function check(whole: boolean) {
  const mine = ++checks;
  const text = code.value;
  if (text.trim() === "") {
    showProblem(null);
    accept(false, whole);
    return;
  }
  invoke("check_new_code", { text }).then(
    () => {
      if (mine !== checks) return;
      showProblem(null);
      accept(true, whole);
    },
    (answer) => {
      if (mine !== checks) return;
      const refused = asRefusal(answer);
      showProblem(refused.code === "INVALID_CODE" && !whole ? null : refused);
      accept(false, whole);
    },
  );
}

/** The name asked for, or not; a code accepted whole takes the keyboard to the name. */
function accept(accepted: boolean, whole: boolean) {
  const wasEnabled = !name.disabled;
  name.disabled = !accepted;
  if (accepted && !wasEnabled && whole) name.focus();
  updateSave();
}

/** «Guardar» once the code can be saved and there is a name. */
function updateSave() {
  save.disabled = name.disabled || name.value.trim() === "";
}

function showProblem(refused: Refusal | null) {
  if (refused) problem.textContent = tr(...refusal(refused));
  problem.hidden = refused === null;
  hint.textContent = tr(
    "Cole a ligação ou o código que a pessoa partilhou consigo, ou uma imagem com o QR dela, que também pode arrastar para aqui.",
  );
  hint.hidden = refused !== null;
}

/** An image being read is no longer wanted. */
function stopReading() {
  reading++;
  if (problem.hidden) showProblem(null);
}

/**
 * Reads the QR of `file` in the app. The code in it goes into the form, as one pasted whole; an
 * image without one is explained, and the form keeps what it had.
 */
function readQr(file: Uint8Array<ArrayBuffer>) {
  stopReading();
  const mine = reading;
  problem.hidden = true;
  hint.textContent = tr("A ler o QR…");
  hint.hidden = false;
  invoke<string>("read_qr", file).then(
    (text) => {
      if (mine !== reading || !isOpen()) return;
      code.value = text;
      showProblem(null);
      check(true);
    },
    (answer) => {
      if (mine !== reading || !isOpen()) return;
      showProblem(asRefusal(answer));
    },
  );
}

async function saveContact() {
  if (save.disabled) return;
  const text = code.value;
  try {
    const contact = await invoke<Contact>("add_contact", { text, name: name.value });
    announce("contactos");
    finish(contact);
  } catch (answer) {
    const refused = asRefusal(answer);
    if (CODE_REFUSALS.includes(refused.code)) {
      showProblem(refused);
      failure.hidden = true;
      accept(false, false);
    } else {
      failure.textContent = explanation(refused.code).map((key) => tr(key)).join(" ");
      failure.hidden = false;
    }
  }
}
