import assert from "node:assert/strict";
import {test} from "node:test";
import {readFileSync} from "node:fs";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act,useState} from "react";
import {createRoot} from "react-dom/client";

test("Demo shell #673: ten routes preserve selected navigation and capabilities across explicit FR/EN",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  try{
    const {View}=await server.ssrLoadModule("/src/App.tsx");
    const {Sidebar}=await server.ssrLoadModule("/src/stitch/Sidebar.tsx");
    const {OnboardingHelp}=await server.ssrLoadModule("/src/stitch/OnboardingHelp.tsx");
    const {FEATURE_FLAGS,MODULES,resolveShellRoute}=await server.ssrLoadModule("/src/stitch/moduleRegistry.ts");
    const {DEFAULT_ACCENT}=await server.ssrLoadModule("/src/stitch/appearance.ts");
    const {shellMessage}=await server.ssrLoadModule("/src/stitch/locale.ts");
    const {onboardingMessages}=await server.ssrLoadModule("/src/stitch/onboardingLocale.ts");
    const flags=JSON.stringify(FEATURE_FLAGS),modules=JSON.stringify(MODULES);
    assert.equal(FEATURE_FLAGS.fileforge,false);
    assert.equal(MODULES.fileforge.available,false);
    assert.match(readFileSync(new URL("../../src/stitch/Explorateur.tsx",import.meta.url),"utf8"),
      /FEATURE_FLAGS\.fileforge && MODULES\.fileforge\.available && state === "normal" && <FileForgePaginationDemo locale=\{locale\}\/>/);
    function Harness({page,locale}){
      const [theme,setTheme]=useState("dark"),[accent,setAccent]=useState(DEFAULT_ACCENT),[expanded,setExpanded]=useState(true);
      const toggleTheme=()=>setTheme(v=>v==="dark"?"light":"dark");
      return React.createElement(React.Fragment,null,
        React.createElement(Sidebar,{page,locale,native:false,layout:"grouped",expanded,toggleSidebar:()=>setExpanded(v=>!v),appearance:{theme,accent,setTheme,setAccent}}),
        React.createElement(OnboardingHelp,{route:resolveShellRoute("#/"+page),cap:{native:false,fileForge:false,syncPreview:false},locale}),
        React.createElement(View,{key:page,page,theme,toggleTheme,locale}));
    }
    const routes=[
      ["dashboard","Tableau de bord","Dashboard"],["disques","Disques & Volumes SMART","Drives & SMART volumes"],
      ["treemap","Cartographie Treemap","Treemap"],["explorateur","Explorateur de fichiers","File explorer"],
      ["fichiers-volumineux","Fichiers volumineux (> 1 Go)","Large files (> 1 GB)"],["doublons","Doublons (SHA-256)","Duplicates (SHA-256)"],
      ["transfert","Assistant de transfert sécurisé","Secure transfer assistant"],["historique","Historique des opérations","Operation history"],
      ["jeux","Bibliothèques de jeux","Game libraries"],["rapports","Rapports et restauration","Reports and recovery"],
    ];
    root=createRoot(document.getElementById("root"));
    const render=async(page,locale)=>await act(async()=>root.render(React.createElement(Harness,{page,locale})));
    const links=()=>[...document.querySelectorAll("nav [data-live-route],nav [data-future-route]")].map(e=>[e.getAttribute("href"),e.getAttribute("aria-current")]);
    const select=async el=>{assert.ok(el);await act(async()=>el.click());};
    for(const [page,fr,en] of routes){
      await render(page,undefined);
      assert.equal(document.querySelector("h1").textContent,fr);
      assert.match(document.body.textContent,/Données fictives/);
      const nav=document.querySelector("#app-navigation"),current=nav.querySelector('[aria-current="page"]');
      const original=links();
      assert.equal(current.getAttribute("href"),"#/"+page);
      assert.equal(nav.querySelectorAll("[data-live-route]").length,routes.length);
      const tour=document.querySelector("#diskforge-tour");
      assert.ok(tour);
      assert.equal(document.getElementById("diskforge-tour-step").textContent,onboardingMessages("fr").headings[0]);
      await render(page,"en");
      assert.equal(document.querySelector("h1").textContent,en);
      assert.match(document.body.textContent,/(Fictitious data|Fixture data)/);
      assert.equal(nav,document.querySelector("#app-navigation"));
      assert.equal(nav.getAttribute("aria-label"),shellMessage("en","shell.navigation"));
      assert.equal(nav.querySelector('[aria-current="page"]'),current);
      assert.deepEqual(links(),original);
      assert.equal(tour,document.querySelector("#diskforge-tour"));
      assert.equal(document.getElementById("diskforge-tour-step").textContent,onboardingMessages("en").headings[0]);
      assert.equal(document.querySelector("details.appearance-panel summary").textContent,shellMessage("en","appearance.title"));
      assert.equal(JSON.stringify(FEATURE_FLAGS),flags);
      assert.equal(JSON.stringify(MODULES),modules);
      await render(page,"invalid");
      assert.equal(document.querySelector("h1").textContent,fr);
    }
    await render("explorateur","en");
    assert.equal(document.querySelector("[data-fileforge-details]"),null);
    const treeButton=[...document.querySelectorAll("button")].find(b=>b.textContent.includes("VirtualBox VMs"));
    await select(treeButton);
    const notice=document.querySelector('button[aria-label="Dismiss notification"]');
    assert.ok(notice);
    assert.match(notice.parentElement.textContent,/Demo interaction, not connected to the system/);
    await select(notice);
    await render("transfert","fr");
    const checkbox=document.querySelector("#verify-checksum");
    await select(document.querySelector("#open-confirm-btn"));
    const transferNotice=document.querySelector('button[aria-label="Fermer la notification"]');
    assert.ok(transferNotice);
    assert.match(transferNotice.parentElement.textContent,/Aperçu uniquement : aucune action sur vos fichiers/);
    assert.equal(checkbox,document.querySelector("#verify-checksum"));
    assert.equal(checkbox.checked,true);assert.equal(checkbox.disabled,true);
    await select(transferNotice);
    assert.equal(localStorage.length,0);
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(location.hash,"#/dashboard");
  }finally{if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
