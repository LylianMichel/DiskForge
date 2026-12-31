import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = path => readFileSync(new URL("../../" + path, import.meta.url), "utf8");
const config = read("tailwind.config.cjs");
const lock = JSON.parse(read("package-lock.json"));
const color = token => {
  const match = config.match(new RegExp("'" + token + "': '(#[0-9A-Fa-f]{6})'"));
  assert.ok(match, "Missing color token " + token);
  return match[1];
};
function luminance(hex) {
  return [1,3,5].map(i => parseInt(hex.slice(i,i+2),16) / 255)
    .map(v => v <= 0.04045 ? v / 12.92 : ((v+0.055)/1.055)**2.4)
    .reduce((sum,c,i) => sum + c*[0.2126,0.7152,0.0722][i],0);
}
function ratio(a,b) {
  const x = luminance(a), y = luminance(b);
  return (Math.max(x,y)+0.05)/(Math.min(x,y)+0.05);
}
const constant = (source, name) => {
  const match = source.match(new RegExp('const ' + name + '\\s*=\\s*"([^"]+)"'));
  assert.ok(match, "Missing class constant " + name);
  return match[1];
};
// Static token check only. The forms plugin v0.5.11 defaults placeholder
// color to gray.500 (Tailwind 3.4.17 #6B7280). A compiled/rendered GUI
// remains a separate acceptance check; do not infer native behaviour here.
const defaultPlaceholder = "#6B7280";
assert.equal(lock.packages["node_modules/@tailwindcss/forms"].version, "0.5.11");
assert.equal(lock.packages["node_modules/tailwindcss"].version, "3.4.17");
assert.ok(config.includes('require("@tailwindcss/forms")'));

function inputClasses(source, placeholder, name) {
  const attribute = placeholder === "Filtrer un type…"
    ? 'placeholder={t("filterPlaceholder")}'
    : placeholder === "Ex. documents" ? 'placeholder={t.pathPlaceholder}'
    : placeholder === "Ex. .pdf" ? 'placeholder={t.extensionPlaceholder}'
    : placeholder === "ID ou statut…" ? 'placeholder={t("ID ou statut…")}'
    : 'placeholder="' + placeholder + '"';
  if (placeholder === "Filtrer un type…") {
    const dictionary = read("src/stitch/dashboardDisplayLocale.ts");
    assert.ok(dictionary.includes('filterPlaceholder:"Filtrer un type…"'), "French placeholder must remain explicit");
    assert.ok(dictionary.includes('filterPlaceholder:"Filter a type…"'), "English placeholder must remain explicit");
  }
  if (placeholder === "Ex. documents" || placeholder === "Ex. .pdf") {
    const dictionary = read("src/stitch/nativeFileTableLocale.ts");
    const key = placeholder === "Ex. documents" ? "pathPlaceholder" : "extensionPlaceholder";
    const english = placeholder === "Ex. documents" ? "E.g. documents" : "E.g. .pdf";
    assert.ok(dictionary.includes(JSON.stringify(key) + ": " + JSON.stringify(placeholder)), "French placeholder must remain explicit");
    assert.ok(dictionary.includes(JSON.stringify(key) + ": " + JSON.stringify(english)), "English placeholder must remain explicit");
  }
  if (placeholder === "ID ou statut…") {
    const dictionary = read("src/stitch/fileForgeReadOnlyLocale.ts");
    assert.ok(dictionary.includes('"ID ou statut…": "ID or status…"'), "Both report placeholder languages must remain explicit");
  }
  const lines = source.split("\n").filter(line => line.includes(attribute));
  assert.equal(lines.length, 1, placeholder);
  const input = lines[0].slice(lines[0].lastIndexOf("<input"));
  assert.ok(input.startsWith("<input"));
  if (name) {
    const match = input.match(new RegExp('className=\\{' + name + '(?:\\s*\\+\\s*"([^"]+)")?\\}'));
    assert.ok(match, "Missing input class expression " + placeholder);
    return constant(source, name) + " " + (match[1] ?? "");
  }
  const match = input.match(/className="([^"]+)"/);
  assert.ok(match, "Missing literal input class " + placeholder);
  return match[1];
}
const cases = [
  ["NativeVisualization", ["Ex. documents", "Ex. .pdf"], "fieldClass", "surface-container-low"],
  ["NativeFileForgeSearch", ["txt"], "input", "surface-container-low"],
  ["NativeGames", ["Filtrer un titre…"], "secondary", "surface-container-low"],
  ["NativeReports", ["ID ou statut…"], "surface", "surface-container"],
  ["StorageTypeLibrary", ["Filtrer un type…"], null, "surface-container"],
];
for (const [file, placeholders, name, background] of cases) {
  test("Forge V2 : contraste des indications de saisie " + file, () => {
    const source = read("src/stitch/" + file + ".tsx");
    for (const placeholder of placeholders) {
      const tokens = inputClasses(source, placeholder, name).split(/\s+/);
      const bgTokens = file === "StorageTypeLibrary" ? constant(source, "panel").split(/\s+/) : tokens;
      if (file === "StorageTypeLibrary") {
        assert.ok(tokens.includes("bg-transparent"));
        assert.ok(source.includes('className={panel+" p-gutter-md flex flex-col gap-gutter-md"}'));
      }
      for (const theme of ["light", "dark"]) {
        const dark = theme === "dark" ? "dark:" : "";
        assert.ok(bgTokens.includes(dark+"bg-"+theme+"-"+background), file + " background");
        const explicit = tokens.includes(dark+"placeholder:text-"+theme+"-on-surface-variant");
        const foreground = explicit ? color(theme+"-on-surface-variant") : defaultPlaceholder;
        const measured = ratio(foreground, color(theme+"-"+background));
        assert.ok(measured >= 4.5, file + " " + placeholder + " " + theme +
          " " + measured.toFixed(2) + ":1 (AA 4.5:1 required)");
        assert.ok(explicit, file + " must use the theme's placeholder token");
      }
    }
  });
}
