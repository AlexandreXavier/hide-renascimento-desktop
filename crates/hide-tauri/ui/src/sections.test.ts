// The three sections of the window and the keys that choose them, as SectionsUITests of the Mac
// has them with ⌘ (here Ctrl). Run with `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  actionForMenuItem,
  actionForShortcut,
  commandForShortcut,
  sections,
  sectionForShortcut,
  sectionNextTo,
} from "./sections.ts";

const key = (code: string, modifiers: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) => ({
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...modifiers,
});

test("the window has Ocultar, Extrair and Contactos, in that order", () => {
  assert.deepEqual(sections, ["ocultar", "extrair", "contactos"]);
});

test("Ctrl and a number choose a section", () => {
  assert.equal(sectionForShortcut(key("Digit2", { ctrlKey: true })), "extrair");
  assert.equal(sectionForShortcut(key("Digit3", { ctrlKey: true })), "contactos");
  assert.equal(sectionForShortcut(key("Digit1", { ctrlKey: true })), "ocultar");
});

test("the numbers of the numeric keypad choose them too", () => {
  assert.equal(sectionForShortcut(key("Numpad2", { ctrlKey: true })), "extrair");
});

// The physical key, not the character: on a French keyboard the key of 1 types «&».
test("the key is the one where 1, 2 and 3 are, whatever the keyboard's layout", () => {
  assert.equal(sectionForShortcut({ ...key("Digit1", { ctrlKey: true }), key: "&" }), "ocultar");
});

test("a number typed without Ctrl stays in the text", () => {
  assert.equal(sectionForShortcut(key("Digit1")), undefined);
});

// AltGr is Ctrl+Alt on Windows: Ctrl+Alt+2 types «@» on a Portuguese keyboard.
test("Ctrl with another modifier chooses nothing", () => {
  assert.equal(sectionForShortcut(key("Digit2", { ctrlKey: true, altKey: true })), undefined);
  assert.equal(sectionForShortcut(key("Digit2", { ctrlKey: true, shiftKey: true })), undefined);
  assert.equal(sectionForShortcut(key("Digit2", { ctrlKey: true, metaKey: true })), undefined);
});

test("there is no fourth section", () => {
  assert.equal(sectionForShortcut(key("Digit4", { ctrlKey: true })), undefined);
  assert.equal(sectionForShortcut(key("KeyO", { ctrlKey: true })), undefined);
});

// The arrows move between the tabs, as a screen reader expects of a tab list.
test("the arrows, Home and End move between the sections' tabs", () => {
  assert.equal(sectionNextTo("ocultar", "ArrowRight"), "extrair");
  assert.equal(sectionNextTo("contactos", "ArrowRight"), "ocultar");
  assert.equal(sectionNextTo("ocultar", "ArrowLeft"), "contactos");
  assert.equal(sectionNextTo("extrair", "Home"), "ocultar");
  assert.equal(sectionNextTo("extrair", "End"), "contactos");
  assert.equal(sectionNextTo("extrair", "Enter"), undefined);
});

// Ctrl+O opens an image and Ctrl+V pastes one, in the section shown, as ⌘O and ⌘V on the Mac.
test("Ctrl+O opens and Ctrl+V pastes", () => {
  assert.equal(commandForShortcut(key("KeyO", { ctrlKey: true })), "abrir");
  assert.equal(commandForShortcut(key("KeyV", { ctrlKey: true })), "colar");
});

test("O and V without Ctrl, or with another modifier, are typed", () => {
  assert.equal(commandForShortcut(key("KeyO")), undefined);
  assert.equal(commandForShortcut(key("KeyV", { ctrlKey: true, shiftKey: true })), undefined);
  assert.equal(commandForShortcut(key("KeyV", { ctrlKey: true, altKey: true })), undefined);
  assert.equal(commandForShortcut(key("KeyX", { ctrlKey: true })), undefined);
  assert.equal(commandForShortcut(key("KeyS", { ctrlKey: true, shiftKey: true })), undefined);
});

// Ctrl+S saves the result of Ocultar and Ctrl+C copies it, as ⌘S and ⌘C on the Mac.
test("Ctrl+S saves and Ctrl+C copies", () => {
  assert.equal(commandForShortcut(key("KeyS", { ctrlKey: true })), "guardar");
  assert.equal(commandForShortcut(key("KeyC", { ctrlKey: true })), "copiar");
});

// The keys of the window are the menus' too (crates/hide-tauri/src/menu.rs): an item does what
// its key does.
test("a key gives a section, a command, or Ajuda with F1", () => {
  assert.deepEqual(actionForShortcut(key("Digit2", { ctrlKey: true })), { section: "extrair" });
  assert.deepEqual(actionForShortcut(key("KeyS", { ctrlKey: true })), { command: "guardar" });
  assert.equal(actionForShortcut(key("F1")), "ajuda");
  assert.equal(actionForShortcut(key("F1", { shiftKey: true })), undefined);
  assert.equal(actionForShortcut(key("KeyA")), undefined);
});

test("each item of the menus does what its key does", () => {
  assert.deepEqual(actionForMenuItem("abrir"), { command: "abrir" });
  assert.deepEqual(actionForMenuItem("guardar"), { command: "guardar" });
  assert.deepEqual(actionForMenuItem("ocultar"), { section: "ocultar" });
  assert.deepEqual(actionForMenuItem("extrair"), { section: "extrair" });
  assert.deepEqual(actionForMenuItem("contactos"), { section: "contactos" });
  assert.equal(actionForMenuItem("ajuda-da-hide"), "ajuda");
  assert.equal(actionForMenuItem("acerca"), "acerca");
  assert.equal(actionForMenuItem("colar"), undefined, "not an item of the menus");
});
