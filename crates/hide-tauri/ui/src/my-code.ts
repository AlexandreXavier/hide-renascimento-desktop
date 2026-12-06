// «O meu código», in Contactos, as on the Mac: before there is an identity it says what one is,
// that it belongs to this PC and this person's login and has no backup, with the one button that
// creates it. Afterwards it shows the code as a QR and as the link
// https://app.hideapp.uk/#contacto=<código>, which Copiar ligação copies. On a Linux with no Secret
// Service, it says why no identity can be created there and what to install.
//
// The identity is in the system's vault, which the app reads and writes; nothing of it is here.
import { invoke } from "@tauri-apps/api/core";
import { announce, watch } from "./changes.ts";
import { explanation } from "./explanation.ts";
import { tr } from "./text.ts";

/** What the app says of the identity: whether there is a vault, and the link of its code. */
interface MyCode {
  vault: boolean;
  link: string | null;
}

type Shown = { kind: "no-vault" } | { kind: "none"; error?: string } | { kind: "code"; link: string };

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const noIdentity = element<HTMLElement>("sem-identidade");
const noVault = element<HTMLElement>("sem-cofre");
const myCode = element<HTMLElement>("meu-codigo");
const create = element<HTMLButtonElement>("criar-identidade");
const note = element<HTMLElement>("nota-da-identidade");
const qr = element<HTMLImageElement>("qr-do-meu-codigo");
const link = element<HTMLElement>("ligacao-do-meu-codigo");
const copy = element<HTMLButtonElement>("copiar-ligacao");

export function start() {
  create.addEventListener("click", createIdentity);
  copy.addEventListener("click", async () => {
    await navigator.clipboard.writeText(link.textContent ?? "");
    copy.textContent = tr("Copiada");
  });
  // The identity may be created elsewhere: in the verification of a contact.
  watch("identidade", () => void refresh());
  void refresh();
}

/** Shows the identity as the vault has it now. */
export async function refresh() {
  try {
    const code = await invoke<MyCode>("my_code");
    if (!code.vault) show({ kind: "no-vault" });
    else if (code.link === null) show({ kind: "none" });
    else show({ kind: "code", link: code.link });
  } catch (code) {
    show({ kind: "none", error: String(code) });
  }
}

async function createIdentity() {
  create.disabled = true;
  try {
    show({ kind: "code", link: await invoke<string>("create_identity") });
    announce("identidade");
  } catch (code) {
    show({ kind: "none", error: String(code) });
  } finally {
    create.disabled = false;
  }
}

function show(shown: Shown) {
  noVault.hidden = shown.kind !== "no-vault";
  noIdentity.hidden = shown.kind !== "none";
  myCode.hidden = shown.kind !== "code";
  if (shown.kind === "none") {
    // Under «Criar identidade»: that open messages need none, or why the vault failed.
    const paragraphs = shown.error
      ? explanation(shown.error).map((key) => tr(key))
      : [tr("As mensagens abertas não precisam de identidade.")];
    note.replaceChildren(
      ...paragraphs.map((text) => {
        const paragraph = document.createElement("p");
        paragraph.textContent = text;
        return paragraph;
      }),
    );
    note.classList.toggle("secundario", !shown.error);
    note.classList.toggle("erro", Boolean(shown.error));
  }
  if (shown.kind === "code" && link.textContent !== shown.link) {
    link.textContent = shown.link;
    copy.textContent = tr("Copiar ligação");
    void showQr(shown.link);
  }
}

/** The QR of the link, drawn by the engine, from memory. */
async function showQr(text: string) {
  const png = await invoke<ArrayBuffer>("qr", { text });
  if (link.textContent !== text) return;
  if (qr.src) URL.revokeObjectURL(qr.src);
  qr.src = URL.createObjectURL(new Blob([png], { type: "image/png" }));
}
