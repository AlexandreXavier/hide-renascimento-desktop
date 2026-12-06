// Extrair from the outside, as ExtractUITests does on the Mac: an image written by the HIDE web is
// opened, and the window must show what the web hid, or why there is nothing. The images are the
// engine's, from this checkout. The open panel of the system cannot be driven: an image is opened
// on the command line, as «Abrir com» opens it, or given to the file input that «Escolher imagem…»
// and Ctrl+O open.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { app, Driver, eventually, testEnvironment, webImage, type Session } from "../support/webdriver.ts";

/** What the window shows: the section chosen, and Extrair's image, explanation and message. */
interface Shown {
  section: string;
  status: string[];
  message: string | null;
  image: { width: number; alt: string } | null;
  copy: string;
}

const SHOWN = `
  const image = document.getElementById("extrair-imagem");
  return {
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

/** A second launch of the app with `image` on its command line, as «Abrir com» makes it. */
async function openWith(image: string) {
  const second = spawn(app, [webImage(image)], { env: testEnvironment(), stdio: "inherit" });
  const [code] = await once(second, "exit");
  assert.equal(code, 0, "the second launch hands its command line over and exits");
}

/**
 * The app launched with `image` on its command line, until `done` is over. msedgedriver puts "--"
 * before every argument it is given for the app, so on Windows the app is launched first and the
 * image opened by a second launch, which the first takes as its own command line.
 */
async function opening(image: string, done: (session: Session) => Promise<void>) {
  const windows = process.platform === "win32";
  const session = await driver.launch(windows ? [] : [webImage(image)]);
  try {
    if (windows) await openWith(image);
    await done(session);
  } finally {
    await session.close();
  }
}

const explained = (session: Session) => eventually(() => shown(session), (s) => s.status.length > 0 && s.status[0] !== "A extrair…");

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

    await openWith("aberta.png");

    const window = await eventually(() => shown(session), (s) => s.message !== null);
    assert.equal(window.message, "Mensagem aberta — ação, coração 🌿\nsegunda linha");
    assert.equal(window.section, "separador-extrair");
    assert.equal((await session.windows()).length, 1, "one window");
  } finally {
    await session.close();
  }
});
