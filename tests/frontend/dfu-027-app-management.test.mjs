import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { createServer } from "vite";
import React, { act } from "react";
import { createRoot } from "react-dom/client";

test("DFU-027 contrat fixe, confirmation et refus", async () => {
  const { transitionManagement, reviewedSettingsDraft, isSettingsHandoffDraft } = await import("../../src/stitch/applicationManagement.ts");
  assert.equal(transitionManagement("disabled", "review", "confirm"), "idle");
  assert.equal(reviewedSettingsDraft("disabled", "simulated"), null);
  const idle = transitionManagement("fixture", "idle", "confirm");
  assert.equal(idle, "idle");
  assert.equal(reviewedSettingsDraft("fixture", idle), null);
  const review = transitionManagement("fixture", idle, "prepare");
  assert.equal(review, "review");
  assert.equal(reviewedSettingsDraft("fixture", review), null);
  const cancelled = transitionManagement("fixture", review, "cancel");
  assert.equal(cancelled, "cancelled");
  assert.equal(transitionManagement("fixture", cancelled, "confirm"), cancelled);
  assert.equal(reviewedSettingsDraft("fixture", cancelled), null);
  const again = transitionManagement("fixture", cancelled, "prepare");
  const confirmed = transitionManagement("fixture", again, "confirm");
  const draft = reviewedSettingsDraft("fixture", confirmed);
  assert.ok(isSettingsHandoffDraft(draft));
  assert.equal(draft.outcome, "simulation_only");
  assert.ok(Object.isFrozen(draft));
  assert.equal(isSettingsHandoffDraft({ ...draft, url: "file:///C:/test" }), false);
  assert.equal(isSettingsHandoffDraft({ ...draft, kind: "uninstall" }), false);
  assert.equal(isSettingsHandoffDraft({ ...draft, command: "uninstaller" }), false);
  assert.equal(isSettingsHandoffDraft({ ...draft, outcome: "launched" }), false);
  assert.equal(isSettingsHandoffDraft({ ...draft, get scope() { throw new Error("never invoked"); } }), false);
});

test("DFU-027 maquette DOM désactivée, annulation et confirmation sans lancement", async () => {
  const dom = new JSDOM("<!doctype html><html><body><div id='root'></div></body></html>", { url: "http://localhost/" });
  for (const name of ["window", "document", "location", "localStorage", "HTMLElement", "Event", "MouseEvent", "KeyboardEvent"]) {
    Object.defineProperty(globalThis, name, { value: dom.window[name], configurable: true });
  }
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  let externalInvocations = 0;
  Object.defineProperty(dom.window, "__TAURI_INTERNALS__", {
    value: { invoke: () => { externalInvocations++; throw Error("IPC interdit"); } },
    configurable: true,
  });
  dom.window.open = () => { externalInvocations++; throw Error("launch interdit"); };
  const server = await createServer({ server: { middlewareMode: true, ws: false }, appType: "custom" });
  let root;
  const button = (text) => [...document.querySelectorAll("button")].find((b) => b.textContent === text);
  const click = async (label) => {
    const target = button(label);
    assert.ok(target && !target.disabled);
    await act(async () => target.click());
  };
  try {
    const { ApplicationManagementPreview } = await server.ssrLoadModule("/src/stitch/ApplicationManagementPreview.tsx");
    root = createRoot(document.getElementById("root"));
    await act(async () => root.render(React.createElement(ApplicationManagementPreview)));
    assert.ok(document.body.textContent.includes("Option indisponible"));
    assert.equal(button("Préparer l’ouverture des Paramètres").disabled, true);
    assert.equal(document.querySelector("[role=dialog]"), null);
    await act(async () => root.render(React.createElement(ApplicationManagementPreview, { mode: "fixture" })));
    assert.ok(document.body.textContent.includes("Données fictives"));
    await click("Préparer l’ouverture des Paramètres");
    assert.equal(document.activeElement, button("Annuler"));
    await act(async () => button("Annuler").dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
    assert.equal(document.querySelector("[role=dialog]"), null);
    assert.ok(document.body.textContent.includes("annulée"));
    assert.equal(document.activeElement, button("Préparer l’ouverture des Paramètres"));
    await click("Préparer l’ouverture des Paramètres");
    await click("Annuler");
    assert.equal(document.querySelector("[role=dialog]"), null);
    await click("Préparer l’ouverture des Paramètres");
    await click("Confirmer la simulation");
    assert.ok(document.body.textContent.includes("Aucun lancement effectué"));
    assert.equal(document.querySelector("[role=dialog]"), null);
    assert.equal(externalInvocations, 0);
    await click("Préparer l’ouverture des Paramètres");
    await act(async () => root.render(React.createElement(ApplicationManagementPreview, { mode: "disabled" })));
    assert.equal(document.querySelector("[role=dialog]"), null);
    assert.equal(button("Préparer l’ouverture des Paramètres").disabled, true);
    assert.equal(externalInvocations, 0);
  } finally {
    if (root) await act(async () => root.unmount());
    await server.close();
    dom.window.close();
  }
});
