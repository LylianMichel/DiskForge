// Isolated DOM fixture, not a component registered in the desktop app.
// No imports, IPC, fetch, storage, filesystem, transport, or operation callbacks.
const SCENARIOS = Object.freeze(["conflict", "empty", "error", "unknown"]);
const VERSIONS = Object.freeze([
  Object.freeze({ side: "Base commune", version: "fixture-v1", bytes: 18 }),
  Object.freeze({ side: "Appareil fictif A", version: "fixture-a2", bytes: 20 }),
  Object.freeze({ side: "Appareil fictif B", version: "fixture-b2", bytes: 21 }),
]);
const CHOICES = Object.freeze(["keep-both", "review-later"]);
function node(doc, name, text, attributes = {}) {
  const element = doc.createElement(name);
  if (text !== undefined) element.textContent = text;
  for (const [k, v] of Object.entries(attributes)) element.setAttribute(k, v);
  return element;
}

export function mountConflictFixture(document, root, scenario = "conflict") {
  if (!SCENARIOS.includes(scenario)) throw new Error("Scénario fictif inconnu");
  root.replaceChildren();
  const panel = node(document, "section", undefined, { "aria-labelledby": "conflict-title" });
  panel.append(node(document, "h1", "Conflits SyncForge", { id: "conflict-title" }));
  panel.append(node(document, "p", "Simulation uniquement · aucun fichier ni accès réseau."));
  const status = node(document, "p", "", { role: "status", "aria-live": "polite", tabindex: "-1" });
  panel.append(status);
  if (scenario !== "conflict") {
    const labels = {
      empty: "Aucun conflit dans cette fixture.",
      error: "Erreur simulée : observation refusée.",
      unknown: "Données indisponibles : aucune décision proposée.",
    };
    status.textContent = labels[scenario];
    root.append(panel);
    return;
  }
  status.textContent = "Les deux versions doivent être conservées. Aucune action déclenchée.";
  const list = node(document, "ul", undefined, { "aria-label": "Versions fictives" });
  for (const v of VERSIONS) {
    const li = node(document, "li");
    li.append(node(document, "h2", v.side));
    li.append(node(document, "p", `${v.version} · ${v.bytes} octets simulés`));
    list.append(li);
  }
  panel.append(list);
  panel.append(node(document, "p", "Suppression distante désactivée. Aucun écrasement proposé."));
  const group = node(document, "fieldset");
  group.append(node(document, "legend", "Choisir une décision de simulation"));
  const confirm = node(document, "button", "Valider la proposition fictive", { type: "button", disabled: "" });
  const cancel = node(document, "button", "Annuler la proposition", { type: "button" });
  let choice = null;
  let finalized = false;
  const inputs = [];
  for (const [index, val] of CHOICES.entries()) {
    const label = node(document, "label", undefined, { for: `fixture-choice-${index}` });
    const input = node(document, "input", undefined, {
      type: "radio", name: "fixture-decision", id: `fixture-choice-${index}`, value: val,
    });
    input.addEventListener("change", () => {
      if (finalized || !input.checked || !CHOICES.includes(input.value)) return;
      choice = input.value;
      confirm.disabled = false;
      status.textContent = "Choix fictif sélectionné ; aucun effet avant, pendant ou après validation.";
    });
    inputs.push(input);
    label.append(input, document.createTextNode(val === "keep-both" ? "Conserver les deux (recommandé)" : "Revoir plus tard"));
    group.append(label);
  }
  panel.append(group, confirm, cancel);
  function lockChoices() {
    finalized = true;
    choice = null;
    confirm.disabled = true;
    for (const input of inputs) input.disabled = true;
    status.focus();
  }
  confirm.addEventListener("click", () => {
    if (finalized || !CHOICES.includes(choice)) return;
    status.textContent = choice === "keep-both"
      ? "Proposition fictive : conserver les deux. 0 opération exécutée."
      : "Proposition fictive reportée. 0 opération exécutée.";
    lockChoices();
  });
  cancel.addEventListener("click", () => {
    status.textContent = "Proposition annulée. Les deux versions restent intactes. 0 opération exécutée.";
    lockChoices();
    cancel.disabled = true;
  });
  root.append(panel);
}
