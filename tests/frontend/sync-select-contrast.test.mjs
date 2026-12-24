import assert from "node:assert/strict";
import {test} from "node:test";
import {readFile} from "node:fs/promises";
import postcss from "postcss";
import tailwindcss from "tailwindcss";

const rgb=value=>{
  const match=/^rgb\((\d+) (\d+) (\d+)(?:\s*\/.*)?\)$/.exec(value);
  assert.ok(match,`Expected a compiled Tailwind RGB color, got ${value}`);
  return match.slice(1).map(Number);
};
const luminance=color=>color.map(n=>n/255).map(n=>n<=0.04045?n/12.92:((n+0.055)/1.055)**2.4)
  .reduce((sum,n,i)=>sum+n*[0.2126,0.7152,0.0722][i],0);
const ratio=(a,b)=>{
  const [hi,lo]=[luminance(a),luminance(b)].sort((x,y)=>y-x);
  return (hi+0.05)/(lo+0.05);
};

test("Sélecteurs SyncForge : palette compilée, options et contrastes clair/sombre",async()=>{
  const {root}=await postcss([tailwindcss]).process(await readFile("src/App.css","utf8"),{from:"src/App.css"});
  const decl=(selector,property)=>{
    let value;
    root.walkRules(rule=>{if(rule.selectors.includes(selector))rule.walkDecls(property,d=>{value=d.value;});});
    assert.ok(value,`${selector}: ${property}`);
    return value;
  };
  for(const [prefix,mode] of [["","light"],[":root.dark ","dark"]]){
    const select=prefix+".syncforge-select";
    const option=select+" option";
    const background=rgb(decl(select,"background-color"));
    const foreground=rgb(decl(select,"color"));
    assert.deepEqual(rgb(decl(option,"background-color")),background);
    assert.deepEqual(rgb(decl(option,"color")),foreground);
    assert.equal(decl(select,"color-scheme"),mode);
    assert.ok(ratio(background,foreground)>=4.5,`${mode} text contrast`);
    assert.ok(ratio(background,rgb(decl(select+":disabled","color")))>=4.5,`${mode} disabled text contrast`);
    assert.ok(ratio(background,rgb(decl(select,"border-color")))>=3,`${mode} field outline contrast`);
  }
});
