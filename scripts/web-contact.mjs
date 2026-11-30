#!/usr/bin/env node
// Has the HIDE web save a code as a contact, as a person does when they open
// the link somebody shared. Prints `{ publicKey, code }` for the contact the
// web saved, with the code as the web writes it, or `{ error }`.
//
//   node scripts/web-contact.mjs <path to a hide-web checkout> <code, link or text containing one>
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [checkout, text] = process.argv.slice(2);
if (!checkout || !text) { console.error('Usage: node scripts/web-contact.mjs <path to a hide-web checkout> <code or link>'); process.exit(2); }

const helpers = await import(pathToFileURL(join(resolve(checkout), 'tests/helpers.mjs')));
const { identity } = helpers.loadApp();
helpers.device().use();

try {
  const { publicKey } = identity.add(text, 'Do Mac');
  console.log(JSON.stringify({ publicKey, code: identity.codeOf(publicKey) }));
} catch (error) {
  console.log(JSON.stringify({ error: error.code || String(error) }));
}
