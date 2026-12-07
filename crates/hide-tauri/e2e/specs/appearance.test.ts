// The window follows the system's light or dark mode, and each section is in two columns, as on
// the Mac, one under the other when the window is narrow. A debug build takes the mode from
// HIDE_UI_TEST_THEME, as the system would give it, and the size of its window from
// HIDE_UI_TEST_WINDOW_SIZE. The mode the desktop's portal gives on Linux is checked by hand
// (docs/release-pc.md).
//
// On Windows, WebView2 InPrivate takes no colour scheme from the app, only Windows's own: there
// the mode is Windows's choice for its apps, which the tests set, on a CI runner only.
import { execFileSync } from "node:child_process";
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

/** The app launched with `environment` is in `theme`, light or dark. */
async function inTheme(theme: string, environment: Record<string, string>) {
  await launched(environment, async (session) => {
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
}

const windows = process.platform === "win32";

for (const theme of ["dark", "light"]) {
  test(
    `the window is ${theme} when the system is`,
    { skip: windows && "WebView2 InPrivate takes Windows's mode only, which the test below sets" },
    () => inTheme(theme, { HIDE_UI_TEST_THEME: theme }),
  );
}

/** Where Windows keeps whether its apps are light (1) or dark (0). */
const PERSONALIZE = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";

/** Windows's choice for its apps: 0 dark, 1 light, or null when it has none. */
function appsUseLightTheme(): number | null {
  try {
    const out = execFileSync("reg", ["query", PERSONALIZE, "/v", "AppsUseLightTheme"], { encoding: "utf8" });
    const match = out.match(/AppsUseLightTheme\s+REG_DWORD\s+0x([0-9a-f]+)/i);
    return match ? parseInt(match[1], 16) : null;
  } catch {
    return null;
  }
}

function setAppsUseLightTheme(value: number | null) {
  if (value === null) {
    execFileSync("reg", ["delete", PERSONALIZE, "/v", "AppsUseLightTheme", "/f"]);
  } else {
    execFileSync("reg", ["add", PERSONALIZE, "/v", "AppsUseLightTheme", "/t", "REG_DWORD", "/d", String(value), "/f"]);
  }
}

// The way a person has it, with no theme of a UI test's: Windows's apps in dark or light mode. It
// changes that choice of whoever runs it, so it runs only on a CI runner.
for (const theme of ["dark", "light"]) {
  test(
    `on Windows, the window is ${theme} when Windows's apps are`,
    {
      skip:
        (!windows && "Windows only") ||
        (process.env.GITHUB_ACTIONS !== "true" && "it changes Windows's choice of light or dark: CI only"),
    },
    async () => {
      const before = appsUseLightTheme();
      setAppsUseLightTheme(theme === "dark" ? 0 : 1);
      try {
        await inTheme(theme, {});
      } finally {
        setAppsUseLightTheme(before);
      }
    },
  );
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
