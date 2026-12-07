// Ocultar: a message hidden in a cover image, for «Qualquer pessoa» or for a contact chosen in
// «Para». The cover goes in with Ctrl+O or «Escolher imagem…», dragged onto the section, or pasted
// with Ctrl+V; while the message is written, Ctrl+V pastes words into it, and an image alone as the
// cover. Under the message, the bytes written against the space in the image (less for a contact,
// whose envelope takes part of it); «Ocultar mensagem» is there only when Ocultar can go ahead.
//
// «Adicionar contacto…» saves a contact without leaving Ocultar, and it becomes the recipient. «Para»
// follows the contacts as they change anywhere in the app: a contact renamed or given a new code is
// still the recipient, and one removed leaves «Qualquer pessoa». The first message for a contact
// creates the identity of this PC, once the person has read what that means; an open one never does.
//
// The cover and the result stay in the app, where Ocultar is decided (src/hide_flow.rs): this
// shows what the app says, each time it says Ocultar changed. The result is shown only once the
// image written was reopened and gave the message back. It leaves the app through «Guardar…»
// (Ctrl+S), «Copiar» or dragged out of the window; once it has, «Nova mensagem» and «Fechar» start
// again from nothing, and before that «Fechar» goes back to the cover and the message.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as addContact from "./add-contact.ts";
import type { Contact } from "./add-contact.ts";
import { announce, watch } from "./changes.ts";
import { explanation } from "./explanation.ts";
import { number, tr } from "./text.ts";

/** The event of Ocultar changed in the app. */
const HIDE_CHANGED = "ocultar-mudou";

/** What a command answers when it has no image to give. */
const NO_IMAGE = "NO_IMAGE";

interface Size {
  width: number;
  height: number;
}

type Cover =
  | { state: "none" }
  | { state: "opening" }
  | ({ state: "ready"; reducedFrom: Size | null } & Size)
  | { state: "failed"; code: string };

type Space =
  | { kind: "noCover" }
  | { kind: "coverTooSmall" }
  | { kind: "emptyMessage"; capacity: number }
  | { kind: "tooLong"; bytes: number; capacity: number; by: number }
  | { kind: "fits"; bytes: number; capacity: number };

/** What the app says Ocultar shows, for the message written (src/hiding.rs). */
interface Shown {
  cover: Cover;
  /** The contact the message is for; null for «Qualquer pessoa». */
  recipient: { code: string; name: string } | null;
  space: Space;
  editable: boolean;
  canHide: boolean;
  hiding: boolean;
  failure: string | null;
  result: ({ id: number; delivered: boolean } & Size) | null;
  dragOut: boolean;
}

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const section = element<HTMLElement>("ocultar");
const editor = element<HTMLElement>("ocultar-edicao");
const coverImage = element<HTMLImageElement>("ocultar-capa");
const coverStatus = element<HTMLElement>("ocultar-estado-da-capa");
const coverSize = element<HTMLElement>("ocultar-dimensao");
const coverReduced = element<HTMLElement>("ocultar-reduzida");
const chooser = element<HTMLInputElement>("ocultar-ficheiro");
const recipient = element<HTMLSelectElement>("ocultar-para");
const addRecipient = element<HTMLButtonElement>("ocultar-adicionar-contacto");
const recipientNote = element<HTMLElement>("ocultar-nota-do-destinatario");
const identityDialog = element<HTMLDialogElement>("dialogo-criar-identidade");
const message = element<HTMLTextAreaElement>("mensagem-a-ocultar");
const space = element<HTMLElement>("ocultar-espaco");
const hideButton = element<HTMLButtonElement>("ocultar-mensagem");
const progress = element<HTMLElement>("ocultar-progresso");
const failure = element<HTMLElement>("ocultar-falha");
const resultPage = element<HTMLElement>("ocultar-resultado");
const resultImage = element<HTMLImageElement>("resultado-imagem");
const resultSize = element<HTMLElement>("resultado-dimensao");
const save = element<HTMLButtonElement>("resultado-guardar");
const copy = element<HTMLButtonElement>("resultado-copiar");
const newMessage = element<HTMLButtonElement>("resultado-nova");
const close = element<HTMLButtonElement>("resultado-fechar");
const resultFailure = element<HTMLElement>("resultado-falha");

