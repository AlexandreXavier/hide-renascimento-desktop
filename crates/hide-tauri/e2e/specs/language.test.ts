// The window speaks the system's language, as LanguageUITests checks on the Mac: Portuguese, English
// or Spanish, with the texts of HIDE/Localizable.xcstrings, and English on a system in any other.
// A debug build takes the language from HIDE_UI_TEST_LANGUAGE: Windows has none for one program.
import { after, test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { Driver, eventually, webImage } from "../support/webdriver.ts";
import { photo, testFolder } from "../support/images.ts";

const catalog = JSON.parse(
  readFileSync(new URL("../../../../HIDE/Localizable.xcstrings", import.meta.url), "utf8"),
);
const translated = (key: string, language: string): string =>
  catalog.strings[key].localizations[language].stringUnit.value;

const NO_MESSAGE = "Não foi encontrada nenhuma mensagem nesta imagem.";
const OLDER_VERSION =
  "As imagens feitas pela HIDE 4.x só se abrem na versão anterior, que está em hideapp.uk/download.";

interface Shown {
  language: string;
  tabs: string[];
  status: string[];
}

/** What a system in `system` shows of an image with no message. */
async function shownIn(system: string): Promise<Shown> {
  const driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: system });
  try {
    const session = await driver.launchWith(webImage("sem-mensagem.png"));
    try {
      return await eventually(
        () =>
          session.execute<Shown>(`return {
            language: document.documentElement.lang,
            tabs: [...document.querySelectorAll("[role=tab]")].map((tab) => tab.textContent),
            status: [...document.querySelectorAll("#extrair-estado p")].map((p) => p.textContent),
          };`),
        (shown) => shown.status.length === 2,
      );
    } finally {
      await session.close();
    }
  } finally {
    await driver.stop();
  }
}

for (const [system, language] of [
  ["en-GB", "en"],
  ["es-ES", "es"],
  ["pt-PT", "pt-PT"],
  ["pt-BR", "pt-PT"],
  ["fr-FR", "en"],
]) {
  test(`a system in ${system} has the app in ${language}`, async () => {
    const shown = await shownIn(system);
    assert.equal(shown.language, language);
    assert.deepEqual(
      shown.tabs,
      ["Ocultar", "Extrair", "Contactos"].map((key) => translated(key, language)),
    );
    assert.deepEqual(shown.status, [translated(NO_MESSAGE, language), translated(OLDER_VERSION, language)]);
  });
}

test("the glossary's word for Extrair is Reveal in English and Extraer in Spanish", () => {
  assert.equal(translated("Extrair", "en"), "Reveal");
  assert.equal(translated("Extrair", "es"), "Extraer");
});

// Numbers are written as the system writes them in the app's language, as on the Mac: the room a
// photo of 2000 × 1500 has for a message, 2378 bytes.
const ROOM = "Escreva a mensagem a ocultar. Cabem %@ bytes nesta imagem.";
const files = testFolder();
after(() => files.remove());

for (const [system, language, written] of [
  ["en-GB", "en", "2,378"],
  ["es-ES", "es", "2378"],
  ["pt-PT", "pt-PT", "2378"],
  ["es-MX", "es", "2,378"],
  ["fr-FR", "en", "2,378"],
]) {
  test(`a system in ${system} writes the room in an image as ${written}`, async () => {
    const driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: system });
    try {
      const session = await driver.launch();
      try {
        await session.type("#ocultar-ficheiro", photo(files.folder, 2000, 1500));
        const room = await eventually(
          () => session.execute<string>(`return document.getElementById("ocultar-espaco").textContent;`),
          (room) => /\d/.test(room),
        );
        assert.equal(room, translated(ROOM, language).replace("%@", written));
      } finally {
        await session.close();
      }
    } finally {
      await driver.stop();
    }
  });
}
