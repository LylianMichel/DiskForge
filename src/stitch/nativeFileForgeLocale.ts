import {safeDisplayLocale} from "./locale";

// Display labels only. Root/entry selection and consent controls remain unchanged.
const FR=Object.freeze({
  "tabs": "Onglets FileForge",
  "left": "Panneau gauche FileForge",
  "right": "Panneau droit FileForge",
  "native": "FileForge natif",
  "navigation": "FileForge — navigation locale",
  "savedSession": "Session enregistrée"
});
const EN:Readonly<Record<keyof typeof FR,string>>=Object.freeze({
  "tabs": "FileForge tabs",
  "left": "FileForge left pane",
  "right": "FileForge right pane",
  "native": "Native FileForge",
  "navigation": "FileForge — local navigation",
  "savedSession": "Saved session"
});
export function nativeFileForgeLabels(locale:unknown):Readonly<Record<keyof typeof FR,string>>{
  return safeDisplayLocale(locale)==="en"?EN:FR;
}
