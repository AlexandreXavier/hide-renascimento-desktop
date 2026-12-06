// Extrair: the message a cover image carries. An image goes in with Ctrl+O or «Escolher imagem…»,
// dragged onto the section, pasted with Ctrl+V or opened on a command line, and the message, or the
// reason there is none, comes out beside the image. Nothing is asked in between.
//
// What is read is the file itself, never a copy converted: the bytes of the file chosen or dropped,
// and the original the clipboard holds. The app extracts off the interface's thread; a newer image
// replaces one still being extracted, whose result is not shown.
import { invoke } from "@tauri-apps/api/core";
import { explanation } from "./explanation.ts";
import { tr } from "./text.ts";

/** What a command answers when it has no image to give. */
const NO_IMAGE = "NO_IMAGE";

type Outcome =
  | { kind: "waiting" }
  | { kind: "extracting" }
  | { kind: "message"; text: string }
  | { kind: "failed"; code: string };

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const section = element<HTMLElement>("extrair");
const picture = element<HTMLImageElement>("extrair-imagem");
const chooser = element<HTMLInputElement>("extrair-ficheiro");
const status = element<HTMLElement>("extrair-estado");
const result = element<HTMLElement>("extrair-resultado");
const message = element<HTMLTextAreaElement>("mensagem-extraida");
const copy = element<HTMLButtonElement>("extrair-copiar");

/** Counts the images received: a result is shown only if no newer image came since. */
let received = 0;
/** The message shown, as it was written: what Copiar copies. */
let shownText = "";

export function start() {
  element<HTMLButtonElement>("extrair-escolher").addEventListener("click", chooseImage);
  chooser.addEventListener("change", async () => {
    const file = chooser.files?.[0];
    const bytes = file && new Uint8Array(await file.arrayBuffer());
    // The same file chosen again is a change too.
    chooser.value = "";
    if (bytes) receive(bytes);
  });
  section.addEventListener("dragover", (event) => {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  });
  section.addEventListener("drop", async (event) => {
    event.preventDefault();
    const file = event.dataTransfer?.files[0];
    if (file) receive(new Uint8Array(await file.arrayBuffer()));
  });
  copy.addEventListener("click", async () => {
    await navigator.clipboard.writeText(shownText);
    copy.textContent = tr("Copiado");
  });
  picture.addEventListener("error", () => (picture.hidden = true));
  show({ kind: "waiting" });
}

/** The open panel of the system, for PNG and JPEG. */
export function chooseImage() {
  chooser.click();
}

/** Extracts the image on the clipboard, if it holds one. */
export function pasteImage(): Promise<boolean> {
  return receiveFrom("pasted_image");
}

/** Extracts the image last opened on a command line, if there is one left. */
export function openedImage(): Promise<boolean> {
  return receiveFrom("opened_image");
}

/** Extracts the image `command` gives; false when it gives none. */
async function receiveFrom(command: string): Promise<boolean> {
  let file: ArrayBuffer;
  try {
    file = await invoke<ArrayBuffer>(command);
  } catch (code) {
    if (code === NO_IMAGE) return false;
    // A file that could not be read never reaches the engine.
    received++;
    showImage(undefined);
    show({ kind: "failed", code: String(code) });
    return true;
  }
  receive(new Uint8Array(file));
  return true;
}

function receive(file: Uint8Array<ArrayBuffer>) {
  const mine = ++received;
  showImage(file);
  show({ kind: "extracting" });
  invoke<{ text: string }>("extract", file).then(
    (extracted) => mine === received && show({ kind: "message", text: extracted.text }),
    (code) => mine === received && show({ kind: "failed", code: String(code) }),
  );
}

/** The image beside what it gives; the webview's own decoder draws it, from memory. */
function showImage(file: Uint8Array<ArrayBuffer> | undefined) {
  if (picture.src) URL.revokeObjectURL(picture.src);
  picture.removeAttribute("src");
  picture.hidden = file === undefined;
  if (file) picture.src = URL.createObjectURL(new Blob([file]));
}

function show(outcome: Outcome) {
  const paragraphs =
    outcome.kind === "waiting"
      ? [tr("Escolha uma imagem para ver a mensagem que ela traz.")]
      : outcome.kind === "extracting"
        ? [tr("A extrair…")]
        : outcome.kind === "failed"
          ? explanation(outcome.code).map((key) => tr(key))
          : [];
  status.replaceChildren(
    ...paragraphs.map((text) => {
      const paragraph = document.createElement("p");
      paragraph.textContent = text;
      return paragraph;
    }),
  );
  status.hidden = paragraphs.length === 0;
  status.classList.toggle("secundario", outcome.kind === "waiting" || outcome.kind === "extracting");
  section.setAttribute("aria-busy", String(outcome.kind === "extracting"));
  // Verbatim: the text exactly as it was written.
  shownText = outcome.kind === "message" ? outcome.text : "";
  message.value = shownText;
  copy.textContent = tr("Copiar");
  result.hidden = outcome.kind !== "message";
}
