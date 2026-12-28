import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("reports: explicit selection, cancellable export, recovery gate and honest failure", async () => {
  const dom = new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>", { url: "http://localhost/" });
  for (const name of ["window", "document", "location", "localStorage", "HTMLElement", "Event", "MouseEvent"]) {
    Object.defineProperty(globalThis, name, { value: dom.window[name], configurable: true });
  }
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  const server = await createServer({ server: { middlewareMode: true, ws: false }, appType: "custom" });
  let root, exportCalls = 0, restoreCalls = 0;
  let outcome = "cancel";
  const base = { total_bytes: 65, copied_bytes: 65, updated_at: 1700000000 };
  const rows = [
    { ...base, id: 8, status: "published", restore_candidate: true },
    { ...base, id: 7, status: "verified_unpublished", restore_candidate: false },
    { ...base, id: 6, status: "verified", restore_candidate: false },
  ];
  const api = {
    listReports: async () => rows,
    exportReport: async (id, format) => {
      assert.equal(id, 8); assert.equal(format, "json"); exportCalls++;
      return null;
    },
    restoreReport: async id => {
      assert.equal(id, 8); restoreCalls++;
      return outcome === "cancel" ? null : { ...base, id: 9, status: outcome, restore_candidate: false };
    },
  };
  const button = text => [...document.querySelectorAll("button")].find(b => b.textContent.includes(text));
  const click = async el => {
    assert.ok(el, "Contrôle manquant");
    await act(async () => el.click());
  };
  try {
    const { NativeReports } = await server.ssrLoadModule("/src/stitch/NativeReports.tsx");
    root = createRoot(document.getElementById("root"));
    await act(async () => root.render(React.createElement(NativeReports, { api })));
    assert.equal(button("Exporter JSON").disabled, true, "sélection explicite obligatoire");
    await click(button("Non confirmés"));
    assert.equal(document.querySelectorAll("[data-report-row]").length, 2);
    assert.ok(button("RPT-0007")); assert.equal(button("RPT-0008"), undefined);
    await click(button("Tous (3)"));
    assert.equal(document.querySelectorAll("[data-report-row]").length, 3);
    await click(button("RPT-0007"));
    assert.equal(button("Vérifier et restaurer").disabled, true, "publication non confirmée");
    await click(button("RPT-0008"));
    assert.equal(button("Exporter JSON").disabled, false);
    await click(button("Exporter JSON"));
    assert.equal(exportCalls, 1);
    assert.ok(document.body.textContent.includes("Export annulé"));
    assert.equal(button("Vérifier et restaurer").disabled, true);
    await click(document.querySelector('input[type="checkbox"]'));
    assert.equal(button("Vérifier et restaurer").disabled, false);
    await click(button("Vérifier et restaurer"));
    assert.equal(restoreCalls, 1);
    assert.ok(document.body.textContent.includes("Restauration annulée"));
    assert.equal(button("Vérifier et restaurer").disabled, true, "nouvelle confirmation nécessaire");
    await click(document.querySelector('input[type="checkbox"]'));
    outcome = "failed";
    await click(button("Vérifier et restaurer"));
    assert.ok(document.body.textContent.includes("Restauration non confirmée"));
    assert.ok(!document.body.textContent.includes("Nouvelle copie de restauration vérifiée et publiée"));
    await click(button("RPT-0008"));
    await click(document.querySelector('input[type="checkbox"]'));
    outcome = "published";
    await click(button("Vérifier et restaurer"));
    assert.equal(restoreCalls, 3);
    assert.ok(document.body.textContent.includes("Nouvelle copie de restauration vérifiée et publiée"));
    await act(async () => root.render(React.createElement(NativeReports, { api: null, demo: true, key: "demo" })));
    await click(button("RPT-0008"));
    assert.ok(document.body.textContent.includes("Aperçu fictif"));
    assert.equal(button("Exporter JSON").disabled, true);
    assert.equal(button("Vérifier et restaurer").disabled, true);

    // Exercise the real application route, not only the isolated component.
    const { default: App } = await server.ssrLoadModule("/src/App.tsx");
    await act(async () => { location.hash = "/rapports"; root.render(React.createElement(App, { key: "app-native", adapter: { listVolumes: async () => [], reportsApi: api } })); });
    assert.ok(document.querySelector("h1").textContent.includes("Rapports et restauration"));
    assert.equal(document.querySelector('nav a[aria-current="page"]').getAttribute("href"), "#/rapports");
    assert.ok(document.querySelector("header").textContent.includes("Données natives"));
    assert.equal(document.querySelectorAll("[data-report-row]").length, 3);
    await click(button("RPT-0006"));
    const uncertain = document.querySelector('[data-report-row="6"]');
    const refused = document.querySelector('[data-report-row="7"]');
    assert.equal(button("Vérifier et restaurer").disabled, true);
    assert.equal(restoreCalls, 3, "publication indéterminée sans relance ni restauration");
    assert.match(uncertain.textContent, /Contenu vérifié, publication non confirmée/);
    assert.doesNotMatch(uncertain.textContent, /publication refusée|copie publiée/i);
    assert.match(refused.textContent, /Publication refusée/);
    await act(async () => root.render(React.createElement(App, { key: "app-demo", adapter: null })));
    assert.ok(document.querySelector("header").textContent.includes("Données fictives"));
    assert.equal(button("Exporter JSON").disabled, true);
  } finally {
    if (root) await act(async () => root.unmount());
    await server.close(); dom.window.close();
  }
});
