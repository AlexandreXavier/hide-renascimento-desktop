// The identity from the outside, as IdentityUITests does on the Mac: created once in «O meu
// código», in the system's real vault (the Credential Manager, or a test Secret Service on Linux),
// shown as the link to the HIDE web and as its QR, and still the same after the app is closed and
// opened again.
//
// The test keeps its identity in an item of its own (`ui-test-…`), never the person's, and has the
// app remove it when it ends. On a Linux with no Secret Service (HIDE_E2E_NO_SECRET_SERVICE=1, on a
// bus where nobody offers one), «O meu código» says why there is no identity, and Extrair still
// reads open messages.
import { test } from "node:test";
import assert from "node:assert/strict";
import { Driver, eventually, webCode, webImage, type Session } from "../support/webdriver.ts";

const noSecretService = process.env.HIDE_E2E_NO_SECRET_SERVICE === "1";

/** What «O meu código» shows. */
interface Shown {
  section: string;
  create: string | null;
  texts: string[];
  note: string[];
  noVault: string[] | null;
  link: string | null;
  qr: { width: number; alt: string } | null;
  copy: string;
}

const SHOWN = `
  const visible = (id) => !document.getElementById(id).hidden;
  const texts = (id) => [...document.querySelectorAll("#" + id + " p")].map((p) => p.textContent);
  const qr = document.getElementById("qr-do-meu-codigo");
  return {
    section: document.querySelector("[role=tab][aria-selected=true]").id,
    create: visible("sem-identidade") ? document.getElementById("criar-identidade").textContent : null,
    texts: visible("sem-identidade") ? texts("sem-identidade") : [],
    note: texts("nota-da-identidade"),
    noVault: visible("sem-cofre") ? texts("sem-cofre") : null,
    link: visible("meu-codigo") ? document.getElementById("ligacao-do-meu-codigo").textContent : null,
    qr: visible("meu-codigo") && qr.complete && qr.naturalWidth > 0 ? { width: qr.naturalWidth, alt: qr.alt } : null,
    copy: document.getElementById("copiar-ligacao").textContent,
  };`;

const shown = (session: Session) => session.execute<Shown>(SHOWN);

/** «O meu código», once the app has asked the vault. */
async function myCode(session: Session): Promise<Shown> {
  await session.click("#separador-contactos");
  return eventually(() => shown(session), (s) => s.create !== null || s.link !== null || s.noVault !== null);
}

/** The app with the identity `identity`, in Portuguese, until `done` is over. */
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

const LINK = "https://app.hideapp.uk/#contacto=npub1";

test("the identity is created once and survives closing the app", { skip: noSecretService }, async () => {
  const identity = `ui-test-identidade-${process.pid}-${Date.now()}`;
  try {
    let created = "";
    await withApp({ HIDE_UI_TEST_IDENTITY: identity }, async (session) => {
      const before = await myCode(session);
      assert.equal(before.section, "separador-contactos");
      assert.equal(before.create, "Criar identidade", "a PC with no identity offers to create one");
      assert.ok(
        before.texts.some((text) => text.includes("pertence a este PC") && text.includes("cópia de segurança")),
        `the warning must be read before creating: ${JSON.stringify(before.texts)}`,
      );
      assert.deepEqual(before.note, ["As mensagens abertas não precisam de identidade."]);
      assert.equal(before.link, null, "no code before the identity exists");

      await session.click("#criar-identidade");
      const after = await eventually(() => shown(session), (s) => s.link !== null && s.qr !== null);
      created = after.link!;
      assert.ok(created.startsWith(LINK), created);
      assert.equal(created.length, "https://app.hideapp.uk/#contacto=".length + 63);
      assert.equal(after.create, null, "an identity that exists cannot be created again");
      assert.equal(after.qr!.alt, "O meu código em QR");
      // The link's QR at 10 pixels a module, with its quiet zone: a version of 33 modules or more.
      assert.ok(after.qr!.width >= 330 && after.qr!.width % 10 === 0, `${after.qr!.width}`);
      assert.equal(after.copy, "Copiar ligação");

      await session.click("#copiar-ligacao");
      await eventually(() => shown(session), (s) => s.copy === "Copiada");
    });

    await withApp({ HIDE_UI_TEST_IDENTITY: identity }, async (session) => {
      const reopened = await myCode(session);
      assert.equal(reopened.link, created, "the identity changed after closing the app");
      assert.equal(reopened.create, null, "an identity that exists cannot be created again");
    });
  } finally {
    // The app removes the test's item as it starts; then there is no identity again.
    await withApp({ HIDE_UI_TEST_IDENTITY: identity, HIDE_UI_TEST_FORGET_IDENTITY: "1" }, async (session) => {
      const removed = await myCode(session);
      assert.equal(removed.create, "Criar identidade", "the test's identity was not removed");
    });
  }
});

test(
  "on a Linux with no Secret Service, «O meu código» says why, and Extrair still reads open messages",
  { skip: !noSecretService },
  async () => {
    const driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: "pt-PT" });
    try {
      const session = await driver.launchWith(webImage("aberta.png"));
      try {
        const message = await eventually(
          () => session.execute<string | null>(
            `return document.getElementById("extrair-resultado").hidden ? null : document.getElementById("mensagem-extraida").value;`,
          ),
          (text) => text !== null,
        );
        assert.equal(message, "Mensagem aberta — ação, coração 🌿\nsegunda linha");

        const mine = await myCode(session);
        assert.equal(mine.create, null, "no identity can be created");
        assert.equal(mine.link, null);
        assert.deepEqual(mine.noVault, [
          "Este PC não tem um Secret Service, o cofre do Linux onde a HIDE guarda a identidade, por isso não é possível criar uma. A HIDE nunca guarda a identidade num ficheiro.",
          "Para criar uma identidade, instale o gnome-keyring, ou ligue o Secret Service do KWallet, e volte a entrar no PC. Até lá, pode ocultar e extrair mensagens abertas.",
        ]);
      } finally {
        await session.close();
      }
    } finally {
      await driver.stop();
    }
  },
);

