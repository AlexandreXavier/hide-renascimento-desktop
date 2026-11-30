#!/usr/bin/env node
// Has the HIDE web read a contacts document this repository wrote, as if it
// were the one its browser keeps, and then save one more contact, verified.
// Prints `{ read, written }`: the contacts the web read, each `{ code, name,
// verified }` in the web's order, and the document the web wrote afterwards.
//
//   node scripts/web-contacts.mjs <path to a hide-web checkout> <contactos.json> <code to add> <name>
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [checkout, file, code, name] = process.argv.slice(2);
if (!checkout || !file || !code || !name) { console.error('Usage: node scripts/web-contacts.mjs <path to a hide-web checkout> <contactos.json> <code to add> <name>'); process.exit(2); }

const helpers = await import(pathToFileURL(join(resolve(checkout), 'tests/helpers.mjs')));
const { identity } = helpers.loadApp();
helpers.device().use();
localStorage.setItem('hide.contactos.v1', readFileSync(file, 'utf8'));

const read = identity.contacts().map(({ publicKey, name, verified }) => ({ code: identity.codeOf(publicKey), name, verified }));
const { publicKey } = identity.add(code, name);
identity.setVerified(publicKey, true);
console.log(JSON.stringify({ read, written: localStorage.getItem('hide.contactos.v1') }));
