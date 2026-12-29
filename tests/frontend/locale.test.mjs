import assert from "node:assert/strict";
import {test} from "node:test";
import * as locale from "../../src/stitch/locale.ts";

test("FR/EN shell labels are complete, distinct and stable",()=>{
  assert.equal(locale.DEFAULT_LOCALE,"fr");
  assert.deepEqual(locale.SUPPORTED_LOCALES,["fr","en"]);
  const fr=locale.SHELL_MESSAGES.fr,en=locale.SHELL_MESSAGES.en;
  assert.deepEqual(Object.keys(en).sort(),Object.keys(fr).sort());
  assert.ok(Object.keys(fr).length>=40);
  for(const key of Object.keys(fr)){
    assert.equal(typeof fr[key],"string",key);
    assert.equal(typeof en[key],"string",key);
    assert.ok(fr[key].trim()&&en[key].trim(),key);
  }
  for(const [key,french,english] of [
    ["navigation.dashboard","Tableau de bord","Dashboard"],
    ["navigation.explorer","Explorateur","File explorer"],
    ["shell.navigation","Navigation principale","Main navigation"],
    ["appearance.theme","Thème","Theme"],
    ["shell.localPreview","Outils locaux · actions explicites","Local tools · explicit actions"],
    ["shell.unavailable","Indisponible","Unavailable"],
    ["shell.noOperation","Aucune opération de ce module n’a été lancée.","No operation from this module has been started."],
  ]){
    assert.equal(locale.shellMessage("fr",key),french);
    assert.equal(locale.shellMessage("en",key),english);
  }
  assert.equal(locale.shellMessage("unsupported","navigation.dashboard"),"Tableau de bord");
  assert.ok(Object.isFrozen(locale.SUPPORTED_LOCALES));
  assert.ok(Object.isFrozen(fr)&&Object.isFrozen(en));
});

test("only exact FR/EN codes are accepted; invalid preference falls back to FR",()=>{
  assert.equal(locale.isDisplayLocale("fr"),true);
  assert.equal(locale.isDisplayLocale("en"),true);
  for(const invalid of [null,undefined,0,{},"FR","en-US"," en ","__proto__","constructor",""]){
    assert.equal(locale.isDisplayLocale(invalid),false);
    assert.equal(locale.safeDisplayLocale(invalid),"fr");
  }
  assert.equal(locale.safeDisplayLocale("en"),"en");
  assert.equal(locale.readDisplayLocale({getItem:()=>null}),"fr");
  assert.equal(locale.readDisplayLocale({getItem:()=>"en"}),"en");
  assert.equal(locale.readDisplayLocale({getItem:()=>"es"}),"fr");
  assert.equal(locale.readDisplayLocale({getItem(){throw Error("storage unavailable");}}),"fr");
});

test("saving the language persists only the display preference and rejects unsupported values",()=>{
  const data=new Map([["diskforge-theme","dark"],["diskforge-accent","forge"]]);
  const storage={
    getItem:key=>data.get(key)??null,
    setItem:(key,value)=>data.set(key,value),
  };
  assert.equal(locale.saveDisplayLocale("en",storage),true);
  assert.equal(locale.readDisplayLocale(storage),"en");
  assert.deepEqual([...data],[
    ["diskforge-theme","dark"],
    ["diskforge-accent","forge"],
    [locale.DISPLAY_LOCALE_KEY,"en"],
  ]);
  assert.equal(locale.saveDisplayLocale("fr",storage),true);
  assert.equal(locale.readDisplayLocale(storage),"fr");
  assert.equal(locale.saveDisplayLocale("__proto__",storage),false);
  assert.equal(locale.readDisplayLocale(storage),"fr");
  assert.equal(locale.saveDisplayLocale("en",{setItem(){throw Error("storage unavailable");}}),false);
});

test("the explicit document language helper affects only the display language",()=>{
  const root={lang:"fr",className:"dark",dataset:{accent:"forge"}};
  const route=Object.freeze({page:"dashboard",kind:"legacy"});
  locale.applyDisplayLocale("en",root);
  assert.deepEqual(root,{lang:"en",className:"dark",dataset:{accent:"forge"}});
  locale.applyDisplayLocale("unexpected",root);
  assert.equal(root.lang,"fr");
  assert.deepEqual(route,{page:"dashboard",kind:"legacy"});
});
