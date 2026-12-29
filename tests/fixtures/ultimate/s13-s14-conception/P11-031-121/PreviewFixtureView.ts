import {createElement as h} from "react";
import type {Preview} from "./previewPolicy.ts";
export function PreviewFixtureView({preview}:{preview:Preview|null}){
 return h("section",{className:"rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container p-gutter-md","aria-label":"Aperçu FileForge de démonstration"},
 h("h2",{className:"font-headline text-headline-md"},"Aperçu"),h("p",{className:"text-body-sm"},"Données fictives • aucune lecture de fichier"),
 preview===null?h("p",{role:"status"},"Sélectionnez une fixture."):preview.kind==="text"?h("div",null,preview.truncated?h("p",{role:"status"},"Aperçu tronqué ; limite de lignes atteinte."):null,(preview.text.length===0?h("p",{role:"status"},"Fichier de test vide."):h("pre",{className:"font-mono whitespace-pre-wrap break-words max-h-80 overflow-auto",tabIndex:0},preview.text))):h("p",{role:preview.kind==="cancelled"?"status":"alert"},preview.reason));
}
