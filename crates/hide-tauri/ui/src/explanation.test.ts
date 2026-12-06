// What the person reads when the engine gives no result: the texts of HIDE para Mac for each code of
// the engine, read here from the Mac's own sources, and on the PC a reminder about HIDE 4.x when an
// image carries no message.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { explanation, refusal } from "./explanation.ts";
import { tablesOf, type Catalog } from "./strings.ts";

const repository = (path: string) => readFileSync(new URL(`../../../../${path}`, import.meta.url), "utf8");

/** Each variant of HideError and the code it has, from hide-core's error.rs. */
function engineCodes(): Map<string, string> {
  const codes = new Map<string, string>();
  for (const [, variant, code] of repository("crates/hide-core/src/error.rs").matchAll(
    /HideError::(\w+) => "([A-Z_]+)"/g,
  )) {
    codes.set(variant, code);
  }
  return codes;
}

/** The key of the text the Mac shows for each variant, from hide-app's explanation.rs. */
function macTexts(): Map<string, string> {
  const texts = new Map<string, string>();
  const source = repository("crates/hide-app/src/explanation.rs").replace(/^\s*\/\/.*$/gm, "");
  for (const [, variant, key] of source.matchAll(/HideError::(\w+) =>\s*\{?\s*tr\(\s*"((?:[^"\\]|\\.)*)"/g)) {
    texts.set(variant, key);
  }
  return texts;
}

test("the sources of the engine and of the Mac are read", () => {
  assert.equal(engineCodes().get("NoPayload"), "NO_PAYLOAD");
  assert.equal(engineCodes().size, macTexts().size);
  assert.ok(engineCodes().size >= 23);
});

test("every error of the engine is explained with the Mac's text", () => {
  const texts = macTexts();
  for (const [variant, code] of engineCodes()) {
    assert.equal(explanation(code)[0], texts.get(variant), code);
  }
});

test("an image without a message reminds that images of HIDE 4.x open only in the version before", () => {
  const [first, reminder] = explanation("NO_PAYLOAD");
  assert.equal(first, "Não foi encontrada nenhuma mensagem nesta imagem.");
  assert.ok(reminder?.includes("HIDE 4.x"), reminder);
  assert.ok(reminder?.includes("versão anterior"), reminder);
  const tables = tablesOf(JSON.parse(repository("HIDE/Localizable.xcstrings")) as Catalog);
  assert.ok(tables.en[reminder!].includes("HIDE 4.x") && tables.en[reminder!] !== reminder);
  assert.ok(tables.es[reminder!].includes("HIDE 4.x") && tables.es[reminder!] !== reminder);
});

test("only an image without a message says more than the Mac", () => {
  for (const code of engineCodes().values()) {
    if (code !== "NO_PAYLOAD") assert.equal(explanation(code).length, 1, code);
  }
});

// hide-pc refuses a HEIC cover with a code of its own (ADR-0007): the PC does not open HEIC.
test("a HEIC photo says it has to be converted first", () => {
  const [text] = explanation("HEIC_UNSUPPORTED");
  assert.ok(text?.includes("HEIC") && text.includes("JPEG ou PNG"), text);
  assert.ok(repository("crates/hide-pc/src/cover.rs").includes(`"HEIC_UNSUPPORTED"`), "hide-pc's code");
});

// The Mac's code_explanation (sections/add_contact.rs): the name the code is saved under.
test("a code already saved says under which name, as on the Mac", () => {
  const add = repository("crates/hide-app/src/sections/add_contact.rs");
  assert.ok(add.includes(`tr("Este código já está guardado como «%@».")`), "the Mac's text");
  assert.deepEqual(refusal({ code: "DUPLICATE_CONTACT", savedAs: "Rui" }), [
    "Este código já está guardado como «%@».",
    "Rui",
  ]);
  // Without the name, as when the contacts could not be read again, the engine's text.
  assert.deepEqual(refusal({ code: "DUPLICATE_CONTACT", savedAs: null }), [
    "Este código já está guardado como contacto.",
  ]);
  assert.deepEqual(refusal({ code: "OWN_CODE", savedAs: null }), ["Este é o seu próprio código."]);
});

// A file that never reached the engine, as on the Mac, which shows INVALID_IMAGE's text.
test("a code the engine does not have says the image did not open", () => {
  assert.deepEqual(explanation("UNREADABLE_FILE"), explanation("INVALID_IMAGE"));
});
