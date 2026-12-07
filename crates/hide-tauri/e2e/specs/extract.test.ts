// Extrair from the outside, as ExtractUITests does on the Mac: an image written by the HIDE web is
// opened, and the window must show what the web hid, or why there is nothing. The images are the
// engine's, from this checkout. The open panel of the system cannot be driven: an image is opened
// on the command line, as «Abrir com» opens it, or given to the file input that «Escolher imagem…»
// and Ctrl+O open.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { Driver, eventually, openWith, webImage, type Session } from "../support/webdriver.ts";

/** What the window shows: the section chosen, and Extrair's image, explanation and message. */
interface Shown {
  section: string;
  status: string[];
  message: string | null;
  image: { width: number; alt: string } | null;
  copy: string;
  /** «De …» or «Remetente desconhecido», when an addressed message is shown. */
  sender: string | null;
}

const SHOWN = `
  const image = document.getElementById("extrair-imagem");
  const sender = document.getElementById("extrair-remetente");
  return {
    sender: sender.hidden || sender.closest("[hidden]") ? null : document.getElementById("remetente").textContent,
    section: document.querySelector("[role=tab][aria-selected=true]").id,
    status: [...document.querySelectorAll("#extrair-estado p")].map((p) => p.textContent),
    message: document.getElementById("extrair-resultado").hidden
      ? null
      : document.getElementById("mensagem-extraida").value,
    image: image.hidden || !image.complete ? null : { width: image.naturalWidth, alt: image.alt },
    copy: document.getElementById("extrair-copiar").textContent,
  };`;

const shown = (session: Session) => session.execute<Shown>(SHOWN);

const NO_MESSAGE = "Não foi encontrada nenhuma mensagem nesta imagem.";
const OLDER_VERSION =
  "As imagens feitas pela HIDE 4.x só se abrem na versão anterior, que está em hideapp.uk/download.";

let driver: Driver;

before(async () => {
  driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: "pt-PT" });
});

after(async () => {
  await driver?.stop();
});

/** The app launched with `image` on its command line, until `done` is over. */
async function opening(image: string, done: (session: Session) => Promise<void>) {
  const session = await driver.launchWith(webImage(image));
  try {
    await done(session);
  } finally {
    await session.close();
  }
}

/** Extrair's own words before an image, and while one is read: neither explains anything. */
const WAITING = ["Escolha uma imagem para ver a mensagem que ela traz.", "A extrair…"];

/** What the window shows once it explains why an image gives no message. */
const explained = (session: Session) =>
  eventually(() => shown(session), (s) => s.status.length > 0 && !WAITING.includes(s.status[0]!));

test("an open message from the HIDE web is shown exactly, beside its image", async () => {
  await opening("aberta.png", async (session) => {
    const window = await eventually(() => shown(session), (s) => s.message !== null);
    assert.equal(window.message, "Mensagem aberta — ação, coração 🌿\nsegunda linha");
    assert.equal(window.section, "separador-extrair");
    assert.deepEqual(window.image, { width: 640, alt: "Imagem escolhida" });
    assert.equal(window.copy, "Copiar");
    assert.deepEqual(window.status, []);
  });
});

test("an image re-encoded as JPEG still gives its message", async () => {
  await opening("aberta-recomprimida.jpg", async (session) => {
    const window = await eventually(() => shown(session), (s) => s.message !== null);
    assert.equal(window.message, "Sobrevive ao JPEG — ação 🌿");
  });
});

test("an image with no message says so, and that images of HIDE 4.x open in the version before", async () => {
  await opening("sem-mensagem.png", async (session) => {
    const window = await explained(session);
    assert.deepEqual(window.status, [NO_MESSAGE, OLDER_VERSION]);
    assert.equal(window.message, null, "there is nothing to copy");
  });
});

test("a password-protected image explains where it opens", async () => {
  await opening("palavra-passe-dct-v1.png", async (session) => {
    const window = await explained(session);
    assert.deepEqual(window.status, [
      "Esta imagem está protegida por palavra-passe e só se abre na interface histórica da HIDE web.",
    ]);
    assert.equal(window.message, null);
  });
});

/**
 * Addressed to one of the web's test identities; the app here has the UI tests' identity, which is
 * none.
 */
test("a message addressed to someone else says it is not for you, and shows nothing of it", async () => {
  await opening("destinada.png", async (session) => {
    const window = await explained(session);
    assert.equal(window.status.length, 1, JSON.stringify(window.status));
    assert.ok(window.status[0]!.startsWith("Esta mensagem não é para si"), window.status[0]);
    assert.ok(window.status[0]!.includes("identidade nova"), "the lost identity must be explained");
    assert.equal(window.message, null, "no content may be shown, nor copied");
    assert.equal(window.sender, null, "nobody is named");
  });
});

test("an image chosen with «Escolher imagem…» is extracted, and a new one replaces it", async () => {
  const session = await driver.launch();
  try {
    await session.click("#separador-extrair");
    await session.type("#extrair-ficheiro", webImage("aberta.png"));
    const first = await eventually(() => shown(session), (s) => s.message !== null);
    assert.equal(first.message, "Mensagem aberta — ação, coração 🌿\nsegunda linha");

    await session.type("#extrair-ficheiro", webImage("sem-mensagem.png"));
    const second = await explained(session);
    assert.deepEqual(second.status, [NO_MESSAGE, OLDER_VERSION]);
    assert.equal(second.message, null, "the earlier message is gone");
  } finally {
    await session.close();
  }
});

test("an image opened with the app already open goes to the window there, in Extrair", async () => {
  const session = await driver.launch();
  try {
    await session.click("#separador-contactos");
    assert.equal((await shown(session)).section, "separador-contactos");

    await openWith(webImage("aberta.png"));

    const window = await eventually(() => shown(session), (s) => s.message !== null);
    assert.equal(window.message, "Mensagem aberta — ação, coração 🌿\nsegunda linha");
    assert.equal(window.section, "separador-extrair");
    assert.equal((await session.windows()).length, 1, "one window");
  } finally {
    await session.close();
  }
});
