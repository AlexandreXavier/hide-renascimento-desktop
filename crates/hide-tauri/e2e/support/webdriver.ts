// The app from the outside, through WebDriver: tauri-driver starts the debug build of hide-tauri
// with the system's own driver (msedgedriver for WebView2, WebKitWebDriver for WebKitGTK), and
// these few commands of the W3C protocol, on Node's fetch, drive it. No package is needed.
//
// The app always runs with HIDE_UI_TEST_IDENTITY and HIDE_UI_TEST_CONTACTS naming `ui-test-…`
// items, as on the Mac, so that a test never reads nor writes the person's identity or contacts.
import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repository = fileURLToPath(new URL("../../../../", import.meta.url));

/** The debug build of the app: only it takes the UI tests' variables. */
export const app = path.join(
  process.env.CARGO_TARGET_DIR ?? path.join(repository, "target"),
  "debug",
  process.platform === "win32" ? "hide-tauri.exe" : "hide-tauri",
);

/** An image of the engine's tests, written by the HIDE web. */
export const webImage = (name: string) => path.join(repository, "crates/hide-macos/tests/fixtures/web", name);

/**
 * The code of one of the HIDE web's test identities (remetente, destinatario or terceira), or with
 * `"secretKey"` its secret key, which a debug build keeps as the UI test's identity
 * (HIDE_UI_TEST_IDENTITY_KEY).
 */
export function webCode(label: string, field: "code" | "secretKey" = "code"): string {
  const index = JSON.parse(readFileSync(webImage("index.json"), "utf8"));
  return index.testIdentities[label][field];
}

/**
 * The folder where a debug build keeps the contacts of a UI test (`<name>.json`): the system's
 * temporary folder, never the person's data folder.
 */
export const testContactsFolder = path.join(tmpdir(), "hide-ui-tests");

/** The identity and the contacts of the UI tests that keep neither, as on the Mac. */
const testData = {
  HIDE_UI_TEST_IDENTITY: "ui-test-sem-identidade",
  HIDE_UI_TEST_CONTACTS: "ui-test-sem-contactos",
};

/** The environment the app runs in: the UI tests' identity and contacts, never the person's. */
export function testEnvironment(extra: Record<string, string> = {}): NodeJS.ProcessEnv {
  const environment = { ...process.env, ...testData, ...extra };
  for (const name of ["HIDE_UI_TEST_IDENTITY", "HIDE_UI_TEST_CONTACTS"]) {
    if (!environment[name]?.startsWith("ui-test-")) throw new Error(`${name} must name a ui-test- item`);
  }
  return environment;
}

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";

const windows = process.platform === "win32";

/**
 * How long tauri-driver may take to answer: msedgedriver's first start on a fresh Windows runner,
 * cold, can take a minute.
 */
const START_SECONDS = windows ? 120 : 30;

/** How long one question to tauri-driver's /status may wait for its answer. */
const STATUS_SECONDS = 5;

/**
 * Two ports that are free now, for tauri-driver and its native driver: the system chooses them,
 * both held open at once so they differ, then let go for the drivers.
 */
async function freePorts(): Promise<[number, number]> {
  const servers = [createServer(), createServer()];
  const ports: number[] = [];
  try {
    for (const server of servers) {
      await new Promise<void>((resolve, reject) => {
        server.once("error", reject);
        server.listen(0, "127.0.0.1", resolve);
      });
      ports.push((server.address() as AddressInfo).port);
    }
  } finally {
    await Promise.all(servers.map((server) => new Promise((resolve) => server.close(resolve))));
  }
  return [ports[0]!, ports[1]!];
}

/** What a failed question said, with its cause: ECONNREFUSED, a timeout… */
function why(error: unknown): string {
  if (!(error instanceof Error)) return String(error);
  const cause = error.cause as { code?: string; message?: string } | undefined;
  return cause ? `${error.message} (${cause.code ?? cause.message})` : `${error.name}: ${error.message}`;
}

/**
 * Stops `child`, tauri-driver, with the native driver it started and whatever that started: the
 * whole tree of processes on Windows, the process group on Linux.
 */
async function stopTree(child: ChildProcess) {
  const running = child.exitCode === null && child.signalCode === null;
  const exited = running ? once(child, "exit") : undefined;
  if (child.pid === undefined) return;
  if (windows) {
    if (running) spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"]);
  } else {
    // The group outlives a tauri-driver that exited, while the native driver it started runs.
    try {
      process.kill(-child.pid, "SIGTERM");
    } catch {
      if (running) child.kill();
    }
  }
  await exited;
}

