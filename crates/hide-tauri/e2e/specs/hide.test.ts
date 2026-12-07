// Ocultar from the outside, as HideUITests does on the Mac: a photo chosen from a file, a message
// typed in, and the result, which only appears once the image written was checked. Then
// «Guardar…», «Copiar», and what closing the result does before and after the image has left the
// app. The system's panels cannot be driven: the photo is given to the file input that «Escolher
// imagem…» and Ctrl+O open, and «Guardar…» saves where HIDE_UI_TEST_SAVE_FOLDER says, with the
// name the panel would propose. Dragging out of the window is checked by hand (docs/release-pc.md).
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { Driver, eventually, type Session } from "../support/webdriver.ts";
import { heic, photo, testFolder } from "../support/images.ts";

const MESSAGE = "Olá do PC — ação, coração";
const BYTES = Buffer.byteLength(MESSAGE, "utf8");

/** What Ocultar shows. */
interface Shown {
  section: string;
  coverStatus: string[];
  cover: { alt: string } | null;
  size: string | null;
  reduced: string | null;
  message: string;
  editable: boolean;
  space: string;
  canHide: boolean;
  hiding: boolean;
  failure: string | null;
  result: {
    title: string;
    size: string;
    image: { alt: string } | null;
    newMessage: boolean;
    saveFailed: boolean;
  } | null;
}

const SHOWN = `
  const id = (name) => document.getElementById(name);
  const shown = (name) => (id(name).hidden ? null : id(name).textContent);
  const image = (name) => (id(name).hidden || !id(name).complete || !id(name).naturalWidth ? null : { alt: id(name).alt });
  const result = id("ocultar-resultado");
  return {
    section: document.querySelector("[role=tab][aria-selected=true]").id,
    coverStatus: [...document.querySelectorAll("#ocultar-estado-da-capa p")].map((p) => p.textContent),
    cover: image("ocultar-capa"),
    size: shown("ocultar-dimensao"),
    reduced: shown("ocultar-reduzida"),
    message: id("mensagem-a-ocultar").value,
    editable: !id("mensagem-a-ocultar").readOnly && !id("ocultar-edicao").hidden,
    space: id("ocultar-espaco").textContent,
    canHide: !id("ocultar-mensagem").disabled,
    hiding: !id("ocultar-progresso").hidden,
    failure: shown("ocultar-falha"),
    result: result.hidden
      ? null
      : {
          title: result.querySelector("h2").textContent,
          size: id("resultado-dimensao").textContent,
          image: image("resultado-imagem"),
          newMessage: !id("resultado-nova").hidden,
          saveFailed: !id("resultado-falha").hidden,
        },
  };`;

const shown = (session: Session) => session.execute<Shown>(SHOWN);

/** Ocultar as the app opens: no cover, no message, no result. */
async function assertEmpty(session: Session) {
  const window = await eventually(() => shown(session), (s) => s.result === null && s.cover === null);
  assert.deepEqual(window.coverStatus, ["Escolha a imagem que vai levar a mensagem."]);
  assert.equal(window.message, "", "the message is still there");
  assert.equal(window.size, null);
  assert.equal(window.space, "Escolha uma imagem de cobertura para ver o espaço disponível.");
  assert.equal(window.canHide, false);
}

let driver: Driver;
let files: ReturnType<typeof testFolder>;
let saved: string;

before(async () => {
  files = testFolder();
  saved = path.join(files.folder, "guardadas");
  driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: "pt-PT", HIDE_UI_TEST_SAVE_FOLDER: saved });
});

after(async () => {
  await driver?.stop();
  files?.remove();
});

/** The app, until `done` is over. */
async function running(done: (session: Session) => Promise<void>) {
  const session = await driver.launch();
  try {
    await done(session);
  } finally {
    await session.close();
  }
}

/** The photo of 2000 × 1500 chosen as the cover, opened. */
async function chooseCover(session: Session) {
  await session.click("#separador-ocultar");
  await session.type("#ocultar-ficheiro", photo(files.folder, 2000, 1500));
  // The size is written before the picture has loaded: the cover is shown once both are.
  return eventually(() => shown(session), (s) => s.size !== null && s.cover !== null);
}

/** Ocultar with a cover from a file and the message, up to the result. */
async function hideAMessage(session: Session) {
  await chooseCover(session);
  await session.type("#mensagem-a-ocultar", MESSAGE);
  await eventually(() => shown(session), (s) => s.canHide);
  await session.click("#ocultar-mensagem");
  return eventually(() => shown(session), (s) => s.result !== null, 60);
}

/** «Guardar…», and the file it wrote. */
async function save(session: Session): Promise<string> {
  await session.click("#resultado-guardar");
  await eventually(() => shown(session), (s) => s.result?.newMessage === true);
  const written = readdirSync(saved);
  assert.deepEqual(written, ["imagem.png"], "the name the panel proposes");
  return path.join(saved, "imagem.png");
}

