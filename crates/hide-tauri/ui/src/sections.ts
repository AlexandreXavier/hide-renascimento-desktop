// The three sections of the one window, as in HIDE para Mac, and the keys that choose them.

export const sections = ["ocultar", "extrair", "contactos"] as const;
export type Section = (typeof sections)[number];

/** What a keydown says about its key: KeyboardEvent has all of it. */
export interface Key {
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

/**
 * The section that Ctrl+1, Ctrl+2 or Ctrl+3 chooses, or none. The key is the physical one (its
 * code), so that it is the same on every keyboard layout; Ctrl+Alt is AltGr on Windows, and types.
 */
export function sectionForShortcut(key: Key): Section | undefined {
  if (!key.ctrlKey || key.altKey || key.shiftKey || key.metaKey) return undefined;
  const number = /^(?:Digit|Numpad)([1-9])$/.exec(key.code)?.[1];
  return number === undefined ? undefined : sections[Number(number) - 1];
}

/**
 * What the section shown does for a key: open an image (Ctrl+O), paste one (Ctrl+V), and, for
 * the result of Ocultar, save it (Ctrl+S) or copy it (Ctrl+C).
 */
export type Command = "abrir" | "colar" | "guardar" | "copiar";

/** The command a key with Ctrl gives, or none. The key is the physical one, as for the sections. */
export function commandForShortcut(key: Key): Command | undefined {
  if (!key.ctrlKey || key.altKey || key.shiftKey || key.metaKey) return undefined;
  switch (key.code) {
    case "KeyO":
      return "abrir";
    case "KeyV":
      return "colar";
    case "KeyS":
      return "guardar";
    case "KeyC":
      return "copiar";
    default:
      return undefined;
  }
}

/** The section whose tab an arrow, Home or End moves to from `section`'s, or none. */
export function sectionNextTo(section: Section, key: string): Section | undefined {
  const index = sections.indexOf(section);
  switch (key) {
    case "ArrowRight":
      return sections[(index + 1) % sections.length];
    case "ArrowLeft":
      return sections[(index + sections.length - 1) % sections.length];
    case "Home":
      return sections[0];
    case "End":
      return sections[sections.length - 1];
    default:
      return undefined;
  }
}
