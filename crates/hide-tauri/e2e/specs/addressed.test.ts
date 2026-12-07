// Addressed messages from the outside, as AddressedUITests does on the Mac. A contact added from
// Ocultar becomes the recipient in «Para», the space shrinks, the note warns that not even the
// sender reads it again, and the first addressed message creates the identity after the warning.
// «Para» then follows the contact renamed, given a new code and removed. And a message addressed to
// this PC says who sent it, whose code «Guardar como contacto» saves.
//
// Each test keeps its contacts in a file of its own (`ui-test-….json`, in the temporary folder) and
// its identity in an item of its own (`ui-test-…`), never the person's, and has the app remove both
// when it ends. The system's panels cannot be driven: the cover and the image are given to the file
// inputs that «Escolher imagem…» opens.
import { test } from "node:test";
import assert from "node:assert/strict";
import { Driver, eventually, webCode, webImage, type Session } from "../support/webdriver.ts";

const noSecretService = process.env.HIDE_E2E_NO_SECRET_SERVICE === "1";

const CONTACT = "Destinatário de ensaio";
const RENAMED = "Destinatária de ensaio";
const MESSAGE = "Só para ti — ação, coração";
const SENDER = "Remetente de ensaio";

/** What the window shows of Ocultar, Extrair, Contactos and the dialog open over them. */
interface Shown {
  section: string;
  ocultar: {
    recipient: { value: string; name: string; options: string[]; enabled: boolean };
    note: string;
    space: string;
    canHide: boolean;
    result: string | null;
    newMessage: boolean;
  };
  extrair: {
    status: string[];
    message: string | null;
    sender: string | null;
    verified: boolean;
    saveSender: boolean;
  };
  contactos: {
    list: { name: string; verified: boolean }[];
    chosen: { name: string; code: string; number: string | null } | null;
    myLink: string | null;
  };
  dialog: {
    id: string;
    texts: string[];
    adding: { code: string; problem: string | null; nameEnabled: boolean; canSave: boolean } | null;
  } | null;
}

const SHOWN = `
  const id = (name) => document.getElementById(name);
  const visible = (name) => !id(name).hidden && !id(name).closest("[hidden]");
  const text = (name) => (visible(name) ? id(name).textContent : null);
  const select = id("ocultar-para");
  const dialog = document.querySelector("dialog[open]");
  const form = dialog && dialog.querySelector("#adicionar-contacto-formulario:not([hidden])");
  return {
    section: document.querySelector("[role=tab][aria-selected=true]").id,
    ocultar: {
      recipient: {
        value: select.value,
        name: select.selectedOptions[0] ? select.selectedOptions[0].textContent : "",
        options: [...select.options].map((option) => option.textContent),
        enabled: !select.disabled,
      },
      note: id("ocultar-nota-do-destinatario").textContent,
      space: id("ocultar-espaco").textContent,
      canHide: !id("ocultar-mensagem").disabled,
      result: id("ocultar-resultado").hidden ? null : id("ocultar-resultado").querySelector("h2").textContent,
      newMessage: !id("resultado-nova").hidden,
    },
    extrair: {
      status: [...document.querySelectorAll("#extrair-estado p")].map((p) => p.textContent),
      message: id("extrair-resultado").hidden ? null : id("mensagem-extraida").value,
      sender: text("extrair-remetente") === null ? null : id("remetente").textContent,
      verified: visible("extrair-remetente") && !id("remetente-verificado").hidden,
      saveSender: visible("extrair-remetente") && !id("guardar-remetente").hidden,
    },
    contactos: {
      list: [...document.querySelectorAll("#lista-de-contactos button")].map((row) => ({
        name: row.querySelector(".nome").textContent,
        verified: row.querySelector(".verificado") !== null,
      })),
      chosen: visible("contacto-escolhido")
        ? {
            name: id("nome-do-contacto-escolhido").textContent,
            code: id("codigo-do-contacto-escolhido").textContent,
            number: text("numero-da-verificacao"),
          }
        : null,
      myLink: visible("meu-codigo") ? id("ligacao-do-meu-codigo").textContent : null,
    },
    dialog: dialog
      ? {
          id: dialog.id,
          texts: [...dialog.querySelectorAll("h2, h3, p")].filter((p) => !p.hidden).map((p) => p.textContent),
          adding: form
            ? {
                code: id("codigo-do-contacto").value,
                problem: text("problema-do-codigo"),
                nameEnabled: !id("nome-do-contacto").disabled,
                canSave: !id("guardar-contacto").disabled,
              }
            : null,
        }
      : null,
  };`;

