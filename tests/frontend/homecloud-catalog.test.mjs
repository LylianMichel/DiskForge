import assert from "node:assert/strict";
import { test } from "node:test";
import { createServer } from "vite";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
test("catalogue HomeCloud fixture pagination et recherche, refuse les métadonnées périmées",async()=>{
 const server=await createServer({cacheDir:".homecloud-local/catalog-vite-cache",server:{middlewareMode:true,ws:false},appType:"custom"});
 try{
 const {HomeCloudCatalogPreview}=await server.ssrLoadModule("/src/features/homecloud/HomeCloudCatalogPreview.tsx");
 const entries=[{id:"fixture-a",kind:"file",label:"fixture-a.txt",sizeBytes:0,revision:1}];
 const render=state=>renderToStaticMarkup(React.createElement(HomeCloudCatalogPreview,{query:"fixture",state,onPage:()=>{},onSearch:()=>{}}));
 const first=render({kind:"page",items:entries,offset:0,total:2,limit:1,revision:9});
 assert.match(first,/fixture-a\.txt/);assert.match(first,/0 octets/);assert.match(first,/<button disabled="">Précédent/);assert.match(first,/<button>Suivant/);
 const second=render({kind:"page",items:entries,offset:1,total:2,limit:1,revision:9});
 assert.match(second,/<button disabled="">Suivant/);
 assert.match(render({kind:"page",items:[],offset:0,total:0,limit:10,revision:9}),/Aucun résultat/);
 for(const kind of ["stale","offline","refused","unavailable"]){const rejected=render({kind,items:entries});assert.doesNotMatch(rejected,/fixture-a\.txt|<table|Précédent/);}
 }finally{await server.close();}
});
