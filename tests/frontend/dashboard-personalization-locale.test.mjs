import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

test("Personnalisation #673 : FR/EN, préférences identiques, raccourcis inchangés",async()=>{
  const dom=new JSDOM("<!doctype html><html lang='fr'><body><div id='root'></div></body></html>",{url:"http://localhost/#/dashboard"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent","KeyboardEvent"])
    Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let root;
  const proto=dom.window.Storage.prototype,originalSet=proto.setItem,originalRemove=proto.removeItem;
  const button=text=>{const el=[...document.querySelectorAll("button")].find(b=>b.textContent===text||b.getAttribute("aria-label")===text);assert.ok(el,text);return el;};
  const checkbox=text=>{const label=[...document.querySelectorAll("label")].find(l=>l.textContent.trim()===text);assert.ok(label,text);return label.querySelector("input");};
  const click=async(element)=>await act(async()=>element.click());
  const ids=()=>[...document.querySelectorAll("[data-dashboard-favorite]")].map(e=>e.getAttribute("data-dashboard-favorite"));
  const status=()=>document.querySelector("[role=status]")?.textContent;
  const widgetLabels=()=>[...document.querySelectorAll("fieldset:first-child ol label")].map(e=>e.textContent.trim());
  try{
    const model=await server.ssrLoadModule("/src/stitch/dashboardPreferences.ts");
    const {useDashboardPreferences,DashboardPersonalization,DashboardFavorites}=await server.ssrLoadModule("/src/stitch/DashboardPersonalization.tsx");
    const defaults=model.defaultDashboardPreferences(),key=model.DASHBOARD_PREFS_KEY;
    function Fixture({locale}){
      const configuration=useDashboardPreferences(locale);
      return React.createElement(React.Fragment,null,
        React.createElement(DashboardPersonalization,configuration),
        React.createElement(DashboardFavorites,{favorites:configuration.preferences.favorites,locale:configuration.locale}));
    }
    localStorage.setItem("unrelated-fixture","preserved");
    root=createRoot(document.getElementById("root"));
    const render=async locale=>await act(async()=>root.render(React.createElement(Fixture,{locale})));
    await render(undefined);
    assert.match(document.querySelector("summary").textContent,/Personnaliser le tableau de bord/);
    assert.equal(document.querySelector("details").lang,"fr");
    assert.equal(document.querySelector("section").lang,"fr");
    assert.equal(checkbox("Afficher : Synthèse des capacités").checked,true);
    assert.deepEqual(ids(),defaults.favorites);
    const originalIdentity=[...document.querySelectorAll("[data-dashboard-favorite]")].map(a=>[a.dataset.dashboardFavorite,a.getAttribute("href"),a.getAttribute("aria-keyshortcuts")]);
    await render("en");
    assert.match(document.querySelector("summary").textContent,/Personalise the dashboard/);
    assert.equal(document.querySelector("details").lang,"en");
    assert.equal(document.querySelector("section").lang,"en");
    assert.match(document.querySelector("section").textContent,/Dashboard favourites/);
    assert.deepEqual(widgetLabels(),["Show: Capacity summary","Show: Drives and volumes","Show: Proportional treemap","Show: Breakdown by type","Show: Largest folders","Show: Storage operations"]);
    assert.deepEqual([...document.querySelectorAll("[data-dashboard-favorite]")].map(a=>[a.dataset.dashboardFavorite,a.getAttribute("href"),a.getAttribute("aria-keyshortcuts")]),originalIdentity);
    assert.equal(document.documentElement.lang,"fr");
    assert.equal(location.hash,"#/dashboard");
    assert.deepEqual(Object.keys(localStorage),["unrelated-fixture"]);
    await click(document.querySelector("summary"));
    await click(checkbox("Show: Proportional treemap"));
    assert.equal(status(),"Card visibility changed.");
    assert.deepEqual(JSON.parse(localStorage.getItem(key)).hidden,["treemap"]);
    await click(button("Move down Capacity summary"));
    const up=button("Move up Capacity summary");
    up.focus();
    await click(up);
    assert.equal(document.activeElement.getAttribute("aria-label"),"Move down Capacity summary");
    assert.equal(status(),"Card order changed.");
    await click(checkbox("Favourite: Drives"));
    assert.equal(status(),"Navigation favourites changed.");
    assert.equal(ids()[0],"treemap");
    const saved=localStorage.getItem(key);
    const parsed=JSON.parse(saved);
    assert.deepEqual(Object.keys(parsed).sort(),["favorites","hidden","order","version"]);
    assert.deepEqual(parsed.order,defaults.order);
    assert.deepEqual(parsed.favorites,ids());
    await render("fr");
    assert.equal(status(),"Favoris de navigation modifiés.");
    assert.equal(checkbox("Afficher : Cartographie proportionnelle").checked,false);
    assert.equal(checkbox("Favori : Disques").checked,false);
    assert.equal(localStorage.getItem(key),saved);
    await render("__proto__");
    assert.equal(document.querySelector("details").lang,"fr");
    assert.equal(status(),"Favoris de navigation modifiés.");
    await render("en");
    assert.equal(status(),"Navigation favourites changed.");
    // JSDOM-only simulated unavailable preference storage: preserve the old
    // persisted bytes and report the existing in-view fallback in English.
    proto.setItem=function(name,value){if(name===key)throw Error("fixture storage unavailable");return originalSet.call(this,name,value);};
    await click(checkbox("Show: Proportional treemap"));
    assert.equal(checkbox("Show: Proportional treemap").checked,true);
    assert.equal(status(),"Card visibility changed. Preferences remain active while this view stays open.");
    assert.equal(localStorage.getItem(key),saved);
    proto.setItem=originalSet;
    proto.removeItem=function(name){if(name===key)throw Error("fixture storage unavailable");return originalRemove.call(this,name);};
    await click(button("Reset layout and favourites"));
    assert.deepEqual(ids(),defaults.favorites);
    assert.equal(status(),"Layout reset in this view. Preference storage unavailable.");
    assert.equal(localStorage.getItem(key),saved);
    proto.removeItem=originalRemove;
    await render("fr");
    assert.equal(status(),"Disposition réinitialisée dans cette vue. Stockage des préférences indisponible.");
    await render("en");
    await click(button("Reset layout and favourites"));
    assert.equal(status(),"Layout and favourites reset. Data unchanged.");
    assert.equal(localStorage.getItem(key),null);
    assert.equal(localStorage.getItem("unrelated-fixture"),"preserved");
    assert.deepEqual(ids(),defaults.favorites);
    // The localised heading does not affect the scoped shortcut IDs or navigation rules.
    assert.equal(location.hash,"#/dashboard");
    const nav=document.querySelector('nav[aria-label="Dashboard favourites"]');
    await act(async()=>document.body.dispatchEvent(new KeyboardEvent("keydown",{key:"1",bubbles:true})));
    await act(async()=>nav.dispatchEvent(new KeyboardEvent("keydown",{key:"1",ctrlKey:true,bubbles:true})));
    assert.equal(location.hash,"#/dashboard");
    nav.focus();
    assert.equal(document.activeElement,nav);
    await act(async()=>nav.dispatchEvent(new KeyboardEvent("keydown",{key:"1",bubbles:true})));
    assert.equal(location.hash,"#/disques");
    for(const entry of model.FAVORITE_ENTRIES.filter(e=>defaults.favorites.includes(e.page))){
      const input=[...document.querySelectorAll("fieldset:nth-child(2) input")][model.FAVORITE_ENTRIES.indexOf(entry)];
      await click(input);
    }
    assert.deepEqual(ids(),[]);
    assert.match(nav.textContent,/No favourites. Add them from personalisation/);
    assert.equal(localStorage.getItem("diskforge-locale"),null);
    assert.equal(document.documentElement.lang,"fr");
  }finally{proto.setItem=originalSet;proto.removeItem=originalRemove;if(root)await act(async()=>root.unmount());await server.close();dom.window.close();}
});