const shown = (session: Session) => session.execute<Shown>(SHOWN);

/** A name for a test's own item or file that no other test, nor an earlier run, has used. */
const testName = (what: string) => `ui-test-${what}-${process.pid}-${Date.now()}`;

/** The app with `environment`, in Portuguese, until `done` is over. */
async function withApp(environment: Record<string, string>, done: (session: Session) => Promise<void>) {
  const driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: "pt-PT", ...environment });
  try {
    const session = await driver.launch();
    try {
      await done(session);
    } finally {
      await session.close();
    }
  } finally {
    await driver.stop();
  }
}

/** The app started once more with `environment`, removing the test's identity and contacts. */
async function forget(environment: Record<string, string>) {
  await withApp({ ...environment, HIDE_UI_TEST_FORGET_IDENTITY: "1", HIDE_UI_TEST_FORGET_CONTACTS: "1" }, async () => {});
}

/** The contact named `name`, chosen in the list of Contactos. */
async function chooseContact(session: Session, name: string): Promise<Shown> {
  await session.click("#separador-contactos");
  const rows = (await eventually(() => shown(session), (s) => s.contactos.list.some((row) => row.name === name)))
    .contactos.list.map((row) => row.name);
  await session.click(`#lista-de-contactos li:nth-child(${rows.indexOf(name) + 1}) button`);
  return eventually(() => shown(session), (s) => s.contactos.chosen?.name === name && s.contactos.chosen.number !== null);
}

const ANYONE = "Qualquer pessoa com a imagem consegue extrair uma mensagem aberta.";

