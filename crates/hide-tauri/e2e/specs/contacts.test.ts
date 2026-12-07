// Contactos from the outside, as ContactsUITests and QRCodeUITests do on the Mac: a code the HIDE web
// generated is saved, refused when repeated, invalid or one's own before a name is asked for, kept
// after the app is closed, verified, given a new code, renamed and removed; and the QR of a code is
// read in an image.
//
// The test keeps its contacts in a file of its own (`ui-test-….json`, in the temporary folder) and
// its identity in an item of its own (`ui-test-…`), never the person's, and has the app remove both
// when it ends. The system's panels cannot be driven: the image is given to the file input that
// «Ler QR de uma imagem…» opens. Pasting and dropping an image are checked by hand.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import {
  Driver,
  eventually,
  testContactsFolder,
  webCode,
  webImage,
  type Session,
} from "../support/webdriver.ts";
import { testFolder } from "../support/images.ts";

const noSecretService = process.env.HIDE_E2E_NO_SECRET_SERVICE === "1";

const NAME = "Rui de ensaio";
const NEW_NAME = "Rui Costa de ensaio";

/** What Contactos shows: the list, «Adicionar contacto», the contact chosen and the dialogs. */
interface Shown {
  section: string;
  list: { name: string; verified: boolean; chosen: boolean }[];
  note: string | null;
  adding: {
    code: string;
    problem: string | null;
    hint: string | null;
    nameEnabled: boolean;
    canSave: boolean;
  } | null;
  chosen: {
    name: string;
    code: string;
    number: string | null;
    verified: boolean | null;
    compare: string | null;
    needsIdentity: string[] | null;
    failure: string | null;
  } | null;
  dialog: { id: string; texts: string[]; field: string | null } | null;
  myLink: string | null;
}

const SHOWN = `
  const id = (name) => document.getElementById(name);
  const visible = (name) => !id(name).hidden && !id(name).closest("[hidden]");
  const text = (name) => (visible(name) ? id(name).textContent : null);
  const dialog = document.querySelector("dialog[open]");
  return {
    section: document.querySelector("[role=tab][aria-selected=true]").id,
    list: [...document.querySelectorAll("#lista-de-contactos button")].map((row) => ({
      name: row.querySelector(".nome").textContent,
      verified: row.querySelector(".verificado") !== null,
      chosen: row.getAttribute("aria-current") === "true",
    })),
    note: text("nota-dos-contactos"),
    adding: visible("adicionar-contacto-formulario")
      ? {
          code: id("codigo-do-contacto").value,
          problem: text("problema-do-codigo"),
          hint: text("dica-do-codigo"),
          nameEnabled: !id("nome-do-contacto").disabled,
          canSave: !id("guardar-contacto").disabled,
        }
      : null,
    chosen: visible("contacto-escolhido")
      ? {
          name: id("nome-do-contacto-escolhido").textContent,
          code: id("codigo-do-contacto-escolhido").textContent,
          number: text("numero-da-verificacao"),
          verified: visible("verificacao") ? id("contacto-verificado").checked : null,
          compare: text("comparar-o-numero"),
          needsIdentity: visible("verificacao-sem-identidade")
            ? [...id("verificacao-sem-identidade").querySelectorAll("p")].map((p) => p.textContent)
            : null,
          failure: text("falha-do-contacto"),
        }
      : null,
    dialog: dialog
      ? {
          id: dialog.id,
          texts: [...dialog.querySelectorAll("h2, p")].map((p) => p.textContent),
          field: dialog.querySelector("input") ? dialog.querySelector("input").value : null,
        }
      : null,
    myLink: visible("meu-codigo") ? id("ligacao-do-meu-codigo").textContent : null,
  };`;

const shown = (session: Session) => session.execute<Shown>(SHOWN);

let files: ReturnType<typeof testFolder>;

before(() => {
  files = testFolder();
});

after(() => files?.remove());

