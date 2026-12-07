// The window by keyboard alone, and by name, as a screen reader (Narrador, NVDA, Orca) reads it:
// the three sections are tabs named in the app's language, which Ctrl+1/2/3 and the arrows choose;
// Tab goes through each section in the order it is read, the image's column first; and every
// control and image has a name. The names are the webview's own where the driver tells them
// (computed label and role), and else as the page gives them. Hearing them is checked by hand
// (docs/release-pc.md).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { Driver, eventually, Key, type Session } from "../support/webdriver.ts";

const catalog = JSON.parse(
  readFileSync(new URL("../../../../HIDE/Localizable.xcstrings", import.meta.url), "utf8"),
);
const translated = (key: string, language: string): string =>
  catalog.strings[key].localizations[language].stringUnit.value;

const SECTIONS = [
  { key: "1", tab: "separador-ocultar", panel: "ocultar", name: "Ocultar" },
  { key: "2", tab: "separador-extrair", panel: "extrair", name: "Extrair" },
  { key: "3", tab: "separador-contactos", panel: "contactos", name: "Contactos" },
];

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

/** The tab chosen, the one with the focus, and the panel shown with the name it is read by. */
interface Chosen {
  selected: string[];
  focused: string | null;
  shown: string[];
  panelName: string;
}

const CHOSEN = `
  const tabs = [...document.querySelectorAll("[role=tab]")];
  const shown = [...document.querySelectorAll("[role=tabpanel]")].filter((panel) => panel.getClientRects().length > 0);
  const label = shown[0]?.getAttribute("aria-labelledby");
  return {
    selected: tabs.filter((tab) => tab.getAttribute("aria-selected") === "true").map((tab) => tab.id),
    focused: document.activeElement?.id || null,
    shown: shown.map((panel) => panel.id),
    panelName: label ? document.getElementById(label).textContent : "",
  };`;

const chosen = (session: Session) => session.execute<Chosen>(CHOSEN);

for (const language of ["en", "es", "pt-PT"]) {
  test(`the three sections are tabs named in ${language}, which Ctrl+1/2/3 and the arrows choose`, async () => {
    await inLanguage(language, async (session) => {
      for (const section of [...SECTIONS].reverse()) {
        await session.press([section.key], [Key.CONTROL]);
        const now = await eventually(() => chosen(session), (now) => now.selected[0] === section.tab);
        assert.deepEqual(now.selected, [section.tab]);
        assert.deepEqual(now.shown, [section.panel]);
        assert.equal(now.panelName, translated(section.name, language));
        const tab = await session.accessible(`#${section.tab}`);
        if (tab !== undefined) assert.deepEqual(tab, { name: translated(section.name, language), role: "tab" });
        const panel = await session.accessible(`#${section.panel}`);
        if (panel !== undefined) {
          assert.deepEqual(panel, { name: translated(section.name, language), role: "tabpanel" });
        }
      }
      // From the tab chosen, the arrows choose the others, and take the focus there.
      await session.execute(`document.activeElement?.blur();`);
      await session.press([Key.TAB]);
      assert.equal((await chosen(session)).focused, "separador-ocultar");
      for (const [key, tab] of [
        ["", "separador-extrair"], // →
        ["", "separador-contactos"],
        ["", "separador-ocultar"],
        ["", "separador-contactos"], // ←
      ]) {
        await session.press([key]);
        const now = await eventually(() => chosen(session), (now) => now.selected[0] === tab);
        assert.equal(now.focused, tab);
      }
    });
  });
}

/**
 * What Tab reaches in the window, in the order of the page: what is shown, enabled and not taken
 * out of the order. Each by its id, or by its tag and text when it has none.
 */
const REACHABLE = `
  const candidates = document.querySelectorAll(
    "button, select, textarea, input, a[href], [tabindex]",
  );
  return [...candidates]
    .filter((element) => element.tabIndex >= 0 && !element.disabled && element.getClientRects().length > 0)
    .filter((element) => !element.closest("[inert]"))
    .map((element) => element.id || element.tagName.toLowerCase() + ":" + element.textContent.trim());`;

const focusedOne = `
  const element = document.activeElement;
  return element === document.body || element === null
    ? null
    : element.id || element.tagName.toLowerCase() + ":" + element.textContent.trim();`;

/**
 * What Tab reaches from the tab of the section chosen, as from the arrows that chose it, in that
 * order, the tab first. (Where Tab starts once the focus is dropped differs from one webview to the
 * other.)
 */
async function tabbing(session: Session, stops: number): Promise<(string | null)[]> {
  await session.execute(`document.querySelector("[role=tab][aria-selected=true]").focus();`);
  const reached: (string | null)[] = [await session.execute<string | null>(focusedOne)];
  for (let stop = 1; stop < stops; stop++) {
    await session.press([Key.TAB]);
    reached.push(await session.execute<string | null>(focusedOne));
  }
  return reached;
}