test("a message is addressed to a contact added from Ocultar", { skip: noSecretService }, async () => {
  const environment = { HIDE_UI_TEST_IDENTITY: testName("identidade"), HIDE_UI_TEST_CONTACTS: testName("contactos") };
  try {
    await withApp(environment, async (session) => {
      // 640 × 480 px: 578 bytes for an open message, 320 for an addressed one, as the web counts.
      await session.click("#separador-ocultar");
      await session.type("#ocultar-ficheiro", webImage("sem-mensagem.png"));
      let window = await eventually(
        () => shown(session),
        (s) => s.ocultar.space === "Escreva a mensagem a ocultar. Cabem 578 bytes nesta imagem.",
      );
      assert.equal(window.ocultar.recipient.name, "Qualquer pessoa");
      assert.deepEqual(window.ocultar.recipient.options, ["Qualquer pessoa"], "no contacts yet");
      assert.equal(window.ocultar.note, ANYONE);

      // «Adicionar contacto…» opens over Ocultar; the image chosen is still there afterwards.
      await session.click("#ocultar-adicionar-contacto");
      window = await eventually(() => shown(session), (s) => s.dialog?.adding != null);
      assert.equal(window.dialog!.id, "dialogo-adicionar-contacto");
      assert.equal(window.section, "separador-ocultar", "Ocultar is not left");
      await session.type("#codigo-do-contacto", webCode("destinatario"));
      await eventually(() => shown(session), (s) => s.dialog?.adding?.nameEnabled === true);
      await session.type("#nome-do-contacto", CONTACT);
      await eventually(() => shown(session), (s) => s.dialog?.adding?.canSave === true);
      await session.click("#guardar-contacto");

      // The new contact is the recipient, the space shrinks, and the sender is warned.
      window = await eventually(
        () => shown(session),
        (s) => s.dialog === null && s.ocultar.recipient.name === CONTACT,
      );
      assert.equal(window.ocultar.recipient.value, webCode("destinatario"));
      assert.ok(window.ocultar.note.startsWith(`Só ${CONTACT} consegue extrair`), window.ocultar.note);
      assert.ok(window.ocultar.note.includes("também não a vai conseguir reler"), window.ocultar.note);
      window = await eventually(
        () => shown(session),
        (s) => s.ocultar.space === "Escreva a mensagem a ocultar. Cabem 320 bytes nesta imagem.",
      );

      // The first addressed message creates the sender's identity, after the warning.
      await session.type("#mensagem-a-ocultar", MESSAGE);
      await eventually(() => shown(session), (s) => s.ocultar.canHide);
      await session.click("#ocultar-mensagem");
      window = await eventually(() => shown(session), (s) => s.dialog?.id === "dialogo-criar-identidade");
      assert.equal(window.dialog!.texts[0], "Criar a sua identidade?");
      assert.ok(
        window.dialog!.texts.some((text) => text.includes("pertence a este PC")),
        JSON.stringify(window.dialog!.texts),
      );
      await session.click("#dialogo-criar-identidade button[value=confirmar]");
      window = await eventually(() => shown(session), (s) => s.ocultar.result !== null, 60);
      assert.equal(window.ocultar.result, "Mensagem oculta");

      // Not even the sender extracts it again.
      await session.click("#resultado-copiar");
      await eventually(() => shown(session), (s) => s.ocultar.newMessage);
      await session.click("#separador-extrair");
      await session.execute(
        `document.dispatchEvent(new KeyboardEvent("keydown", { key: "v", code: "KeyV", ctrlKey: true, bubbles: true }));`,
      );
      window = await eventually(
        () => shown(session),
        (s) => s.extrair.status[0]?.startsWith("Esta mensagem não é para si") === true,
      );
      assert.equal(window.extrair.message, null, "no content may be shown");
      assert.equal(window.extrair.sender, null, "nobody is named");

      // The image left the app, so «Fechar» starts Ocultar again, for anyone; the contact is in
      // «Para» to be chosen.
      await session.click("#separador-ocultar");
      await session.click("#resultado-fechar");
      window = await eventually(() => shown(session), (s) => s.ocultar.result === null);
      assert.equal(window.ocultar.recipient.name, "Qualquer pessoa");
      assert.deepEqual(window.ocultar.recipient.options, ["Qualquer pessoa", CONTACT]);
      await session.click("#ocultar-para option:nth-child(2)");
      window = await eventually(() => shown(session), (s) => s.ocultar.note.startsWith("Só "));
      assert.equal(window.ocultar.recipient.name, CONTACT);

      // Contactos shows the identity created, and the contact saved from Ocultar.
      window = await chooseContact(session, CONTACT);
      assert.ok(window.contactos.myLink?.startsWith("https://app.hideapp.uk/#contacto=npub1"), "no identity was created");

      // «Para» follows the contact renamed…
      await session.click("#mudar-o-nome");
      await eventually(() => shown(session), (s) => s.dialog?.id === "dialogo-mudar-o-nome");
      await session.clear("#novo-nome");
      await session.type("#novo-nome", RENAMED);
      await session.click("#dialogo-mudar-o-nome button[value=confirmar]");
      await eventually(() => shown(session), (s) => s.dialog === null && s.contactos.chosen?.name === RENAMED);
      await session.click("#separador-ocultar");
      window = await eventually(() => shown(session), (s) => s.ocultar.recipient.name === RENAMED);
      assert.ok(window.ocultar.note.startsWith(`Só ${RENAMED} consegue extrair`), "«Para» did not follow the new name");

      // …given a new code…
      await chooseContact(session, RENAMED);
      await session.click("#substituir-codigo");
      await eventually(() => shown(session), (s) => s.dialog?.id === "dialogo-substituir-codigo");
      await session.type("#novo-codigo", webCode("terceira"));
      await session.click("#dialogo-substituir-codigo button[value=confirmar]");
      await eventually(() => shown(session), (s) => s.dialog === null && s.contactos.chosen?.code === webCode("terceira"));
      await session.click("#separador-ocultar");
      window = await eventually(() => shown(session), (s) => s.ocultar.recipient.value === webCode("terceira"));
      assert.equal(window.ocultar.recipient.name, RENAMED, "«Para» did not follow the new code");

      // …and goes back to «Qualquer pessoa» once it is removed.
      await chooseContact(session, RENAMED);
      await session.click("#apagar-contacto");
      await eventually(() => shown(session), (s) => s.dialog?.id === "dialogo-apagar-contacto");
      await session.click("#dialogo-apagar-contacto button[value=confirmar]");
      await eventually(() => shown(session), (s) => s.dialog === null && s.contactos.list.length === 0);
      await session.click("#separador-ocultar");
      window = await eventually(() => shown(session), (s) => s.ocultar.recipient.value === "");
      assert.equal(window.ocultar.recipient.name, "Qualquer pessoa", "«Para» kept a contact removed");
      assert.deepEqual(window.ocultar.recipient.options, ["Qualquer pessoa"]);
      assert.equal(window.ocultar.note, ANYONE);
    });
  } finally {
    // The app removes the test's file and item as it starts; then there is nothing again.
    await forget(environment);
  }
});