/** tauri-driver, and through it the native driver, with the environment the app inherits. */
export class Driver {
  private readonly process: ChildProcess;
  private readonly url: string;

  private constructor(process: ChildProcess, port: number) {
    this.process = process;
    this.url = `http://127.0.0.1:${port}`;
  }

  /** tauri-driver, started; once more if the first start fails, as a cold runner's may. */
  static async start(extra: Record<string, string> = {}): Promise<Driver> {
    try {
      return await Driver.startOnce(extra);
    } catch (error) {
      console.error(`${why(error)}: starting tauri-driver once more`);
      return Driver.startOnce(extra);
    }
  }

  private static async startOnce(extra: Record<string, string>): Promise<Driver> {
    // CI may name the native driver, to have it write its log.
    const native = process.env.HIDE_E2E_NATIVE_DRIVER;
    const [port, nativePort] = await freePorts();
    const args = [
      ...["--port", String(port), "--native-port", String(nativePort)],
      ...(native ? ["--native-driver", native] : []),
    ];
    const child = spawn("tauri-driver", args, {
      env: testEnvironment(extra),
      stdio: ["ignore", "inherit", "inherit"],
      // On Linux, a process group of its own, which stopTree stops whole.
      detached: !windows,
    });
    let failure: Error | undefined;
    child.on("error", (error) => (failure = error));
    const driver = new Driver(child, port);
    const where = `on ports ${port} and ${nativePort}`;
    const deadline = Date.now() + START_SECONDS * 1000;
    let last = "no answer yet";
    while (Date.now() < deadline) {
      if (failure) throw new Error(`tauri-driver did not start ${where}: ${failure.message}`);
      if (child.exitCode !== null) {
        await stopTree(child);
        throw new Error(`tauri-driver exited with ${child.exitCode} ${where}; /status said: ${last}`);
      }
      try {
        const status = await fetch(`${driver.url}/status`, { signal: AbortSignal.timeout(STATUS_SECONDS * 1000) });
        if (status.ok) return driver;
        last = `${status.status} ${await status.text()}`;
      } catch (error) {
        last = why(error);
      }
      await new Promise((resolve) => setTimeout(resolve, 200));
    }
    await stopTree(child);
    throw new Error(`tauri-driver did not start in ${START_SECONDS} s ${where}; /status said: ${last}`);
  }

  /** Stops tauri-driver and the native driver it started. */
  async stop() {
    await stopTree(this.process);
    await appClosed();
  }

  /** Launches the app with `args` on its command line. */
  async launch(args: string[] = []): Promise<Session> {
    // There is one instance: a launch while the last app is still closing would hand its command
    // line over to it, and exit.
    await appClosed();
    const capabilities = { alwaysMatch: { "tauri:options": { application: app, args } } };
    const { sessionId } = await request("POST", `${this.url}/session`, { capabilities });
    const session = new Session(`${this.url}/session/${sessionId}`);
    // msedgedriver may answer before the page has loaded; the window is shown once it is ready.
    await eventually(
      () => session.execute<boolean>(`return document.documentElement.classList.contains("pronta");`).catch(() => false),
      (ready) => ready,
    );
    return session;
  }

  /**
   * Launches the app with `image` on its command line, as «Abrir com» does. msedgedriver puts "--"
   * before every argument it is given for the app, so on Windows the app is launched first and the
   * image opened by a second launch, which hands its command line over to the first.
   */
  async launchWith(image: string): Promise<Session> {
    if (process.platform !== "win32") return this.launch([image]);
    const session = await this.launch();
    try {
      await openWith(image);
    } catch (error) {
      await session.close();
      throw error;
    }
    return session;
  }
}

/** A second launch of the app with `image` on its command line: it hands it over, and exits. */
export async function openWith(image: string) {
  const second = spawn(app, [image], { env: testEnvironment(), stdio: "inherit" });
  const [code] = await once(second, "exit");
  if (code !== 0) throw new Error(`the second launch exited with ${code}`);
}

function appRunning(): boolean {
  if (process.platform === "win32") {
    const list = spawnSync("tasklist", ["/FI", "IMAGENAME eq hide-tauri.exe", "/NH"], { encoding: "utf8" });
    return list.stdout.includes("hide-tauri.exe");
  }
  return spawnSync("pgrep", ["-x", "hide-tauri"]).status === 0;
}

/** Waits until no instance of the app runs. */
export async function appClosed() {
  await eventually(async () => appRunning(), (running) => !running, 30);
}