/** What «O meu código» says on a Linux with no Secret Service, and an addressed message there. */
const NO_VAULT = [
  "Este PC não tem um Secret Service, o cofre do Linux onde a HIDE guarda a identidade, por isso não é possível criar uma. A HIDE nunca guarda a identidade num ficheiro.",
  "Para criar uma identidade, instale o gnome-keyring, ou ligue o Secret Service do KWallet, e volte a entrar no PC. Até lá, pode ocultar e extrair mensagens abertas.",
];

test(
  "on a Linux with no Secret Service, a contact's verification says why, and offers no identity",
  { skip: !noSecretService },
  async () => {
    const contacts = `ui-test-verificar-sem-cofre-${process.pid}-${Date.now()}`;
    const driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: "pt-PT", HIDE_UI_TEST_CONTACTS: contacts });
    try {
      const session = await driver.launch();
      try {
        await session.click("#separador-contactos");
        await session.click("#adicionar-contacto");
        await session.type("#codigo-do-contacto", webCode("destinatario"));
        await read<boolean>(session, `return !document.getElementById("nome-do-contacto").disabled;`, (on) => on);
        await session.type("#nome-do-contacto", "Destinatário de ensaio");
        await read<boolean>(session, `return !document.getElementById("guardar-contacto").disabled;`, (on) => on);
        await session.click("#guardar-contacto");

        // The contact saved is the one chosen: with no identity, its verification has no number.
        const verification = await read<{ texts: string[]; create: boolean } | null>(
          session,
          `const visible = (element) => !element.hidden && !element.closest("[hidden]");
           const block = document.getElementById("verificacao-sem-identidade");
           if (!visible(block)) return null;
           return {
             texts: [...block.querySelectorAll("p")].filter(visible).map((p) => p.textContent),
             create: visible(document.getElementById("criar-identidade-para-verificar")),
           };`,
          (shown) => shown !== null,
        );
        assert.deepEqual(verification, { texts: NO_VAULT, create: false });
      } finally {
        await session.close();
      }
    } finally {
      await driver.stop();
      await withApp({ HIDE_UI_TEST_CONTACTS: contacts, HIDE_UI_TEST_FORGET_CONTACTS: "1" }, async () => {});
    }
  },
);

/** What Extrair says before an image has given its answer. */
const EXTRAIR_WAITING = ["Escolha uma imagem para ver a mensagem que ela traz.", "A extrair…"];

/** Something the page answers, once `accept` takes it. */
const read = <T>(session: Session, script: string, accept: (value: T) => boolean, seconds?: number) =>
  eventually(() => session.execute<T>(script), accept, seconds);

test(
  "on a Linux with no Secret Service, an addressed message says why, hidden or extracted",
  { skip: !noSecretService },
  async () => {
    // The contacts are a file, which this Linux keeps: the test's own, removed when it ends.
    const contacts = `ui-test-sem-cofre-${process.pid}-${Date.now()}`;
    const driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: "pt-PT", HIDE_UI_TEST_CONTACTS: contacts });
    try {
      const session = await driver.launch();
      try {
        // Extrair: the message may well be for this person, but there is no identity to open it.
        await session.click("#separador-extrair");
        await session.type("#extrair-ficheiro", webImage("destinada.png"));
        const extracted = await read<string[]>(
          session,
          `return [...document.querySelectorAll("#extrair-estado p")].map((p) => p.textContent);`,
          (status) => status.length > 0 && !EXTRAIR_WAITING.includes(status[0]),
        );
        assert.deepEqual(extracted, NO_VAULT);

        // Ocultar, for a contact: nothing asks to create an identity, and the hide says why.
        await session.click("#separador-ocultar");
        await session.type("#ocultar-ficheiro", webImage("sem-mensagem.png"));
        await session.click("#ocultar-adicionar-contacto");
        await session.type("#codigo-do-contacto", webCode("destinatario"));
        await read<boolean>(session, `return !document.getElementById("nome-do-contacto").disabled;`, (on) => on);
        await session.type("#nome-do-contacto", "Destinatário de ensaio");
        await read<boolean>(session, `return !document.getElementById("guardar-contacto").disabled;`, (on) => on);
        await session.click("#guardar-contacto");
        await read<string>(
          session,
          `return document.getElementById("ocultar-espaco").textContent;`,
          (space) => space === "Escreva a mensagem a ocultar. Cabem 320 bytes nesta imagem.",
        );
        await session.type("#mensagem-a-ocultar", "Só para ti");
        await read<boolean>(session, `return !document.getElementById("ocultar-mensagem").disabled;`, (on) => on);
        await session.click("#ocultar-mensagem");
        const failure = await read<string | null>(
          session,
          `const dialog = document.querySelector("dialog[open]");
           const failure = document.getElementById("ocultar-falha");
           return dialog ? "dialog " + dialog.id : failure.hidden ? null : failure.textContent;`,
          (shown) => shown !== null,
          60,
        );
        assert.equal(failure, NO_VAULT.join(" "));
      } finally {
        await session.close();
      }
    } finally {
      await driver.stop();
      // The app removes the test's contacts as it starts.
      await withApp({ HIDE_UI_TEST_CONTACTS: contacts, HIDE_UI_TEST_FORGET_CONTACTS: "1" }, async () => {});
    }
  },
);
