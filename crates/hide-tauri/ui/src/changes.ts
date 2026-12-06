// What changed in one part of the window that others show, as the Mac's changes.rs announces it:
// the identity created (in «O meu código», in the verification of a contact or, later, in Ocultar),
// and the contacts saved, renamed, verified, given a new code or removed.

export type Change = "identidade" | "contactos";

/** For a contact given a new code: the code it had and the one it has now. */
export interface CodeReplaced {
  from: string;
  to: string;
}

const changes = new EventTarget();

/** Tells every part watching `change` that it happened. */
export function announce(change: Change, replaced?: CodeReplaced) {
  changes.dispatchEvent(new CustomEvent(change, { detail: replaced }));
}

/** Runs `react` each time `change` happens, with the codes when a contact was given a new one. */
export function watch(change: Change, react: (replaced?: CodeReplaced) => void) {
  changes.addEventListener(change, (event) => react((event as CustomEvent<CodeReplaced | undefined>).detail));
}
