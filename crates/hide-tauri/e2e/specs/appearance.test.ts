// The window follows the system's light or dark mode, and each section is in two columns, as on
// the Mac, one under the other when the window is narrow. A debug build takes the mode from
// HIDE_UI_TEST_THEME, as the system would give it, and the size of its window from
// HIDE_UI_TEST_WINDOW_SIZE. The mode the desktop's portal gives on Linux is checked by hand
// (docs/release-pc.md).
import { test } from "node:test";
import assert from "node:assert/strict";
import { Driver, eventually, Key, type Session } from "../support/webdriver.ts";

/** The app with `environment`, for `done`. */
async function launched(environment: Record<string, string>, done: (session: Session) => Promise<void>) {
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

/** Whether the page is in dark mode, and the brightness of its background and its text, 0 to 255. */
interface Mode {
  dark: boolean;
  background: number;
  text: number;
}

const MODE = `
  const brightness = (colour) => {
    const [r, g, b] = colour.match(/[\\d.]+/g).map(Number);
    return Math.round((r + g + b) / 3);
  };
  const style = getComputedStyle(document.documentElement);
  return {
    dark: matchMedia("(prefers-color-scheme: dark)").matches,
    background: brightness(style.backgroundColor),
    text: brightness(style.color),
  };`;

for (const theme of ["dark", "light"]) {
  test(`the window is ${theme} when the system is`, async () => {
    await launched({ HIDE_UI_TEST_THEME: theme }, async (session) => {
      const mode = await eventually(
        () => session.execute<Mode>(MODE),
        (mode) => mode.dark === (theme === "dark"),
      );
      if (theme === "dark") {
        assert.ok(mode.background < 80 && mode.text > 180, JSON.stringify(mode));
      } else {
        assert.ok(mode.background > 180 && mode.text < 80, JSON.stringify(mode));
      }
    });
  });
}

/** How many columns each section has, as it is laid out. */
const COLUMNS = `
  const columns = (element) => getComputedStyle(element).gridTemplateColumns.split(" ").length;
  const id = (name) => document.getElementById(name);
  return [columns(id("ocultar-edicao")), columns(id("extrair")), columns(id("contactos"))];`;

/** The columns of each section, each shown in turn. */
async function columns(session: Session): Promise<number[]> {
  const counted: number[] = [];
  for (const [key, panel] of [
    ["1", "ocultar-edicao"],
    ["2", "extrair"],
    ["3", "contactos"],
  ]) {
    await session.press([key], [Key.CONTROL]);
    await eventually(
      () => session.execute<boolean>(`return document.getElementById(arguments[0]).getClientRects().length > 0;`, panel),
      (shown) => shown,
    );
    const all = await session.execute<number[]>(COLUMNS);
    counted.push(all[counted.length]);
  }
  return counted;
}

test("each section is in two columns, as on the Mac", async () => {
  await launched({}, async (session) => {
    assert.deepEqual(await columns(session), [2, 2, 2]);
  });
});

test("each section is in one column when the window is narrow", async () => {
  await launched({ HIDE_UI_TEST_WINDOW_SIZE: "480x640" }, async (session) => {
    assert.ok((await session.execute<number>(`return innerWidth;`)) <= 640);
    assert.deepEqual(await columns(session), [1, 1, 1]);
  });
});
