import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";

// Exercise the actual validators without a native bridge or a Vite server.
const source = readFileSync(new URL("../../src/stitch/fileForgeSearchApi.ts", import.meta.url), "utf8");
const js = stripTypeScriptTypes(source).replace("@tauri-apps/api/core",
  "data:text/javascript,export function invoke(){throw Error('IPC disabled')}");
const { checkSearchPage, checkDirectories } = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));
const scope = { root_id: "root-1", scan_id: 7, revision: 2 };

for (const [kind, limit, validate] of [["files", 100, checkSearchPage], ["directories", 50, checkDirectories]]) {
  const make = (total, count, page = 1, page_size = limit) => {
    const meta = { total, page, page_size };
    return kind === "files"
      ? { scope, page: { ...meta, scan_id: 7, files: Array.from({length: count}, (_, i) => ({path: "file"+i, size: 0, mtime: null})) } }
      : { scope, ...meta, items: Array.from({length: count}, (_, index) => ({index, display_path: "dir"+index, excluded: false})) };
  };
  test(kind + " missing last row", () => {
    assert.throws(() => validate(make(limit + 1, 0), scope, 1));
  });
  test(kind + " complete, partial and empty boundaries", () => {
    for (const [total, count, page] of [[2*limit, limit, 1], [limit+1, 1, 1], [0, 0, 0], [limit, 0, 1]]) {
      const response = make(total, count, page);
      assert.equal(validate(response, scope, page), response);
    }
    const beyond = () => validate(make(1, 0), scope, 1);
    if (kind === "files") assert.doesNotThrow(beyond);
    else assert.throws(beyond);
  });
  test(kind + " short, oversized or inconsistent page", () => {
    for (const response of [make(3*limit, limit-1), make(limit+2, 1), make(limit+1, 2),
      make(limit+1, 1, 0), make(limit+1, 1, 1, limit-1), make(-1, 0),
      {...make(limit+1, 1), scope: {...scope, revision: 1}}]) {
      assert.throws(() => validate(response, scope, 1));
    }
  });
  test(kind + " invalid offsets", () => {
    for (const page of [-1, 0.5, Number.MAX_SAFE_INTEGER]) {
      assert.throws(() => validate(make(0, 0, page), scope, page));
    }
  });
}
