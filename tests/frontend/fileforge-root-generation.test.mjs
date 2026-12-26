import assert from "node:assert/strict";
import { test } from "node:test";
import { createServer } from "vite";

test("FileForge wire projections accept opaque 64-character numeric root generations",async()=>{
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try{
    const {checkSelection}=await server.ssrLoadModule("/src/stitch/fileForgeNativeApi.ts");
    const {checkedVolumeSelection}=await server.ssrLoadModule("/src/stitch/volumeBrowseApi.ts");
    const {validScope}=await server.ssrLoadModule("/src/stitch/fileForgeSearchApi.ts");
    const {isEntryRef,validateListRequest}=await server.ssrLoadModule("/src/stitch/fileForgeCatalog.ts");
    // Largest synthetic entropy and sequence exactly match the backend width.
    const entropy=((1n<<128n)-1n).toString().padStart(39,"0");
    const oldRoot="root-"+entropy+"1".padStart(20,"0");
    const rootId="root-"+entropy+"2".padStart(20,"0");
    assert.equal(rootId.length,64);
    const ref={root_id:rootId,id:"entry-1"};
    const old={root_id:oldRoot,id:"entry-1"};
    assert.deepEqual(checkSelection({root_id:rootId,initial_parent:ref}),{root_id:rootId,initial_parent:ref});
    assert.throws(()=>checkSelection({root_id:rootId,initial_parent:old}));
    assert.throws(()=>checkSelection({root_id:rootId+"1",initial_parent:null}));
    const volume={root_id:rootId,root:"X:\\",scan:{scan_id:1,root:"X:\\"},profile_included:false};
    assert.deepEqual(checkedVolumeSelection(volume,"X:\\"),volume);
    assert.throws(()=>checkedVolumeSelection({...volume,root_id:rootId+"1"},"X:\\"));
    assert.ok(validScope({root_id:rootId,scan_id:1,revision:1},rootId,1));
    assert.ok(!validScope({root_id:oldRoot,scan_id:1,revision:1},rootId,1));
    assert.ok(isEntryRef(ref,rootId));
    assert.ok(!isEntryRef(old,rootId));
    assert.doesNotThrow(()=>validateListRequest({root_id:rootId,parent:ref,offset:0,limit:10}));
    assert.throws(()=>validateListRequest({root_id:rootId,parent:old,offset:0,limit:10}));
  }finally{await server.close();}
});
