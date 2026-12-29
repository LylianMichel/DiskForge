import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = path => readFileSync(new URL("../../" + path, import.meta.url), "utf8");
const appearance = read("src/stitch/appearance.ts");
const tailwind = read("tailwind.config.cjs");
const accents = [...appearance.matchAll(/\b(\w+):\s*\{label:"[^"]+",light:"(#[0-9A-Fa-f]{6})",[^{}]*?dark:"(#[0-9A-Fa-f]{6})"/g)]
  .map(([, label, light, dark]) => ({label, light, dark}));
const onPrimary = Object.fromEntries(["light", "dark"].map(theme => {
  const match = appearance.match(new RegExp('"' + theme + '-on-primary":"(#[0-9A-Fa-f]{6})"'));
  assert.ok(match, theme + " on-primary token");
  return [theme, match[1]];
}));

function luminance(hex) {
  return [1,3,5].map(i => parseInt(hex.slice(i,i+2),16) / 255)
    .map(v => v <= 0.04045 ? v / 12.92 : ((v+0.055)/1.055)**2.4)
    .reduce((sum,c,i) => sum + c*[0.2126,0.7152,0.0722][i],0);
}
function ratio(a,b) {
  const x = luminance(a), y = luminance(b);
  return (Math.max(x,y)+0.05)/(Math.min(x,y)+0.05);
}
const classes = path => [...read(path).matchAll(/className="([^"]+)"/g)]
  .map(([, value]) => value.split(/\s+/));

// Static review of literal classes, not a rendered DOM or browser proof.
// Resolve the matching base and dark override text token for each accent state.
function check(file, predicate, state, expectedCount) {
  assert.equal(accents.length, 5);
  for (const token of ["accent", "light-on-primary", "dark-on-primary"]) {
    assert.ok(tailwind.includes("'" + token + "': 'rgb(var(--forge-" + token + ") / <alpha-value>)'"));
  }
  const uses = classes(file).filter(predicate);
  assert.equal(uses.length, expectedCount, file);
  const candidates = ["light","dark"];
  for (const tokens of uses) {
    const base = candidates.filter(t => tokens.includes(state+"text-"+t+"-on-primary"));
    const override = candidates.filter(t => tokens.includes("dark:"+state+"text-"+t+"-on-primary"));
    assert.equal(base.length, 1, file + " base foreground");
    assert.ok(override.length <= 1, file + " ambiguous dark foreground");
    for (const theme of candidates) {
      const current = theme === "dark" && override.length ? override[0] : base[0];
      for (const p of accents) {
        const measured = ratio(onPrimary[current], p[theme]);
        assert.ok(measured >= 4.5, file + " " + theme + " " + p.label +
          " " + measured.toFixed(2) + ":1 (AA 4.5:1 required)");
      }
    }
  }
}

for (const [file, count] of [["Dashboard",2],["Disques",1]]) {
  test("Forge V2 : liens démo " + file + " sur accent au survol, contraste des cinq palettes et deux thèmes", () => {
    check("src/stitch/"+file+".tsx", tokens => tokens.includes("hover:bg-accent"), "hover:", count);
  });
}

test("Forge V2 : badges démo Doublons sur accent, contraste des cinq palettes pour les deux thèmes", () => {
  check("src/stitch/Doublons.tsx", tokens => tokens.includes("bg-accent"), "", 2);
});
