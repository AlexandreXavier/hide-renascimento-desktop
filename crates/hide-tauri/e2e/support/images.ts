// Images the UI tests make for themselves, in a folder of their own that they remove: a photo as a
// PNG, as a camera or a screenshot gives one, and a HEIC as an iPhone takes them.
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { crc32, deflateSync } from "node:zlib";

/** A new folder for one file of tests, and how to remove it. */
export function testFolder(): { folder: string; remove: () => void } {
  const folder = mkdtempSync(path.join(tmpdir(), "hide-ui-"));
  return { folder, remove: () => rmSync(folder, { recursive: true, force: true }) };
}

function chunk(type: string, data: Buffer): Buffer {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

/** A photo of `width` × `height` as a PNG in `folder`: a gentle pattern, as a photo has. */
export function photo(folder: string, width: number, height: number): string {
  const rows: Buffer[] = [];
  for (let y = 0; y < height; y++) {
    const row = Buffer.alloc(1 + width * 3);
    for (let x = 0; x < width; x++) {
      row[1 + x * 3] = Math.floor((x * 255) / width);
      row[2 + x * 3] = Math.floor((y * 255) / height);
      row[3 + x * 3] = ((x * 7 + y * 13) % 64) + 96;
    }
    rows.push(row);
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8; // bits per channel
  header[9] = 2; // RGB
  const file = path.join(folder, `fotografia-${width}x${height}.png`);
  writeFileSync(
    file,
    Buffer.concat([
      Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
      chunk("IHDR", header),
      chunk("IDAT", deflateSync(Buffer.concat(rows))),
      chunk("IEND", Buffer.alloc(0)),
    ]),
  );
  return file;
}

/** The start of a HEIC photo, as an iPhone writes them: its ftyp box names the HEIC brands. */
export function heic(folder: string): string {
  const ftyp = Buffer.concat([
    Buffer.from([0, 0, 0, 24]),
    Buffer.from("ftypheic", "latin1"),
    Buffer.alloc(4),
    Buffer.from("mif1heic", "latin1"),
  ]);
  const file = path.join(folder, "IMG_0001.HEIC");
  writeFileSync(file, Buffer.concat([ftyp, Buffer.from([0, 0, 0, 8]), Buffer.from("meta", "latin1")]));
  return file;
}
