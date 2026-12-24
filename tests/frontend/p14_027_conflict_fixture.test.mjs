import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import path from "node:path";
import { mountConflictFixture } from "./support/syncforge_conflicts/conflict_fixture_view.mjs";

// Use previously installed project dependency. No package install or network.
const require = process.env.DFU_TEST_NODE_MODULES
  ? createRequire(path.join(process.env.DFU_TEST_NODE_MODULES, "package.json"))
  : createRequire(import.meta.url);
const { JSDOM } = require("jsdom");

function fixture(scenario = "conflict") {
  const dom = new JSDOM("<!doctype html><main id='root'></main>", {
    url: "https://fixture.invalid/",
  });
  // An accidental transport attempt is a test failure; jsdom does not load external resources.
  for (const name of ["fetch", "WebSocket", "XMLHttpRequest"]) {
    Object.defineProperty(dom.window, name, {
      value: () => { throw new Error("transport interdit dans la fixture"); },
    });
  }
  const doc = dom.window.document;
  mountConflictFixture(doc, doc.querySelector("#root"), scenario);
  return { dom, doc, status: () => doc.querySelector("[role=status]").textContent };
}

test("trois versions, choix non précoché, aucune action de suppression", () => {
  const f = fixture();
  try {
    assert.equal(f.doc.querySelectorAll("li").length, 3);
    for (const label of ["Base commune", "Appareil fictif A", "Appareil fictif B"]) {
      assert.match(f.doc.body.textContent, new RegExp(label));
    }
    assert.equal(f.doc.querySelector("input:checked"), null);
    assert.ok(f.doc.querySelector("button").disabled);
    assert.match(f.doc.body.textContent, /Suppression distante désactivée/);
    assert.equal(f.doc.querySelectorAll("button").length, 2);
    assert.equal(f.doc.querySelector("legend").textContent, "Choisir une décision de simulation");
  } finally { f.dom.window.close(); }
});

test("choix recommandé explicite mis en mémoire et annulation possible", () => {
  const f = fixture();
  try {
    const choice = f.doc.getElementById("fixture-choice-0");
    const confirm = f.doc.querySelector("button");
    const cancel = f.doc.querySelectorAll("button")[1];
    choice.click();
    assert.equal(confirm.disabled, false);
    assert.match(f.status(), /aucun effet/);
    cancel.click();
    assert.match(f.status(), /annulée.*0 opération exécutée/);
    assert.ok(confirm.disabled && choice.disabled);
    confirm.click();
    assert.match(f.status(), /annulée/);
    assert.equal(f.doc.activeElement.getAttribute("role"), "status");
  } finally { f.dom.window.close(); }
});

test("validation n'exécute rien et n'écrase pas les versions affichées", () => {
  const f = fixture();
  try {
    f.doc.getElementById("fixture-choice-0").click();
    f.doc.querySelector("button").click();
    assert.match(f.status(), /conserver les deux.*0 opération exécutée/);
    assert.equal(f.doc.querySelectorAll("li").length, 3);
    assert.ok(f.doc.querySelector("button").disabled);
    assert.equal(f.dom.window.localStorage.length, 0);
  } finally { f.dom.window.close(); }
});

test("reporter donne une confirmation non opérationnelle", () => {
  const f = fixture();
  try {
    f.doc.getElementById("fixture-choice-1").click();
    f.doc.querySelector("button").click();
    assert.match(f.status(), /reportée.*0 opération exécutée/);
  } finally { f.dom.window.close(); }
});

test("vide, erreur et inconnu ne permettent aucune décision", () => {
  for (const [scenario, label] of [["empty", /Aucun conflit/], ["error", /Erreur simulée/], ["unknown", /indisponibles/]]) {
    const f = fixture(scenario);
    try {
      assert.match(f.status(), label);
      assert.equal(f.doc.querySelectorAll("button, input").length, 0);
    } finally { f.dom.window.close(); }
  }
});

test("scénario non reconnu refusé", () => {
  const dom = new JSDOM("<main></main>");
  try {
    assert.throws(() => mountConflictFixture(dom.window.document, dom.window.document.querySelector("main"), "not-fixture"), /inconnu/);
  } finally { dom.window.close(); }
});
