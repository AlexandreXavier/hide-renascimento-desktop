// Every text the window shows comes from HIDE/Localizable.xcstrings, in the three languages of the
// app: the `tr("…")` of the sources, the data-tr attributes of index.html, and the explanations of
// the engine's errors.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { explanation, refusal } from "./explanation.ts";
import { languages, type Catalog } from "./strings.ts";

const file = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
const catalog: Catalog = JSON.parse(file("../../../../HIDE/Localizable.xcstrings"));

/** The key of each `tr("…")` in the interface's sources, tests left out. */
function keysInSources(): string[] {
  const sources = readdirSync(new URL(".", import.meta.url)).filter(
    (name) => name.endsWith(".ts") && !name.endsWith(".test.ts"),
  );
  return sources.flatMap((name) =>
    [...file(name).matchAll(/\btr\(\s*"((?:[^"\\]|\\.)*)"/g)].map(([, key]) => JSON.parse(`"${key}"`)),
  );
}

/**
 * The keys index.html gives its elements' texts, accessible names, descriptions of images and
 * placeholders.
 */
function keysInPage(): string[] {
  return [...file("../index.html").matchAll(/data-tr(?:-label|-alt|-placeholder)?="([^"]*)"/g)].map(
    ([, key]) => key,
  );
}

function untranslated(key: string): string[] {
  return languages.filter((language) => {
    const unit = catalog.strings[key]?.localizations?.[language]?.stringUnit;
    return unit?.state !== "translated" || !unit.value;
  });
}

test("the texts are found in the sources and in the page", () => {
  assert.ok(keysInSources().includes("A extrair…"), "tr in the sources");
  assert.ok(keysInPage().includes("Escolher imagem…"), "data-tr in the page");
  assert.ok(keysInPage().includes("Secções"), "data-tr-label in the page");
  assert.ok(keysInPage().includes("Ligação ou código"), "data-tr-placeholder in the page");
});

test("every text the window shows is in the three languages", () => {
  const codes = [...file("../../../hide-core/src/error.rs").matchAll(/=> "([A-Z_]+)"/g)].map(([, code]) => code);
  // hide-pc's own, for a HEIC cover.
  codes.push("HEIC_UNSUPPORTED");
  const [saved] = refusal({ code: "DUPLICATE_CONTACT", savedAs: "Rui" });
  const keys = new Set([...keysInSources(), ...keysInPage(), ...codes.flatMap(explanation), saved]);
  const missing = [...keys].filter((key) => untranslated(key).length > 0);
  assert.deepEqual(missing, [], "add to HIDE/Localizable.xcstrings");
});
