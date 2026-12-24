import assert from "node:assert/strict";
import { test } from "node:test";
import { createServer } from "vite";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";

test("HomeCloud aperçu dormant distingue vide, refus, hors-ligne et masque données précédentes", async () => {
  const server = await createServer({
    cacheDir: ".homecloud-local/vite-preview-cache",
    server: { middlewareMode: true, ws: false },
    appType: "custom",
  });
  const fixtures = [
    { id: "fixture-file", label: "fixture-confidential.txt", sizeBytes: 0 },
    { id: "fixture-unknown", label: "fixture-unknown.txt", sizeBytes: null },
  ];
  try {
    const { HomeCloudFilesPreview } = await server.ssrLoadModule("/src/features/homecloud/HomeCloudFilesPreview.tsx");
    const render = (view) => renderToStaticMarkup(React.createElement(HomeCloudFilesPreview, { view }));
    const ready = render({ kind: "ready", entries: fixtures });
    assert.match(ready, /fixture-confidential\.txt/);
    assert.match(ready, /0 octets/);
    assert.match(ready, /Inconnue/);
    for (const [kind, message] of [
      ["offline", "Volume distant indisponible."], ["refused", "Accès refusé."],
      ["unavailable", "Métadonnées indisponibles."], ["empty", "Ce dossier est vide."],
    ]) {
      const result = render({ kind, entries: fixtures });
      assert.ok(result.includes(message));
      assert.doesNotMatch(result, /fixture-confidential|fixture-unknown|<table/);
      assert.match(result, /module distant désactivé/);
    }
  } finally {
    await server.close();
  }
});
