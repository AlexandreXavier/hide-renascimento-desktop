// The contacts column of Contactos, as on the Mac (crates/hide-app/src/sections/contact_list.rs):
// the list by name, «Adicionar contacto», and the contact chosen in the list.
//
// A contact shows its name and its code, «Mudar o nome» and «Substituir código» (each in a dialog),
// the verification number with «Verificado», and «Apagar contacto», after a confirmation. Without
// an identity there is no number: the column offers to create one, with what it means; on a Linux
// with no Secret Service, where none can be created, it says why, as «O meu código» does.
//
// The contacts are the app's (src/contacts.rs), which keeps every rule: this shows what it says.
// Every change is announced, and the column follows the changes made elsewhere.
import { invoke } from "@tauri-apps/api/core";
import * as addContact from "./add-contact.ts";
import { asRefusal, type Contact } from "./add-contact.ts";
import { announce, watch } from "./changes.ts";
import { explanation, refusal, type Refusal } from "./explanation.ts";
import { tr } from "./text.ts";

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const list = element<HTMLUListElement>("lista-de-contactos");
const note = element<HTMLElement>("nota-dos-contactos");
const add = element<HTMLButtonElement>("adicionar-contacto");
const detail = element<HTMLElement>("contacto-escolhido");
const detailName = element<HTMLElement>("nome-do-contacto-escolhido");
const detailCode = element<HTMLElement>("codigo-do-contacto-escolhido");
const detailFailure = element<HTMLElement>("falha-do-contacto");
const verification = element<HTMLElement>("verificacao");
const number = element<HTMLElement>("numero-da-verificacao");
const verified = element<HTMLInputElement>("contacto-verificado");
const compare = element<HTMLElement>("comparar-o-numero");
const needsIdentity = element<HTMLElement>("verificacao-sem-identidade");
const canCreate = element<HTMLElement>("verificacao-por-criar");
const noVault = element<HTMLElement>("verificacao-sem-cofre");
const createIdentity = element<HTMLButtonElement>("criar-identidade-para-verificar");
const renameDialog = element<HTMLDialogElement>("dialogo-mudar-o-nome");
const newName = element<HTMLInputElement>("novo-nome");
const replaceDialog = element<HTMLDialogElement>("dialogo-substituir-codigo");
const newCode = element<HTMLInputElement>("novo-codigo");
const removeDialog = element<HTMLDialogElement>("dialogo-apagar-contacto");

/** The contacts as the list shows them, read again after every change. */
let contacts: Contact[] = [];
/** The code of the contact chosen, whose details are shown. */
let chosen: string | null = null;
/** Count the readings of the list and of the verification number: only the last of each is shown. */
let readings = 0;
let numbers = 0;

export function start() {
  add.addEventListener("click", () => startAdding(undefined));
  verified.addEventListener("change", () => {
    const contact = chosenContact();
    if (contact) void changed(invoke<Contact>("set_verified", { code: contact.code, verified: verified.checked }));
  });
  element<HTMLButtonElement>("mudar-o-nome").addEventListener("click", askRename);
  element<HTMLButtonElement>("substituir-codigo").addEventListener("click", askReplace);
  element<HTMLButtonElement>("apagar-contacto").addEventListener("click", askRemove);
  createIdentity.addEventListener("click", async () => {
    createIdentity.disabled = true;
    try {
      await invoke("create_identity");
      announce("identidade");
    } catch (code) {
      say(explanation(String(code)).map((key) => tr(key)).join(" "));
    } finally {
      createIdentity.disabled = false;
    }
  });
  watch("contactos", () => void reload());
  watch("identidade", () => void showChosen());
  void reload();
}

/** «Adicionar contacto» in place of the contact chosen, empty or with `code` in it. */
export function startAdding(code: string | undefined) {
  chosen = null;
  detailFailure.hidden = true;
  showList();
  detail.hidden = true;
  addContact.open(code, (saved) => {
    if (saved) {
      chosen = saved.code;
      void reload();
    } else {
      void showChosen();
    }
  });
}

/** The contacts read again, with the one chosen still chosen when it is still there. */
async function reload() {
  const mine = ++readings;
  let all: Contact[];
  let failure: string | null = null;
  try {
    all = await invoke<Contact[]>("contacts");
  } catch (answer) {
    all = [];
    failure = tr(explanation(asRefusal(answer).code)[0]!);
  }
  if (mine !== readings) return;
  contacts = all;
  if (!contacts.some((contact) => contact.code === chosen)) chosen = null;
  note.textContent = failure ?? tr("Guarde o código de uma pessoa para lhe poder destinar mensagens.");
  note.classList.toggle("falha", failure !== null);
  note.hidden = contacts.length > 0 && failure === null;
  showList();
  await showChosen();
}