/** The app with the test's identity and contacts, in Portuguese, until `done` is over. */
async function withApp(environment: Record<string, string>, done: (session: Session) => Promise<void>) {
  const driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: "pt-PT", ...environment });
  try {
    const session = await driver.launch();
    try {
      await session.click("#separador-contactos");
      await eventually(() => shown(session), (s) => s.note !== null || s.list.length > 0);
      await done(session);
    } finally {
      await session.close();
    }
  } finally {
    await driver.stop();
  }
}

/** «Adicionar contacto» with `code` typed into the code and the field left, as a person does. */
async function startAdding(session: Session, code: string): Promise<Shown> {
  await session.click("#adicionar-contacto");
  await eventually(() => shown(session), (s) => s.adding !== null && s.adding.code === "");
  await session.type("#codigo-do-contacto", code + "");
  return eventually(
    () => shown(session),
    (s) => s.adding !== null && s.adding.code === code && (s.adding.problem !== null || s.adding.nameEnabled),
  );
}

/** The contact named `name`, chosen in the list. */
async function choose(session: Session, name: string): Promise<Shown> {
  const rows = (await shown(session)).list.map((row) => row.name);
  const at = rows.indexOf(name);
  assert.ok(at >= 0, `${name} is not in the list: ${JSON.stringify(rows)}`);
  await session.click(`#lista-de-contactos li:nth-child(${at + 1}) button`);
  // Once the app has said whether there is a verification number, which asks the vault.
  return eventually(
    () => shown(session),
    (s) => s.chosen?.name === name && (s.chosen.number !== null || s.chosen.needsIdentity !== null),
  );
}

/** A name for a test's own item or file that no other test, nor an earlier run, has used. */
const testName = (what: string) => `ui-test-${what}-${process.pid}-${Date.now()}`;

