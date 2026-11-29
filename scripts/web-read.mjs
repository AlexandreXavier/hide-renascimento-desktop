#!/usr/bin/env node
// Has the HIDE web extract from images this repository wrote, as they are and
// after what a messaging app does to them. The answer for each image is what
// the web's own messages module gives, on a device with no identity.
//
//   node scripts/web-read.mjs <path to a hide-web checkout> [--as <secret key, hex>] <image.png>...
//
// With `--as`, the web extracts as the device holding that identity, which is
// how an addressed message is read; `sender` is then the code of who addressed it.
//
// Prints a JSON array, one entry per image: `direct`, `jpeg` by quality,
// `twice` (re-encoded, then re-encoded again) and `resized` (re-encoded at half
// the size). Each is `{ text }` or `{ error }`.
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [checkout, ...rest] = process.argv.slice(2);
const secretKey = rest[0] === '--as' ? rest[1] : null;
const images = secretKey ? rest.slice(2) : rest;
if (!checkout || !images.length) { console.error('Usage: node scripts/web-read.mjs <path to a hide-web checkout> [--as <secret key, hex>] <image.png>...'); process.exit(2); }
const web = resolve(checkout);

const helpers = await import(pathToFileURL(join(web, 'tests/helpers.mjs')));
if (!helpers.hasJpegCodec) { console.error('Pillow is missing: install it in the checkout\'s .venv or for python3, as the HIDE web JPEG tests need.'); process.exit(1); }
const { engine, messages } = helpers.loadApp();
helpers.device().use();
if (secretKey) localStorage.setItem('hide.identidade.v1', JSON.stringify({ secretKey, createdAt: '2026-01-01T00:00:00.000Z' }));

async function read(blob) {
  try {
    const found = await messages.extract(await engine.load(blob, { name: 'recebida.png' }));
    return found.sender ? { text: found.text, sender: found.sender.code } : { text: found.text };
  }
  catch (error) { return { error: error.code || String(error) }; }
}

const results = [];
for (const file of images) {
  const blob = new Blob([readFileSync(file)]);
  const jpeg = {};
  for (const quality of [50, 75, 90]) jpeg[quality] = await read(await helpers.throughJpeg(blob, { quality }));
  results.push({
    file,
    direct: await read(blob),
    jpeg,
    twice: await read(await helpers.throughJpeg(await helpers.throughJpeg(blob, { quality: 75 }), { quality: 60 })),
    resized: await read(await helpers.throughJpeg(blob, { quality: 75, scale: 0.5 })),
  });
}
console.log(JSON.stringify(results));