/** What was shown last. */
let shown: Shown | undefined;
/** Counts the questions to the app: an answer is shown only if no newer one was asked since. */
let asked = 0;
/** The file of the cover sent last, drawn once the app says it opened. */
let coverFile: Uint8Array<ArrayBuffer> | undefined;
/** The file the cover's picture is drawn from. */
let coverDrawn: Uint8Array<ArrayBuffer> | undefined;
/** The result whose picture is drawn. */
let resultDrawn: number | undefined;
/** Where the button went down on the result, to drag it out once the pointer moves. */
let pressed: { x: number; y: number } | undefined;
/** The contacts «Para» offers after «Qualquer pessoa», by name, read again after every change. */
let recipients: Contact[] = [];
/** Counts the readings of the contacts: only the last one is shown. */
let readings = 0;
/** The options «Para» shows, as their codes and names. */
let recipientOptions = "";

export function start() {
  element<HTMLButtonElement>("ocultar-escolher").addEventListener("click", chooseCover);
  chooser.addEventListener("change", async () => {
    const file = chooser.files?.[0];
    const bytes = file && new Uint8Array(await file.arrayBuffer());
    // The same file chosen again is a change too.
    chooser.value = "";
    if (bytes) openCover(bytes);
  });
  section.addEventListener("dragover", (event) => {
    if (!event.dataTransfer?.types.includes("Files") || !takesCover()) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  });
  section.addEventListener("drop", async (event) => {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    const file = event.dataTransfer.files[0];
    if (file && takesCover()) openCover(new Uint8Array(await file.arrayBuffer()));
  });
  // A cover the engine opened and the webview does not draw is still the cover.
  coverImage.addEventListener("error", () => (coverImage.hidden = true));
  message.addEventListener("input", refresh);
  // Words go into the message; a file, or an image alone, is the cover.
  message.addEventListener("paste", (event) => {
    const types = event.clipboardData?.types ?? [];
    const file = types.includes("Files") || types.includes("text/uri-list");
    if (!file && types.includes("text/plain")) return;
    event.preventDefault();
    void pasteCover();
  });
  recipient.addEventListener("change", () => {
    void invoke("choose_recipient", { code: recipient.value === "" ? null : recipient.value });
  });
  addRecipient.addEventListener("click", () => {
    addContact.ask(undefined, async (saved) => {
      if (!saved) return addRecipient.focus();
      await readRecipients();
      await invoke("choose_recipient", { code: saved.code });
      recipient.focus();
    });
  });
  // A contact saved, renamed, given a new code or removed anywhere in the app.
  watch("contactos", async (replaced) => {
    await readRecipients();
    await invoke("follow_contacts", { replaced: replaced ?? null });
  });
  hideButton.addEventListener("click", hideMessage);
  save.addEventListener("click", saveResult);
  copy.addEventListener("click", copyResult);
  newMessage.addEventListener("click", async () => {
    await invoke("new_message");
    startedOver();
  });
  close.addEventListener("click", closeResult);
  resultImage.addEventListener("dragstart", (event) => event.preventDefault());
  resultImage.addEventListener("pointerdown", (event) => {
    if (event.button === 0 && shown?.dragOut) pressed = { x: event.clientX, y: event.clientY };
  });
  resultImage.addEventListener("pointermove", (event) => {
    if (!pressed || (event.buttons & 1) === 0) return;
    if (Math.hypot(event.clientX - pressed.x, event.clientY - pressed.y) < 4) return;
    pressed = undefined;
    void invoke("drag_result", { name: resultName() });
  });
  for (const name of ["pointerup", "pointercancel"]) {
    resultImage.addEventListener(name, () => (pressed = undefined));
  }
  void listen(HIDE_CHANGED, refresh);
  void readRecipients();
  refresh();
}

/** The contacts «Para» offers, read again. */
async function readRecipients() {
  const mine = ++readings;
  let all: Contact[];
  try {
    all = await invoke<Contact[]>("contacts");
  } catch {
    // Contactos says why the contacts cannot be read; «Para» offers anyone.
    all = [];
  }
  if (mine !== readings) return;
  recipients = all;
  if (shown) showRecipients(shown);
}

/**
 * «Ocultar mensagem». A message for a contact names its sender, so on a PC with no identity yet the
 * person is first told that one is created, and nothing is hidden unless they agree.
 */