test("Tab goes through each section in the order it is read, the image's column first", async () => {
  await inLanguage("pt-PT", async (session) => {
    // Ocultar, with no image yet: «Para» and its contact can be chosen, the message written.
    await session.press(["1"], [Key.CONTROL]);
    await eventually(() => chosen(session), (now) => now.selected[0] === "separador-ocultar");
    const hide = [
      "separador-ocultar",
      "ocultar-escolher",
      "ocultar-para",
      "ocultar-adicionar-contacto",
      "mensagem-a-ocultar",
    ];
    assert.deepEqual(await session.execute<string[]>(REACHABLE), hide);
    assert.deepEqual(await tabbing(session, hide.length), hide);

    await session.press(["2"], [Key.CONTROL]);
    await eventually(() => chosen(session), (now) => now.selected[0] === "separador-extrair");
    const reveal = ["separador-extrair", "extrair-escolher"];
    assert.deepEqual(await session.execute<string[]>(REACHABLE), reveal);
    assert.deepEqual(await tabbing(session, reveal.length), reveal);

    // Contactos: «O meu código» first, then the contacts, of which the tests' list has none. What
    // «O meu código» shows depends on the vault: «Criar identidade», the code, or neither.
    await session.press(["3"], [Key.CONTROL]);
    await eventually(() => chosen(session), (now) => now.selected[0] === "separador-contactos");
    const mine = await eventually(
      () =>
        session.execute<string[] | null>(`
          const shown = (id) => !document.getElementById(id).hidden;
          if (shown("sem-identidade")) return ["criar-identidade"];
          if (shown("meu-codigo")) return ["copiar-ligacao"];
          if (shown("sem-cofre")) return [];
          return null;`),
      (mine) => mine !== null,
    );
    const contacts = ["separador-contactos", ...mine!, "adicionar-contacto"];
    assert.deepEqual(await session.execute<string[]>(REACHABLE), contacts);
    assert.deepEqual(await tabbing(session, contacts.length), contacts);
  });
});

/**
 * The controls and images shown that have no name, as the page gives names: aria-labelledby,
 * aria-label, a label, the alt of an image, or the text.
 */
const UNNAMED = `
  const named = (element) => {
    const by = element.getAttribute("aria-labelledby");
    if (by) return by.split(" ").map((id) => document.getElementById(id)?.textContent ?? "").join(" ");
    if (element.getAttribute("aria-label")) return element.getAttribute("aria-label");
    if (element.labels?.length) return [...element.labels].map((label) => label.textContent).join(" ");
    if (element.tagName === "IMG") return element.alt;
    return element.textContent;
  };
  const elements = document.querySelectorAll(
    "button, select, textarea, input:not([type=file]), img, [role=img], [role=tab], [role=tabpanel], [role=region], [role=tablist], progress, dialog[open]",
  );
  return [...elements]
    .filter((element) => element.getClientRects().length > 0)
    .filter((element) => !named(element).trim())
    .map((element) => element.id || element.outerHTML.slice(0, 80));`;

test("every control and image shown has a name, in each section and in «Acerca da HIDE»", async () => {
  await inLanguage("pt-PT", async (session) => {
    for (const section of SECTIONS) {
      await session.press([section.key], [Key.CONTROL]);
      await eventually(() => chosen(session), (now) => now.selected[0] === section.tab);
      assert.deepEqual(await session.execute<string[]>(UNNAMED), [], `in ${section.name}`);
    }
    // Every image of the page has its text, shown or not yet.
    assert.deepEqual(
      await session.execute<string[]>(
        `return [...document.querySelectorAll("img")].filter((image) => !image.alt.trim()).map((image) => image.id);`,
      ),
      [],
    );
    // As the webview names some of them, where the driver tells.
    await session.press(["1"], [Key.CONTROL]);
    // The names: the roles of a list and a text box differ from one webview to the other.
    for (const [css, name] of [
      ["#ocultar-escolher", "Escolher imagem…"],
      ["#ocultar-para", "Para"],
      ["#mensagem-a-ocultar", "Mensagem"],
    ]) {
      const shown = await session.accessible(css);
      if (shown !== undefined) assert.equal(shown.name, name, css);
    }
    await eventually(() => session.invoke<unknown[]>("ui_test_menus"), (menus) => menus.length === 3);
    await session.invoke("ui_test_choose_menu_item", { id: "acerca" });
    await eventually(
      () => session.execute<boolean>(`return document.getElementById("dialogo-acerca").open;`),
      (open) => open,
    );
    assert.deepEqual(await session.execute<string[]>(UNNAMED), [], "in «Acerca da HIDE»");
    const dialog = await session.accessible("#dialogo-acerca");
    if (dialog !== undefined) assert.deepEqual(dialog, { name: "Acerca da HIDE", role: "dialog" });
  });
});
