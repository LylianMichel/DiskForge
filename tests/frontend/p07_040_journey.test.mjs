import assert from "node:assert/strict";
import { test } from "node:test";
import { createHash } from "node:crypto";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

// Real renderer navigation on an injected adapter, not actual Windows native UI.
// The independent Rust P07-040 test checks the actual scanner/copy services.
test("P07-040 : repérer, décider, copier après sélection séparée, consulter le journal", async () => {
  const dom = new JSDOM("<!doctype html><div id='root'></div>", { url: "http://localhost/#/doublons" });
  for (const name of ["window", "document", "location", "localStorage", "HTMLElement", "Event", "MouseEvent"]) {
    Object.defineProperty(globalThis, name, { value: dom.window[name], configurable: true });
  }
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  const server = await createServer({ server: { middlewareMode: true, ws: false }, appType: "custom" });
  let root;
  let reviews = 0, selections = 0, published = null;
  const sha256 = createHash("sha256").update("diskforge-fixture-A").digest("hex");
  const source = "X:\\Fixture\\preuve-a.txt";
  const destination = "Y:\\Fixture\\preuve-a.txt";
  const record = {
    id: 40, source, destination, status: "published", total_bytes: 19, copied_bytes: 19,
    sha256, partial_name: null, error: null, updated_at: 1700000000,
  };
  const duplicateSummary = {
    job_id: 40, scan_id: 40, status: "completed", complete: true, candidate_count: 3,
    hashed_count: 3, group_count: 1, issue_count: 0, issues: [],
  };
  const api = {
    listVolumes: async () => [],
    chooseAndStart: async () => ({ scan_id: 40, root: "X:\\Fixture" }),
    snapshot: async id => {
      assert.equal(id, 40);
      return { scan_id: 40, root: "X:\\Fixture", status: "completed", complete: true,
        entry_count: 3, file_count: 3, logical_bytes: 57, allocated_bytes: null,
        issue_count: 0, issues: [], entries: [] };
    },
    files: async (id, sort, page) => ({ scan_id: id, total: 0, page, page_size: 100, files: [] }),
    startDuplicates: async id => {
      assert.equal(id, 40);
      return { ...duplicateSummary, status: "running" };
    },
    duplicateSummary: async id => {
      assert.equal(id, 40);
      return duplicateSummary;
    },
    duplicateGroups: async (id, page) => ({
      job_id: id, total: 1, page, page_size: 20,
      groups: [{ group_index: 0, size: 19, sha256, path_count: 2, decision: null }],
    }),
    duplicatePaths: async (id, group, page) => ({
      job_id: id, group_index: group, total: 2, page, page_size: 50,
      paths: [source, "X:\\Fixture\\preuve-b.txt"],
    }),
    reviewGroup: async (id, group, index, confirmed) => {
      assert.deepEqual([id, group, index, confirmed], [40, 0, 0, true]);
      reviews++;
      return { group_index: 0, keep_index: 0 };
    },
    chooseTransfer: async (...args) => {
      assert.equal(args.length, 0, "renderer does not supply paths");
      selections++;
      if (selections === 1) return null;
      if (selections === 2) {
        published = record;
        return record;
      }
      throw "Destination refusée : entity already exists";
    },
    transferStatus: async () => published,
    transferHistory: async () => published ? [published] : [],
  };
  const view = () => document.body.textContent;
  const button = label => [...document.querySelectorAll("button")].find(b => b.textContent.includes(label));
  const click = async label => {
    const b = button(label);
    assert.ok(b, "Bouton absent : " + label);
    assert.equal(b.disabled, false);
    await act(async () => b.click());
  };
  const navigate = async route => {
    await act(async () => {
      location.hash = "/" + route;
      window.dispatchEvent(new Event("hashchange"));
    });
  };
  try {
    const { default: App } = await server.ssrLoadModule("/src/App.tsx");
    root = createRoot(document.getElementById("root"));
    await act(async () => root.render(React.createElement(App, { adapter: api })));
    assert.equal(button("Vérifier les doublons").disabled, true);
    await click("Analyser un dossier");
    await click("Vérifier les doublons");
    await click("Groupe 1");
    assert.ok(view().includes(source));
    assert.ok(view().includes("preuve-b.txt"));
    assert.ok(!view().includes("different.txt"));
    assert.equal(button("Valider le groupe").disabled, true);
    await act(async () => document.querySelector('input[type="radio"]').click());
    assert.equal(button("Valider le groupe").disabled, true);
    await act(async () => document.querySelector('input[type="checkbox"]').click());
    await click("Valider le groupe");
    assert.equal(reviews, 1);
    assert.equal(selections, 0, "review does not trigger a transfer");
    await navigate("transfert");
    await click("Choisir un fichier");
    assert.equal(selections, 1);
    assert.equal(published, null);
    assert.ok(!view().includes("Copie vérifiée et publiée"));
    await click("Choisir un fichier");
    assert.equal(selections, 2);
    assert.ok(view().includes("Copie vérifiée et publiée"));
    assert.ok(view().includes(sha256));
    assert.ok(view().includes("n’a pas été supprimé"));
    await click("Choisir un fichier");
    assert.equal(selections, 3);
    assert.ok(view().includes("Destination refusée"));
    await navigate("historique");
    assert.ok(view().includes("Journal local"));
    assert.ok(view().includes("Copie vérifiée et publiée"));
    assert.ok(view().includes(sha256));
  } finally {
    if (root) await act(async () => root.unmount());
    await server.close();
    dom.window.close();
  }
});
