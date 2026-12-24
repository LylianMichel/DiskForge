import assert from "node:assert/strict";
import { test } from "node:test";
import { createServer } from "vite";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";

test("projection HomeCloud isole les états et ne montre jamais les lignes périmées",async()=>{
 const server=await createServer({cacheDir:".homecloud-local/session-vite-cache",server:{middlewareMode:true,ws:false},appType:"custom"});
 try{
  const {HomeCloudSessionPreview}=await server.ssrLoadModule("/src/features/homecloud/HomeCloudSessionPreview.tsx");
  const page={revision:"fixture-revision",source:"homeCloudLoopback",access:"readOnly",folderLabel:null,entries:[{slot:0,kind:"root",label:"Espace-fixture",sizeBytes:null},{slot:1,kind:"file",label:"document-fixture.txt",sizeBytes:0}]};
  const render=(status,p=page)=>renderToStaticMarkup(React.createElement(HomeCloudSessionPreview,{view:{status,page:p},onRoots:()=>{},onOpenRoot:()=>{},onDisconnect:()=>{}}));
  const readOnly=render("readOnly");
  assert.match(readOnly,/Espace-fixture/);assert.match(readOnly,/document-fixture\.txt/);assert.match(readOnly,/0 octets/);assert.match(readOnly,/lecture seule/);
  assert.doesNotMatch(readOnly,/type="password"|Copier|Supprimer|Télécharger/);
  for(const status of ["unavailable","disconnected","authenticated","offline","reauthenticationRequired","trustRefused","requestRefused","unconfirmedLogout"]){
   const result=render(status); assert.doesNotMatch(result,/Espace-fixture|document-fixture|<table|type="password"/);
  }
  assert.doesNotMatch(render("offline"),/<button/);
  assert.match(render("reauthenticationRequired"),/expirée ou révoquée/);
  assert.match(render("unconfirmedLogout"),/révocation distante non confirmée/);
  assert.doesNotMatch(render("readOnly",{...page,access:"write"}),/<table/);
 }finally{await server.close();}
});
