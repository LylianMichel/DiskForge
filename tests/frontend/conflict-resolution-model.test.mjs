import assert from "node:assert/strict";
import {test} from "node:test";
import {createServer} from "vite";
test("Résolution : preuve exacte de tâche, aucun compte de copie sans publication et digest confirmé",async t=>{
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try{
    const {terminalReceipt,distinctProofs,canPreserve}=await server.ssrLoadModule("/src/stitch/conflictResolution.ts");
    const a="a".repeat(64),b="b".repeat(64);
    const item={id:11,status:"published",copied_bytes:3,total_bytes:3,sha256:a,source:"private",destination:"private",error:null,partial_name:null};
    assert.equal(terminalReceipt(item,12),null);
    assert.deepEqual(terminalReceipt(item,11),{id:11,status:"published",bytes:3,digest:a});
    const unconfirmed={id:11,status:"unconfirmed",bytes:null,digest:null};
    await t.test("champ error absent",()=>{
      const missing={...item};
      delete missing.error;
      assert.deepEqual(terminalReceipt(missing,11),unconfirmed);
      assert.deepEqual(terminalReceipt({...missing,status:"copying"},11),unconfirmed);
    });
    await t.test("champ partial_name undefined",()=>{
      assert.deepEqual(terminalReceipt({...item,partial_name:undefined},11),unconfirmed);
      assert.deepEqual(terminalReceipt({...item,status:"planned",error:undefined},11),unconfirmed);
    });
    for(const status of ["planned","copying","verified"]){
      assert.equal(terminalReceipt({...item,status,error:null},11),null);
      assert.deepEqual(terminalReceipt({...item,status,error:"Résultat non confirmé"},11),
        {id:11,status:"unconfirmed",bytes:null,digest:null});
    }
    assert.equal(terminalReceipt({...item,error:"Résultat non confirmé"},11).status,"unconfirmed");
    assert.equal(terminalReceipt({...item,partial_name:"fixture.part"},11).status,"unconfirmed");
    assert.equal(terminalReceipt({...item,status:"copying"},11),null);
    assert.equal(terminalReceipt({...item,status:"verified"},11),null);
    assert.equal(terminalReceipt({...item,sha256:null},11).status,"unconfirmed");
    assert.equal(terminalReceipt({...item,copied_bytes:2},11).status,"unconfirmed");
    assert.equal(terminalReceipt({...item,status:"verified_unpublished"},11).digest,null);
    assert.equal(distinctProofs([terminalReceipt(item,11),terminalReceipt({...item,id:12},12)]),1);
    assert.equal(distinctProofs([terminalReceipt(item,11),terminalReceipt({...item,id:12,sha256:b},12)]),2);
    assert.equal(distinctProofs([terminalReceipt(item,11),terminalReceipt({...item,sha256:b},11)]),0);
    assert.equal(canPreserve({kind:"concurrent_change",source:"a",destination:"a",base_revision:1}),true);
    for(const row of [{kind:"indeterminate",source:"a",destination:"a",base_revision:null},{kind:"structural_conflict",source:"a",destination:"A",base_revision:null},{kind:"concurrent_change",source:null,destination:"a",base_revision:1}])assert.equal(canPreserve(row),false);
  }finally{await server.close();}
});