test(
  "a message addressed to this PC says who sent it, and the sender can be saved",
  { skip: noSecretService },
  async () => {
    // A debug build keeps the test's item with the key of the web's test recipient.
    const environment = {
      HIDE_UI_TEST_IDENTITY: testName("destinatario"),
      HIDE_UI_TEST_CONTACTS: testName("contactos"),
    };
    try {
      await withApp(
        {
          ...environment,
          HIDE_UI_TEST_FORGET_IDENTITY: "1",
          HIDE_UI_TEST_IDENTITY_KEY: webCode("destinatario", "secretKey"),
        },
        async (session) => {
          await session.click("#separador-extrair");
          await session.type("#extrair-ficheiro", webImage("destinada.png"));
          let window = await eventually(
            () => shown(session),
            (s) => s.extrair.message !== null && s.extrair.sender !== null,
          );
          assert.equal(window.extrair.message, "Só para ti — ação, coração 🌿\nsegunda linha");
          assert.equal(window.extrair.sender, "Remetente desconhecido");
          assert.equal(window.extrair.saveSender, true);
          assert.equal(window.extrair.verified, false);

          // «Guardar como contacto» comes with the sender's code, already accepted: only the name
          // is asked for.
          await session.click("#guardar-remetente");
          window = await eventually(() => shown(session), (s) => s.dialog?.adding?.nameEnabled === true);
          assert.equal(window.dialog!.id, "dialogo-adicionar-contacto");
          assert.equal(window.dialog!.adding!.code, webCode("remetente"));
          assert.equal(window.section, "separador-extrair", "Extrair is not left");
          await session.type("#nome-do-contacto", SENDER);
          await eventually(() => shown(session), (s) => s.dialog?.adding?.canSave === true);
          await session.click("#guardar-contacto");
          window = await eventually(
            () => shown(session),
            (s) => s.dialog === null && s.extrair.sender === `De ${SENDER}`,
          );
          assert.equal(window.extrair.saveSender, false, "the sender is saved");
          assert.equal(window.extrair.verified, false, "a contact not verified has no mark");
          assert.equal(window.extrair.message, "Só para ti — ação, coração 🌿\nsegunda linha");

          // Verified in Contactos, the sender carries the mark in Extrair.
          await chooseContact(session, SENDER);
          await session.click("#contacto-verificado");
          await eventually(() => shown(session), (s) => s.contactos.list[0]?.verified === true);
          await session.click("#separador-extrair");
          window = await eventually(() => shown(session), (s) => s.extrair.verified);
          assert.equal(window.extrair.sender, `De ${SENDER}`);
        },
      );
    } finally {
      await forget(environment);
    }
  },
);