async function hideMessage() {
  if (!shown?.canHide) return;
  const addressed = shown.recipient !== null;
  if (addressed && (await needsIdentity()) && !(await confirmIdentity())) return;
  await invoke("hide_message", { text: message.value });
  // The first addressed message created the identity; Contactos shows its code.
  if (addressed) announce("identidade");
}

/**
 * Whether this PC has no identity yet, to create first. Without a vault there is nothing to ask:
 * the hide explains why it cannot be addressed.
 */
async function needsIdentity(): Promise<boolean> {
  try {
    const mine = await invoke<{ vault: boolean; link: string | null }>("my_code");
    return mine.vault && mine.link === null;
  } catch {
    return false;
  }
}

/** «Criar a sua identidade?»: true once the person chose «Criar identidade e ocultar». */
function confirmIdentity(): Promise<boolean> {
  return new Promise((answer) => {
    identityDialog.returnValue = "";
    identityDialog.addEventListener("close", () => answer(identityDialog.returnValue === "confirmar"), {
      once: true,
    });
    identityDialog.showModal();
  });
}

/** «Qualquer pessoa» and the contacts by name, the recipient chosen, and what that means. */
function showRecipients(now: Shown) {
  const chosen = now.recipient;
  const options = [{ code: "", name: tr("Qualquer pessoa") }, ...recipients];
  // The recipient, until the contacts read again name it.
  if (chosen && !recipients.some((contact) => contact.code === chosen.code)) options.push(chosen);
  // Made again only when they changed: not under the person's pointer at each key typed.
  const shownOptions = JSON.stringify(options.map(({ code, name }) => [code, name]));
  if (shownOptions !== recipientOptions) {
    recipientOptions = shownOptions;
    recipient.replaceChildren(
      ...options.map(({ code, name }) => {
        const option = document.createElement("option");
        option.value = code;
        option.textContent = name;
        return option;
      }),
    );
  }
  recipient.value = chosen?.code ?? "";
  recipient.disabled = !now.editable;
  addRecipient.disabled = !now.editable;
  recipientNote.textContent = chosen
    ? tr("Só %@ consegue extrair esta mensagem. Depois de ocultada, também não a vai conseguir reler.", chosen.name)
    : tr("Qualquer pessoa com a imagem consegue extrair uma mensagem aberta.");
}

/** Whether a cover can be chosen now: not while the result is shown. */
export function takesCover(): boolean {
  return !shown?.result;
}

/** Whether the result is shown. */
export function showsResult(): boolean {
  return !!shown?.result;
}

/** The open panel of the system, for JPEG, PNG and WebP. */
export function chooseCover() {
  if (takesCover()) chooser.click();
}

/** The image on the clipboard as the cover, if it holds one. */
export async function pasteCover() {
  if (!takesCover()) return;
  try {
    openCover(new Uint8Array(await invoke<ArrayBuffer>("pasted_image")));
  } catch (code) {
    // A clipboard with no image pastes nothing; a file copied that cannot be read is no image.
    if (code !== NO_IMAGE) openCover(new Uint8Array());
  }
}

/** «Guardar…»: the PNG, named «imagem.png» in the language of the app. */
export async function saveResult() {
  if (!showsResult()) return;
  resultFailure.hidden = true;
  try {
    await invoke("save_result", { name: resultName() });
  } catch (code) {
    if (code === NO_IMAGE) return;
    resultFailure.textContent = tr("Não foi possível guardar a imagem.");
    resultFailure.hidden = false;
  }
}

/** «Copiar»: the PNG on the clipboard. */
export async function copyResult() {
  if (!showsResult()) return;
  try {
    await invoke("copy_result");
    copy.textContent = tr("Copiado");
  } catch {
    copy.textContent = tr("Copiar");
  }
}

/** «Fechar» on the result. */
export async function closeResult() {
  if (!showsResult()) return;
  if (await invoke<boolean>("close_result")) startedOver();
  else message.focus();
}

/** The name of the result wherever it goes, which says nothing of what it carries. */
function resultName(): string {
  return `${tr("imagem")}.png`;
}

/** Ocultar started again from nothing: the message goes too. */
function startedOver() {
  message.value = "";
  refresh();
}

function openCover(file: Uint8Array<ArrayBuffer>) {
  coverFile = file;
  void invoke("open_cover", file);
}

