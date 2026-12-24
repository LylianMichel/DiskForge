import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { createServer } from "vite";
test("v1 contracts: parity fixtures and strict unknown input", async () => {
  const cases=JSON.parse(await readFile(new URL("../contracts/v1.json",import.meta.url),"utf8"));
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try {
    const {isContract}=await server.ssrLoadModule("/src/stitch/contracts/v1.ts");
    for(const c of cases) assert.equal(isContract(c.wire),c.valid,c.name);
    assert.equal(isContract(Object.create({version:1,payload:{type:"error",data:"io"}})),false);
    assert.equal(isContract({get version(){throw new Error("must not invoke getter");},payload:{type:"error",data:"io"}}),false);
  } finally { await server.close(); }
});
