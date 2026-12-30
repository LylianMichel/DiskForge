import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

const tauriRoot = new URL("../../src-tauri/", import.meta.url);

async function validateBitmap(path, width, height) {
  const bytes = await readFile(new URL(path, tauriRoot));
  assert.ok(bytes.length >= 54);
  assert.equal(bytes.subarray(0, 2).toString("ascii"), "BM");
  assert.equal(bytes.readUInt32LE(2), bytes.length);
  assert.equal(bytes.readUInt32LE(10), 54);
  assert.equal(bytes.readUInt32LE(14), 40);
  assert.equal(bytes.readInt32LE(18), width);
  assert.equal(bytes.readInt32LE(22), height);
  assert.equal(bytes.readUInt16LE(26), 1);
  assert.equal(bytes.readUInt16LE(28), 24);
  assert.equal(bytes.readUInt32LE(30), 0);
  const stride = Math.ceil(width * 3 / 4) * 4;
  assert.equal(bytes.length, 54 + stride * height);
}

test("NSIS wizard branding references opaque 24-bit bitmaps at supported sizes", async () => {
  const config = JSON.parse(await readFile(new URL("tauri.conf.json", tauriRoot), "utf8"));
  const nsis = config.bundle.windows.nsis;
  assert.equal(nsis.headerImage, "installer-art/header.bmp");
  assert.equal(nsis.sidebarImage, "installer-art/sidebar.bmp");
  await validateBitmap(nsis.headerImage, 150, 57);
  await validateBitmap(nsis.sidebarImage, 164, 314);
});