async function request(method: string, url: string, body?: unknown): Promise<any> {
  const response = await fetch(url, {
    method,
    headers: { "content-type": "application/json; charset=utf-8" },
    body: method === "GET" ? undefined : JSON.stringify(body ?? {}),
  });
  const { value } = (await response.json()) as { value: any };
  if (!response.ok) throw new Error(`${method} ${url}: ${value?.error}: ${value?.message}`);
  return value;
}

/** An element of the page, as WebDriver refers to it. */
export type Element = { [ELEMENT]: string };

/** The app, running, as one session of WebDriver. */
export class Session {
  private readonly url: string;

  constructor(url: string) {
    this.url = url;
  }

  private command(method: string, path: string, body?: unknown) {
    return request(method, this.url + path, body);
  }

  async close() {
    await this.command("DELETE", "");
    await appClosed();
  }

  async find(css: string): Promise<Element> {
    const element = await this.command("POST", "/element", { using: "css selector", value: css });
    if (typeof element?.[ELEMENT] !== "string") throw new Error(`${css}: ${JSON.stringify(element)}`);
    return element;
  }

  async click(css: string) {
    const element = await this.find(css);
    await this.command("POST", `/element/${element[ELEMENT]}/click`, {});
  }

  /** Types `text` into an element; into a file input, it chooses the file at that path. */
  async type(css: string, text: string) {
    const element = await this.find(css);
    await this.command("POST", `/element/${element[ELEMENT]}/value`, { text });
  }

  /** Empties a field, as selecting all of it and deleting it. */
  async clear(css: string) {
    const element = await this.find(css);
    await this.command("POST", `/element/${element[ELEMENT]}/clear`, {});
  }

  async windows(): Promise<string[]> {
    return this.command("GET", "/window/handles");
  }

  execute<T>(script: string, ...args: unknown[]): Promise<T> {
    return this.command("POST", "/execute/sync", { script, args });
  }

  /** Runs `script`, which gives its answer to the callback that is its last argument. */
  executeAsync<T>(script: string, ...args: unknown[]): Promise<T> {
    return this.command("POST", "/execute/async", { script, args });
  }

  /**
   * Presses `keys` on the keyboard, as a person does, through the system's driver: each a key of
   * WebDriver (Key.TAB…), with `modifiers` held down while they are pressed.
   */
  async press(keys: string[], modifiers: string[] = []) {
    const actions = [
      ...modifiers.map((value) => ({ type: "keyDown", value })),
      ...keys.flatMap((value) => [
        { type: "keyDown", value },
        { type: "keyUp", value },
      ]),
      ...[...modifiers].reverse().map((value) => ({ type: "keyUp", value })),
    ];
    await this.command("POST", "/actions", { actions: [{ type: "key", id: "teclado", actions }] });
    await this.command("DELETE", "/actions");
  }

  /**
   * The accessible name and role the webview gives the element `css`, as a screen reader reads
   * them; undefined where the driver cannot tell them.
   */
  async accessible(css: string): Promise<{ name: string; role: string } | undefined> {
    const element = await this.find(css);
    try {
      const name = await this.command("GET", `/element/${element[ELEMENT]}/computedlabel`);
      const role = await this.command("GET", `/element/${element[ELEMENT]}/computedrole`);
      return { name, role };
    } catch (error) {
      if (/unknown command|unsupported|not implemented|unknown method/i.test(String(error))) return undefined;
      throw error;
    }
  }

  /**
   * Calls the app's command `name`, as the interface does. The commands `ui_test_…` exist only in
   * a debug build, for these tests.
   */
  async invoke<T>(name: string, args: Record<string, unknown> = {}): Promise<T> {
    const answer = await this.executeAsync<{ value?: T; error?: string }>(
      `const done = arguments[arguments.length - 1];
       window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(
         (value) => done({ value }),
         (error) => done({ error: String(error) }),
       );`,
      name,
      args,
    );
    if (answer.error !== undefined) throw new Error(`${name}: ${answer.error}`);
    return answer.value as T;
  }
}

/** The keys of WebDriver the tests press. */
export const Key = {
  TAB: "",
  SHIFT: "",
  CONTROL: "",
  ESCAPE: "",
  F1: "",
};

/**
 * What `read` gives once `accept` takes it, within `seconds`; else the test fails with what it
 * gave last.
 */
export async function eventually<T>(
  read: () => Promise<T>,
  accept: (value: T) => boolean,
  seconds = 30,
): Promise<T> {
  const deadline = Date.now() + seconds * 1000;
  let last: T | undefined;
  while (Date.now() < deadline) {
    last = await read();
    if (accept(last)) return last;
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  throw new Error(`never came; it was ${JSON.stringify(last)}`);
}
