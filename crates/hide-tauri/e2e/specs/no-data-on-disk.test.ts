// «Nada de dados no disco»: after a message is hidden and another revealed, nothing of either, nor
// of the image revealed, is in the files the webview keeps. On Windows, WebView2 runs InPrivate,
// with a folder for its browser's own files in the temporary folder, which the app removes when it
// quits and as it starts. Driven by msedgedriver, WebView2 keeps its files in the driver's folder
// instead, which this checks the same way; the app's own folder, and its removal when the app
// quits, are checked on the installed release by windows/check-installer.ps1.
//
// On Linux the webview is an ephemeral WebKitGTK context, in memory. WebKitGTK's WebDriver cannot
// drive one, so the debug build these tests drive keeps Tauri's context there; the release packages
// are checked instead, with no driver, by crates/hide-tauri/linux/check-packages.sh.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { Driver, eventually, webImage, type Session } from "../support/webdriver.ts";
import { photo, testFolder } from "../support/images.ts";

const windows = process.platform === "win32";

/** WebView2's folder, as src/webview_data.rs names it. */
const webview = path.join(tmpdir(), "uk.hideapp.hide", "WebView2");

/** Where WebView2 would keep the app's data had the app named no folder: Tauri's. */
const tauriDefault = path.join(process.env.LOCALAPPDATA ?? tmpdir(), "uk.hideapp.hide");

const HIDDEN = "Nunca no disco — segredo do PC";
const REVEALED = "Mensagem aberta — ação, coração 🌿\nsegunda linha";

/** Every file under `folder`. */
function filesIn(folder: string): string[] {
  if (!existsSync(folder)) return [];
  return readdirSync(folder, { recursive: true, encoding: "utf8" })
    .map((name) => path.join(folder, name))
    .filter((file) => {
      try {
        return statSync(file).isFile();
      } catch {
        return false;
      }
    });
}

/** The files of `files` that hold any of `needles`, and those that could not be read. */
function holding(files: string[], needles: Buffer[]): { found: string[]; unread: string[] } {
  const found: string[] = [];
  const unread: string[] = [];
  for (const file of files) {
    let bytes: Buffer;
    try {
      bytes = readFileSync(file);
    } catch {
      unread.push(file);
      continue;
    }
    if (needles.some((needle) => bytes.includes(needle))) found.push(file);
  }
  return { found, unread };
}

/**
 * The folders WebView2's running browsers keep their files in, from their command lines. Driven by
 * msedgedriver, WebView2 takes the driver's `--user-data-dir` over the app's folder; the app's own
 * is checked without a driver, on the installed release, by windows/check-installer.ps1.
 */
function dataFolders(): string[] {
  const lines = execFileSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      `Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | ForEach-Object CommandLine`,
    ],
    { encoding: "utf8" },
  );
  const folders = [...lines.matchAll(/--user-data-dir=(?:"([^"]+)"|(\S+))/g)].map((m) => m[1] ?? m[2]);
  return [...new Set(folders)].filter((folder) => existsSync(folder));
}

/** A text as a webview may write it: UTF-8, or UTF-16 as Chromium's storage does. */
const both = (text: string) => [Buffer.from(text, "utf8"), Buffer.from(text, "utf16le")];

let driver: Driver;
let files: ReturnType<typeof testFolder>;

before(async () => {
  if (!windows) return;
  files = testFolder();
  driver = await Driver.start({ HIDE_UI_TEST_LANGUAGE: "pt-PT" });
});

after(async () => {
  await driver?.stop();
  files?.remove();
});

const read = <T>(session: Session, script: string, accept: (value: T) => boolean, seconds?: number) =>
  eventually(() => session.execute<T>(script), accept, seconds);

test(
  "the webview keeps nothing of a message hidden or revealed, nor of the image",
  { skip: !windows && "on Linux, check-packages.sh checks the release packages" },
  async () => {
    const session = await driver.launch();
    try {
      // A message hidden, up to the result.
      await session.click("#separador-ocultar");
      await session.type("#ocultar-ficheiro", photo(files.folder, 800, 600));
      await read<boolean>(session, `return !document.getElementById("ocultar-capa").hidden;`, (on) => on);
      await session.type("#mensagem-a-ocultar", HIDDEN);
      await read<boolean>(session, `return !document.getElementById("ocultar-mensagem").disabled;`, (on) => on);
      await session.click("#ocultar-mensagem");
      await read<boolean>(session, `return !document.getElementById("ocultar-resultado").hidden;`, (on) => on, 60);

      // Another revealed, with its image beside it.
      await session.click("#separador-extrair");
      await session.type("#extrair-ficheiro", webImage("aberta.png"));
      const revealed = await read<string | null>(
        session,
        `return document.getElementById("extrair-resultado").hidden ? null : document.getElementById("mensagem-extraida").value;`,
        (text) => text !== null,
      );
      assert.equal(revealed, REVEALED);

      // Nothing of either message nor of the image is in the folders WebView2 keeps its files in:
      // the app's, and, when msedgedriver drives it, the one the driver gives it instead.
      const folders = [webview, ...dataFolders()].filter((folder, i, all) => all.indexOf(folder) === i);
      const kept = folders.flatMap(filesIn);
      console.log(`WebView2 keeps ${kept.length} files in ${folders.join(", ")}:\n  ${kept.join("\n  ")}`);
      assert.ok(kept.length > 0, `WebView2 keeps its browser's files in ${folders.join(", ")}`);
      const image = readFileSync(webImage("aberta.png"));
      const needles = [...both(HIDDEN), ...both("Mensagem aberta"), image.subarray(2000, 2064)];
      const { found, unread } = holding(kept, needles);
      if (unread.length > 0) console.log(`in use, not read:\n  ${unread.join("\n  ")}`);
      assert.deepEqual(found, [], "no file holds the messages or the image");
      assert.deepEqual(filesIn(path.join(tauriDefault, "EBWebView")), [], "nothing is in Tauri's own folder");
    } finally {
      await session.close();
    }
  },
);