/** The rows of the list: each name, the mark of a contact verified, and the one chosen. */
function showList() {
  list.replaceChildren(
    ...contacts.map((contact) => {
      const row = document.createElement("li");
      const button = document.createElement("button");
      button.type = "button";
      button.setAttribute("aria-current", String(contact.code === chosen));
      const name = document.createElement("span");
      name.className = "nome";
      name.textContent = contact.name;
      button.append(name);
      if (contact.verified) {
        const mark = document.createElement("span");
        mark.className = "verificado";
        mark.setAttribute("role", "img");
        mark.setAttribute("aria-label", tr("Verificado"));
        mark.textContent = "✓";
        button.append(mark);
      }
      button.addEventListener("click", () => {
        addContact.close();
        chosen = contact.code;
        detailFailure.hidden = true;
        showList();
        void showChosen();
      });
      row.append(button);
      return row;
    }),
  );
}

function chosenContact(): Contact | undefined {
  return contacts.find((contact) => contact.code === chosen);
}

/** The details of the contact chosen, or nothing while adding or when none is. */
async function showChosen() {
  const contact = addContact.isOpen() ? undefined : chosenContact();
  detail.hidden = contact === undefined;
  if (!contact) return;
  detailName.textContent = contact.name;
  // Another contact, or another code: nothing of the last one's verification until the app answers.
  if (detailCode.textContent !== contact.code) {
    verification.hidden = true;
    needsIdentity.hidden = true;
  }
  detailCode.textContent = contact.code;
  const mine = ++numbers;
  let digits: string | null;
  try {
    digits = await invoke<string | null>("verification_number", { code: contact.code });
  } catch (answer) {
    if (mine !== numbers) return;
    say(tr(explanation(asRefusal(answer).code)[0]!));
    digits = null;
  }
  if (mine !== numbers) return;
  // No number for want of an identity: on a Linux with no Secret Service none can be created, and
  // the column says why instead of offering one.
  const vault = digits !== null || (await hasVault());
  if (mine !== numbers) return;
  verification.hidden = digits === null;
  needsIdentity.hidden = digits !== null;
  canCreate.hidden = !vault;
  noVault.hidden = vault;
  if (digits !== null) {
    number.textContent = digits;
    verified.checked = contact.verified;
    compare.textContent = tr(
      "Compare este número com o que %@ vê, em pessoa ou por chamada. Só é igual nos dois dispositivos quando os códigos que trocaram são os verdadeiros. É opcional.",
      contact.name,
    );
  }
}

/** Whether the system has a vault to keep an identity in, as «O meu código» asks it. */
async function hasVault(): Promise<boolean> {
  try {
    return (await invoke<{ vault: boolean }>("my_code")).vault;
  } catch {
    return true;
  }
}

/** Why the last change to the contact chosen was refused. */
function say(text: string) {
  detailFailure.textContent = text;
  detailFailure.hidden = false;
}

/** The contact as a change left it, or why it was refused. */
async function changed(change: Promise<Contact>, replacing?: string) {
  try {
    const contact = await change;
    detailFailure.hidden = true;
    chosen = contact.code;
    announce("contactos", replacing === undefined ? undefined : { from: replacing, to: contact.code });
  } catch (answer) {
    const refused: Refusal = asRefusal(answer);
    await reload();
    say(tr(...refusal(refused)));
  }
}

/** Shows `dialog` over the window; `confirmed` runs when its first button is chosen. */
function ask(dialog: HTMLDialogElement, confirmed: () => void) {
  dialog.returnValue = "";
  dialog.addEventListener(
    "close",
    () => {
      if (dialog.returnValue === "confirmar") confirmed();
    },
    { once: true },
  );
  dialog.showModal();
}

function askRename() {
  const contact = chosenContact();
  if (!contact) return;
  newName.value = contact.name;
  ask(renameDialog, () => {
    void changed(invoke<Contact>("rename_contact", { code: contact.code, name: newName.value }));
  });
  newName.select();
}

function askReplace() {
  const contact = chosenContact();
  if (!contact) return;
  newCode.value = "";
  ask(replaceDialog, () => {
    void changed(invoke<Contact>("replace_code", { code: contact.code, text: newCode.value }), contact.code);
  });
}

function askRemove() {
  const contact = chosenContact();
  if (!contact) return;
  ask(removeDialog, async () => {
    try {
      await invoke("remove_contact", { code: contact.code });
      chosen = null;
      announce("contactos");
    } catch (answer) {
      say(tr(explanation(asRefusal(answer).code)[0]!));
    }
  });
}