test("a contact is saved, kept, verified, given a new code, renamed and removed", { skip: noSecretService }, async () => {
  const environment = { HIDE_UI_TEST_IDENTITY: testName("identidade"), HIDE_UI_TEST_CONTACTS: testName("contactos") };
  const file = path.join(testContactsFolder, `${environment.HIDE_UI_TEST_CONTACTS}.json`);
  const code = webCode("terceira");
  try {
    await withApp(environment, async (session) => {
      const empty = await shown(session);
      assert.deepEqual(empty.list, [], "the test begins with no contacts");
      assert.equal(empty.note, "Guarde o código de uma pessoa para lhe poder destinar mensagens.");

      // Saved from the whole link, as it arrives from the HIDE web. The name is asked for once
      // the code is accepted.
      let adding = await startAdding(session, `https://app.hideapp.uk/#contacto=${code}`);
      assert.equal(adding.adding!.problem, null);
      assert.equal(adding.adding!.nameEnabled, true, "the name is asked for once the code is accepted");
      assert.equal(adding.adding!.canSave, false, "no contact without a name");
      await session.type("#nome-do-contacto", `  ${NAME}  `);
      await eventually(() => shown(session), (s) => s.adding?.canSave === true);
      await session.click("#guardar-contacto");
      const saved = await eventually(() => shown(session), (s) => s.list.length === 1);
      assert.deepEqual(saved.list, [{ name: NAME, verified: false, chosen: true }], "the spaces go");
      assert.equal(saved.adding, null);
      assert.equal(saved.chosen!.code, code);
      // The file is the test's own, in the temporary folder, in the format of the other HIDE.
      assert.deepEqual(
        JSON.parse(readFileSync(file, "utf8")).map((c: { name: string; verified: boolean }) => [c.name, c.verified]),
        [[NAME, false]],
      );

      // The same code again is refused before the name, and says under which name it is.
      adding = await startAdding(session, code.toUpperCase());
      assert.equal(adding.adding!.problem, `Este código já está guardado como «${NAME}».`);
      assert.equal(adding.adding!.nameEnabled, false, "no name is asked for a code that cannot be saved");
      await session.click("#cancelar-contacto");

      adding = await startAdding(session, "npub1nada");
      assert.equal(adding.adding!.problem, "Este código não é válido. Peça à pessoa que o partilhe de novo.");
      assert.equal(adding.adding!.nameEnabled, false);
      await session.click("#cancelar-contacto");
      const cancelled = await eventually(() => shown(session), (s) => s.adding === null);
      assert.deepEqual(cancelled.list.map((row) => row.name), [NAME], "Cancelar saves nothing");
    });

    // Still there after the app is closed.
    await withApp(environment, async (session) => {
      let window = await choose(session, NAME);
      assert.equal(window.chosen!.code, code, "the contact's code is shown");

      // The verification needs an identity; without one it offers to create it, with the warning.
      assert.equal(window.chosen!.number, null, "no number without an identity");
      assert.ok(
        window.chosen!.needsIdentity?.some((text) => text.includes("por isso precisa de uma identidade")),
        JSON.stringify(window.chosen!.needsIdentity),
      );
      await session.click("#criar-identidade-para-verificar");
      window = await eventually(() => shown(session), (s) => s.chosen?.number != null && s.myLink !== null);
      assert.match(window.chosen!.number!, /^\d{5}( \d{5}){5}$/);
      assert.equal(window.chosen!.verified, false);
      assert.equal(
        window.chosen!.compare,
        `Compare este número com o que ${NAME} vê, em pessoa ou por chamada. Só é igual nos dois dispositivos quando os códigos que trocaram são os verdadeiros. É opcional.`,
      );

      // One's own code is refused too, now that there is one.
      const adding = await startAdding(session, window.myLink!);
      assert.equal(adding.adding!.problem, "Este é o seu próprio código.");
      await session.click("#cancelar-contacto");

      window = await choose(session, NAME);
      await session.click("#contacto-verificado");
      window = await eventually(() => shown(session), (s) => s.list[0]?.verified === true);
      assert.equal(window.chosen!.verified, true);

      // A new code keeps the name and takes the verification away.
      const newCode = webCode("remetente");
      await session.click("#substituir-codigo");
      await eventually(() => shown(session), (s) => s.dialog?.id === "dialogo-substituir-codigo");
      await session.type("#novo-codigo", newCode);
      await session.click("#dialogo-substituir-codigo button[value=confirmar]");
      window = await eventually(
        () => shown(session),
        (s) => s.dialog === null && s.chosen?.code === newCode && s.chosen.number !== null,
      );
      assert.equal(window.chosen!.name, NAME);
      assert.equal(window.chosen!.verified, false, "the verification must be repeated");
      assert.deepEqual(window.list, [{ name: NAME, verified: false, chosen: true }]);
      await session.click("#contacto-verificado");
      await eventually(() => shown(session), (s) => s.list[0]?.verified === true);

      // Renamed: the list carries the new name and the mark, and it is still verified.
      await session.click("#mudar-o-nome");
      window = await eventually(() => shown(session), (s) => s.dialog?.id === "dialogo-mudar-o-nome");
      assert.equal(window.dialog!.field, NAME);
      await session.clear("#novo-nome");
      await session.type("#novo-nome", NEW_NAME);
      await session.click("#dialogo-mudar-o-nome button[value=confirmar]");
      window = await eventually(() => shown(session), (s) => s.dialog === null && s.chosen?.name === NEW_NAME);
      assert.deepEqual(window.list, [{ name: NEW_NAME, verified: true, chosen: true }]);
      assert.equal(window.chosen!.verified, true);

      // Removed only once confirmed.
      await session.click("#apagar-contacto");
      window = await eventually(() => shown(session), (s) => s.dialog?.id === "dialogo-apagar-contacto");
      assert.equal(window.dialog!.texts[0], "Apagar este contacto?");
      await session.click("#dialogo-apagar-contacto button[value=cancelar]");
      window = await eventually(() => shown(session), (s) => s.dialog === null);
      assert.deepEqual(window.list.map((row) => row.name), [NEW_NAME], "Cancelar keeps the contact");
      await session.click("#apagar-contacto");
      await eventually(() => shown(session), (s) => s.dialog?.id === "dialogo-apagar-contacto");
      await session.click("#dialogo-apagar-contacto button[value=confirmar]");
      window = await eventually(() => shown(session), (s) => s.dialog === null && s.list.length === 0);
      assert.equal(window.chosen, null, "a removed contact shows nothing");
    });

    await withApp(environment, async (session) => {
      assert.deepEqual((await shown(session)).list, [], "a removed contact no longer exists");
    });
  } finally {
    // The app removes the test's file and item as it starts; then there is nothing again.
    const forget = { HIDE_UI_TEST_FORGET_IDENTITY: "1", HIDE_UI_TEST_FORGET_CONTACTS: "1" };
    await withApp({ ...environment, ...forget }, async (session) => {
      assert.deepEqual((await shown(session)).list, []);
    });
    assert.equal(existsSync(file), false, "the test's contacts were not removed");
  }
});

