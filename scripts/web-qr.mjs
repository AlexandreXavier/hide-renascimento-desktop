#!/usr/bin/env node
// Has the HIDE web draw a text as the QR of «O meu código», with the library and the settings its
// page uses. Prints `{ dark, modules }`: the colour of the dark modules, and one string of 0 and 1
// per row of modules, without the quiet zone of 4 the page adds.
//
//   node scripts/web-qr.mjs <path to a hide-web checkout> <text>
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [checkout, text] = process.argv.slice(2);
if (!checkout || !text) { console.error('Usage: node scripts/web-qr.mjs <path to a hide-web checkout> <text>'); process.exit(2); }

const helpers = await import(pathToFileURL(join(resolve(checkout), 'tests/helpers.mjs')));
helpers.loadApp();

const qr = globalThis.HideVendor.qrcode(0, 'M');
qr.addData(text);
qr.make();
const count = qr.getModuleCount();
const modules = Array.from({ length: count }, (_, row) =>
  Array.from({ length: count }, (_, column) => (qr.isDark(row, column) ? '1' : '0')).join(''));
console.log(JSON.stringify({ dark: '#1c1917', modules }));
