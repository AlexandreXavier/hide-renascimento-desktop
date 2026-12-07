// The menus of the window, «Acerca da HIDE» and Ajuda, as AboutUITests and HelpUITests check on the
// Mac. The system draws the menus, which WebDriver cannot reach: a debug build gives the tests what
// they hold, and chooses an item as a click on it does (crates/hide-tauri/src/ui_test.rs). Ajuda
// opens the support page in the browser; a UI test's app keeps the page for the test instead.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { Driver, eventually, Key, type Session } from "../support/webdriver.ts";

const catalog = JSON.parse(
  readFileSync(new URL("../../../../HIDE/Localizable.xcstrings", import.meta.url), "utf8"),
);
const translated = (key: string, language: string): string =>
  catalog.strings[key].localizations[language].stringUnit.value;

const NOTICES = readFileSync(new URL("../../notices.txt", import.meta.url), "utf8");
const SUPPORT_PAGE =
  process.platform === "win32" ? "https://www.hideapp.uk/support/windows" : "https://www.hideapp.uk/support/linux";

interface Menu {
  title: string;
  items: string[];
}

/** What «Acerca da HIDE» shows, or null while it is closed. */
interface About {
  name: string | null;
  version: string;
  copyright: string;
  heading: string;
  notices: string;
  focused: string | null;
}

const ABOUT = `
  const dialog = document.getElementById("dialogo-acerca");
  if (!dialog.open) return null;
  const text = (id) => document.getElementById(id).textContent;
  return {
    name: dialog.getAttribute("aria-label"),
    version: text("versao-da-hide"),
    copyright: text("direitos-da-hide"),
    heading: text("titulo-dos-avisos"),
    notices: text("avisos-de-licencas"),
    focused: document.activeElement?.id || null,
  };`;

const about = (session: Session) => session.execute<About | null>(ABOUT);
const section = (session: Session) =>
  session.execute<string>(`return document.querySelector("[role=tab][aria-selected=true]").id;`);
const focused = (session: Session) => session.execute<string | null>(`return document.activeElement?.id || null;`);

/** The window's menus, which it has once its texts are in the app's language. */
const menusReady = (session: Session) =>
  eventually(() => session.invoke<Menu[]>("ui_test_menus"), (menus) => menus.length === 3);

/** The app in `language`, for `done`. */
async function inLanguage(language: string, done: (session: Session) => Promise<void>) {
  const driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: language });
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

for (const language of ["en", "es", "pt-PT"]) {
  test(`the window's menus are in the app's language: ${language}`, async () => {
    await inLanguage(language, async (session) => {
      const menus = await menusReady(session);
      const t = (key: string) => translated(key, language);
      assert.deepEqual(menus, [
        { title: t("Ficheiro"), items: [t("Abrir…"), t("Guardar…"), "—", t("Sair da HIDE")] },
        { title: t("Secções"), items: [t("Ocultar"), t("Extrair"), t("Contactos")] },
        { title: t("Ajuda"), items: [t("Ajuda da HIDE"), "—", t("Acerca da HIDE")] },
      ]);
    });
  });
}

test("the English menus say File, Sections and Help, and the Spanish ones Archivo, Secciones and Ayuda", () => {
  assert.equal(translated("Ficheiro", "en"), "File");
  assert.equal(translated("Acerca da HIDE", "en"), "About HIDE");
  assert.equal(translated("Ajuda da HIDE", "en"), "HIDE Help");
  assert.equal(translated("Ficheiro", "es"), "Archivo");
  assert.equal(translated("Secções", "es"), "Secciones");
  assert.equal(translated("Ajuda", "es"), "Ayuda");
});

/** The app in Portuguese, for `done`, with its menus. */
const inPortuguese = (done: (session: Session) => Promise<void>) =>
  inLanguage("pt-PT", async (session) => {
    await menusReady(session);
    await done(session);
  });

test("«Acerca da HIDE» shows the version, the copyright and the notices of the third-party code", async () => {
  await inPortuguese(async (session) => {
    await session.invoke("ui_test_choose_menu_item", { id: "acerca" });
    const shown = await eventually(() => about(session), (shown) => shown !== null);
    assert.equal(shown!.name, "Acerca da HIDE");
    assert.equal(shown!.version, "Versão 6.0.0");
    assert.equal(shown!.copyright, "© 2026 José Alexandre Almeida Xavier");
    assert.equal(shown!.heading, "Esta app inclui código de terceiros, com estas licenças:");
    assert.equal(shown!.notices.replaceAll("\r\n", "\n"), NOTICES.replaceAll("\r\n", "\n"));
    // «Fechar» has the focus; the notices, read before it, are the other stop, so the keyboard
    // scrolls them.
    assert.equal(shown!.focused, "fechar-acerca");
    await session.press([Key.TAB], [Key.SHIFT]);
    assert.equal(await focused(session), "avisos-de-licencas");
    await session.press([Key.TAB]);
    assert.equal(await focused(session), "fechar-acerca");
    // As a screen reader names them, where the driver tells.
    const notices = await session.accessible("#avisos-de-licencas");
    if (notices !== undefined) assert.equal(notices.name, "Esta app inclui código de terceiros, com estas licenças:");
    const close = await session.accessible("#fechar-acerca");
    if (close !== undefined) assert.deepEqual(close, { name: "Fechar", role: "button" });
  });
});

test("while «Acerca da HIDE» is open the window's keys and menus wait, and Esc closes it", async () => {
  await inPortuguese(async (session) => {
    await session.invoke("ui_test_choose_menu_item", { id: "acerca" });
    await eventually(() => about(session), (shown) => shown !== null);
    await session.press(["2"], [Key.CONTROL]);
    await session.invoke("ui_test_choose_menu_item", { id: "contactos" });
    await session.invoke("ui_test_choose_menu_item", { id: "acerca" });
    assert.equal(await section(session), "separador-ocultar");
    assert.notEqual(await about(session), null);
    await session.press([Key.ESCAPE]);
    await eventually(() => about(session), (shown) => shown === null);
    await session.press(["2"], [Key.CONTROL]);
    await eventually(() => section(session), (id) => id === "separador-extrair");
    await session.invoke("ui_test_choose_menu_item", { id: "contactos" });
    await eventually(() => section(session), (id) => id === "separador-contactos");
  });
});

test("«Ajuda da HIDE» and F1 open the support page for this system", async () => {
  await inPortuguese(async (session) => {
    await session.invoke("ui_test_choose_menu_item", { id: "ajuda-da-hide" });
    await eventually(
      () => session.invoke<string[]>("ui_test_opened_links"),
      (opened) => opened.length === 1,
    );
    assert.deepEqual(await session.invoke<string[]>("ui_test_opened_links"), [SUPPORT_PAGE]);
    await session.press([Key.F1]);
    const opened = await eventually(
      () => session.invoke<string[]>("ui_test_opened_links"),
      (opened) => opened.length > 1,
    );
    assert.ok(opened.every((page) => page === SUPPORT_PAGE), JSON.stringify(opened));
  });
});