/** Asks the app what Ocultar shows for the message written, and shows it. */
async function refresh() {
  const mine = ++asked;
  const answer = await invoke<Shown>("hide_state", { text: message.value });
  if (mine === asked) show(answer);
}

function paragraphs(container: HTMLElement, texts: string[]) {
  container.replaceChildren(
    ...texts.map((text) => {
      const paragraph = document.createElement("p");
      paragraph.textContent = text;
      return paragraph;
    }),
  );
}

function spaceText(space: Space): string {
  switch (space.kind) {
    case "noCover":
      return tr("Escolha uma imagem de cobertura para ver o espaço disponível.");
    case "coverTooSmall":
      return tr("Esta imagem é demasiado pequena para levar uma mensagem.");
    case "emptyMessage":
      return tr("Escreva a mensagem a ocultar. Cabem %@ bytes nesta imagem.", number(space.capacity));
    case "tooLong":
      return tr(
        "%@ de %@ bytes: a mensagem tem %@ a mais para esta imagem.",
        number(space.bytes),
        number(space.capacity),
        number(space.by),
      );
    case "fits":
      return tr("%@ de %@ bytes", number(space.bytes), number(space.capacity));
  }
}

function show(now: Shown) {
  const before = shown;
  shown = now;
  const { cover } = now;

  paragraphs(
    coverStatus,
    cover.state === "none"
      ? [tr("Escolha a imagem que vai levar a mensagem.")]
      : cover.state === "opening"
        ? [tr("A abrir a imagem…")]
        : cover.state === "failed"
          ? explanation(cover.code).map((key) => tr(key))
          : [],
  );
  coverStatus.classList.toggle("secundario", cover.state === "none" || cover.state === "opening");
  coverSize.hidden = cover.state !== "ready";
  coverReduced.hidden = cover.state !== "ready" || cover.reducedFrom === null;
  if (cover.state === "ready") {
    coverSize.textContent = tr("%@ × %@ px", number(cover.width), number(cover.height));
    if (cover.reducedFrom) {
      const { width, height } = cover.reducedFrom;
      coverReduced.textContent = tr("Reduzida de %@ × %@ px", number(width), number(height));
    }
    if (coverDrawn !== coverFile && coverFile) draw(coverImage, coverFile);
    coverDrawn = coverFile;
  } else {
    draw(coverImage, undefined);
    coverDrawn = undefined;
  }

  showRecipients(now);
  space.textContent = spaceText(now.space);
  space.classList.toggle("excesso", now.space.kind === "tooLong" || now.space.kind === "coverTooSmall");
  message.readOnly = !now.editable;
  hideButton.disabled = !now.canHide;
  progress.hidden = !now.hiding;
  failure.hidden = now.failure === null;
  failure.textContent = now.failure === null ? "" : explanation(now.failure).map((key) => tr(key)).join(" ");
  section.setAttribute("aria-busy", String(now.hiding || cover.state === "opening"));

  const result = now.result;
  editor.hidden = result !== null;
  resultPage.hidden = result === null;
  if (result === null) {
    if (resultDrawn !== undefined) draw(resultImage, undefined);
    resultDrawn = undefined;
    return;
  }
  resultSize.textContent = tr(
    "%@ × %@ px. Envie-a como fotografia: a mensagem resiste ao envio, mas perde-se se a imagem for recortada, editada ou redimensionada.",
    number(result.width),
    number(result.height),
  );
  newMessage.hidden = !result.delivered;
  resultImage.classList.toggle("arrastavel", now.dragOut);
  if (resultDrawn !== result.id) {
    resultDrawn = result.id;
    copy.textContent = tr("Copiar");
    resultFailure.hidden = true;
    void drawResult(result.id);
    if (!before?.result) save.focus();
  }
}

/** The result's picture, from the PNG the app holds; the webview's own decoder draws it. */
async function drawResult(id: number) {
  try {
    const png = await invoke<ArrayBuffer>("result_image");
    if (resultDrawn === id) draw(resultImage, new Uint8Array(png));
  } catch {
    // The result went meanwhile.
  }
}

/** `image` drawing `file` from memory, or nothing. */
function draw(image: HTMLImageElement, file: Uint8Array<ArrayBuffer> | undefined) {
  if (image.src) URL.revokeObjectURL(image.src);
  image.removeAttribute("src");
  if (image !== resultImage) image.hidden = file === undefined;
  if (file) image.src = URL.createObjectURL(new Blob([file]));
}