test("a message is hidden in an image chosen from a file", async () => {
  await running(async (session) => {
    await session.click("#separador-ocultar");
    await assertEmpty(session);

    // A photo larger than 1280 px is reduced, and the section says from what size.
    const opened = await chooseCover(session);
    assert.equal(opened.size, "1280 × 960 px");
    assert.equal(opened.reduced, "Reduzida de 2000 × 1500 px");
    assert.deepEqual(opened.cover, { alt: "Imagem de cobertura" });
    assert.equal(opened.canHide, false, "an empty message must not be hidden");
    assert.equal(opened.space, "Escreva a mensagem a ocultar. Cabem 2378 bytes nesta imagem.");

    await session.type("#mensagem-a-ocultar", MESSAGE);
    // Each keystroke asks the engine again: the count of the whole message is the last answer.
    const written = await eventually(
      () => shown(session),
      (s) => s.space === `${BYTES} de 2378 bytes`,
    );
    assert.equal(written.canHide, true, "bytes of UTF-8");

    await session.click("#ocultar-mensagem");
    const window = await eventually(() => shown(session), (s) => s.result !== null, 60);
    assert.equal(window.result!.title, "Mensagem oculta");
    assert.match(window.result!.size, /^1280 × 960 px\. Envie-a como fotografia/);
    await eventually(() => shown(session), (s) => s.result?.image !== null);
    assert.deepEqual((await shown(session)).result!.image, { alt: "Imagem com a mensagem oculta" });
    assert.equal(window.result!.newMessage, false, "nothing has left the app yet");
  });
});

test("a message too long for the image says by how much, and is not hidden", async () => {
  await running(async (session) => {
    await chooseCover(session);
    await session.type("#mensagem-a-ocultar", "a".repeat(2380));
    const window = await eventually(() => shown(session), (s) => s.space.startsWith("2380 de"));
    assert.equal(window.space, "2380 de 2378 bytes: a mensagem tem 2 a mais para esta imagem.");
    assert.equal(window.canHide, false);
  });
});

test("«Guardar…» writes a PNG that gives the message back, and then «Nova mensagem» starts over", async () => {
  await running(async (session) => {
    await hideAMessage(session);
    const file = await save(session);
    assert.deepEqual([...readFileSync(file).subarray(0, 8)], [137, 80, 78, 71, 13, 10, 26, 10], "a PNG");

    await session.click("#resultado-nova");
    await assertEmpty(session);

    // The file saved, opened in Extrair, gives the message as it was written.
    await session.click("#separador-extrair");
    await session.type("#extrair-ficheiro", file);
    const message = await eventually(
      () => session.execute<string | null>(`return document.getElementById("extrair-resultado").hidden ? null : document.getElementById("mensagem-extraida").value;`),
      (text) => text !== null,
    );
    assert.equal(message, MESSAGE);
  });
});

test("closing the result before it leaves keeps the message; once saved, closing starts over", async () => {
  await running(async (session) => {
    await hideAMessage(session);

    // Closed without saving: still the work in progress.
    await session.click("#resultado-fechar");
    const kept = await eventually(() => shown(session), (s) => s.result === null);
    assert.equal(kept.message, MESSAGE);
    assert.equal(kept.size, "1280 × 960 px", "the cover was dropped");
    assert.equal(kept.editable, true);

    // Hidden again and saved: now closing is a new message.
    await session.click("#ocultar-mensagem");
    await eventually(() => shown(session), (s) => s.result !== null, 60);
    const file = await save(session);
    await session.click("#resultado-fechar");
    await assertEmpty(session);
    assert.ok(existsSync(file), "what was saved stays where it was saved");
  });
});

test("«Copiar» puts the PNG on the clipboard, which Extrair then reads, and counts as it leaving", async () => {
  await running(async (session) => {
    await hideAMessage(session);
    await session.click("#resultado-copiar");
    await eventually(() => shown(session), (s) => s.result?.newMessage === true);

    await session.click("#separador-extrair");
    await session.execute(
      `document.dispatchEvent(new KeyboardEvent("keydown", { key: "v", code: "KeyV", ctrlKey: true, bubbles: true }));`,
    );
    const message = await eventually(
      () => session.execute<string | null>(`return document.getElementById("extrair-resultado").hidden ? null : document.getElementById("mensagem-extraida").value;`),
      (text) => text !== null,
    );
    assert.equal(message, MESSAGE);
  });
});

test("a HEIC photo is refused with the explanation that it has to be converted", async () => {
  await running(async (session) => {
    await session.click("#separador-ocultar");
    await session.type("#ocultar-ficheiro", heic(files.folder));
    const window = await eventually(
      () => shown(session),
      (s) => s.coverStatus.length > 0 && !s.coverStatus[0]!.startsWith("Escolha") && !s.coverStatus[0]!.startsWith("A abrir"),
    );
    assert.deepEqual(window.coverStatus, [
      "Esta imagem é HEIC, um formato que a HIDE não abre neste computador. Converta-a para JPEG ou PNG e escolha-a de novo.",
    ]);
    assert.equal(window.size, null);
    assert.equal(window.canHide, false);
  });
});
