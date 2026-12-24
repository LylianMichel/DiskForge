import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React from "react";
import {renderToStaticMarkup} from "react-dom/server";

test("Comparateur visuel SyncForge : deux côtés réels, couleurs avec libellés, absence et preuve sans autorité",async()=>{
 const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
 try{
  const {NativeSyncDiffTable,NativeSyncDecisionPreview,comparisonPresentation}=await server.ssrLoadModule("/src/stitch/NativeSyncDiffTable.tsx");
  const rows=[
   {kind:"source_only",source:"left.txt",destination:null},
   {kind:"destination_only",source:null,destination:"right.txt"},
   {kind:"content_different",source:"changed.txt",destination:"changed.txt"},
   {kind:"type_conflict",source:"folder",destination:"folder"},
   {kind:"case_conflict",source:"Case.txt",destination:"case.txt"},
  ];
  const comparison=new JSDOM(renderToStaticMarkup(React.createElement(NativeSyncDiffTable,{rows})));
  const doc=comparison.window.document;
  assert.deepEqual([...doc.querySelectorAll("th")].map(e=>e.textContent),["Source (gauche)","Destination (droite)","État et preuve"]);
  const side=(kind,index)=>doc.querySelector('[data-kind="'+kind+'"]').children[index].querySelector("[data-tone]");
  assert.equal(side("source_only",0).dataset.tone,"presence");
  assert.equal(side("source_only",1).dataset.tone,"absent");assert.ok(side("source_only",1).textContent.includes("Non observé"));
  assert.equal(side("destination_only",0).dataset.tone,"absent");
  assert.equal(side("destination_only",1).dataset.tone,"presence");
  assert.equal(side("content_different",0).dataset.tone,"modified");assert.ok(side("content_different",1).textContent.includes("sens inconnu"));
  assert.equal(side("type_conflict",0).dataset.tone,"conflict");
  assert.equal(side("case_conflict",1).dataset.tone,"conflict");
  assert.equal(doc.querySelectorAll("button,a,input,[draggable]").length,0,"preview cannot carry an action or file permission");
  const known={kind:"source_changed",source:"a.txt",destination:"a.txt",base_revision:3};
  let view=comparisonPresentation(known);
  assert.equal(view.source.tone,"modified");assert.equal(view.destination.tone,"neutral");assert.equal(view.proof,"Révision commune 3");
  view=comparisonPresentation({...known,kind:"destination_changed"});
  assert.equal(view.source.tone,"neutral");assert.equal(view.destination.tone,"modified");
  for(const kind of ["source_absent","destination_absent","concurrent_change","structural_conflict","indeterminate"]){
   const row={...known,kind,source:kind==="source_absent"?null:"a.txt",destination:kind==="destination_absent"||kind==="concurrent_change"?null:"a.txt",base_revision:["structural_conflict","indeterminate"].includes(kind)?null:3};
   view=comparisonPresentation(row);
   if(row.source===null)assert.equal(view.source.tone,"absent");
   if(row.destination===null)assert.equal(view.destination.tone,"absent");
   if(row.base_revision===null)assert.equal(view.proof,"Base commune non prouvée");
  }
  const decision=new JSDOM(renderToStaticMarkup(React.createElement(NativeSyncDecisionPreview,{row:known})));
  assert.ok(decision.window.document.querySelector('[aria-label="Aperçu avant décision"]'));
  assert.ok(decision.window.document.body.textContent.includes("Révision commune 3"));
  assert.ok(decision.window.document.body.textContent.includes("Aucun aperçu du contenu du fichier ni preuve de restauration"));
  assert.equal(decision.window.document.querySelectorAll("button,a,input,[draggable]").length,0);
  comparison.window.close();decision.window.close();
 }finally{await server.close();}
});