/** The PNG of the QR of `text`, as «O meu código» draws one, in the test's folder. */
async function qrImage(session: Session, text: string, name: string): Promise<string> {
  // The app's own command draws it: the test has no QR library of its own.
  const base64 = await session.executeAsync<string>(
    `const done = arguments[arguments.length - 1];
     window.__TAURI_INTERNALS__.invoke("qr", { text: arguments[0] }).then(
       (png) => {
         let binary = "";
         for (const byte of new Uint8Array(png)) binary += String.fromCharCode(byte);
         done(btoa(binary));
       },
       (error) => done("ERROR " + String(error)),
     );`,
    text,
  );
  assert.ok(!base64.startsWith("ERROR"), base64);
  const file = path.join(files.folder, name);
  writeFileSync(file, Buffer.from(base64, "base64"));
  return file;
}

test("the QR of a code is read in an image", async () => {
  const environment = { HIDE_UI_TEST_CONTACTS: testName("qr") };
  // The example code of NIP-19.
  const link = "https://app.hideapp.uk/#contacto=npub10elfcs4fr0l0r8af98jlmgdh9c8tcxjvz9qkw038js35mp4dma8qzvjptg";
  try {
    await withApp(environment, async (session) => {
      const withCode = await qrImage(session, link, "qr-com-codigo.png");
      const withoutCode = await qrImage(session, "https://www.hideapp.uk/", "qr-sem-codigo.png");
      await session.click("#adicionar-contacto");
      await eventually(() => shown(session), (s) => s.adding !== null);

      // An image with no QR, and a QR with no code, are explained, and no code comes from them.
      await session.type("#qr-ficheiro", webImage("sem-mensagem.png"));
      let window = await eventually(() => shown(session), (s) => s.adding?.problem != null);
      assert.equal(window.adding!.problem, "Não foi encontrado nenhum QR nesta imagem.");
      await session.type("#qr-ficheiro", withoutCode);
      window = await eventually(() => shown(session), (s) => s.adding?.problem?.startsWith("Este QR") === true);
      assert.equal(
        window.adding!.problem,
        "Este QR não tem um código HIDE. Use o QR de «O meu código», na app ou na HIDE web.",
      );
      assert.equal(window.adding!.code, "");
      assert.equal(window.adding!.nameEnabled, false);

      // A QR with a code: the code goes in, and only the name is asked for.
      await session.type("#qr-ficheiro", withCode);
      window = await eventually(() => shown(session), (s) => s.adding?.code === link && s.adding.nameEnabled);
      assert.equal(window.adding!.problem, null);
      await session.type("#nome-do-contacto", "Contacto do QR");
      await eventually(() => shown(session), (s) => s.adding?.canSave === true);
      await session.click("#guardar-contacto");
      await eventually(() => shown(session), (s) => s.list.length === 1 && s.adding === null);

      // The same QR again is refused with the name it was saved under.
      await session.click("#adicionar-contacto");
      await eventually(() => shown(session), (s) => s.adding !== null && s.adding.code === "");
      await session.type("#qr-ficheiro", withCode);
      window = await eventually(() => shown(session), (s) => s.adding?.problem != null);
      assert.equal(window.adding!.code, link);
      assert.equal(window.adding!.problem, "Este código já está guardado como «Contacto do QR».");
      assert.equal(window.adding!.nameEnabled, false);
    });
  } finally {
    await withApp({ ...environment, HIDE_UI_TEST_FORGET_CONTACTS: "1" }, async () => {});
  }
});
