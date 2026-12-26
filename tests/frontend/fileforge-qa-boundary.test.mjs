import assert from "node:assert/strict";
import {test} from "node:test";
import {createServer} from "vite";

test("QA fixture adapter uses only its explicit IPC and the strict session parser",async()=>{
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try{
    const {createQaApi}=await server.ssrLoadModule("/tests/qa/fileforge-resume/web/qaApi.ts");
    const calls=[];
    const ID="root-4",ref={root_id:ID,id:"entry-1"};
    const layout={version:1,tabs:["list"],active:0,right_mode:null};
    const pane={history:[null,ref],cursor:1,favorites:[ref]};
    const resume={root_id:ID,layout,tabs:[pane],right:null};
    const restored={root_id:ID,layout,tabs:[ref],right:null,tab_sessions:[pane],right_session:null};
    const api=createQaApi(async(command,args)=>{
      calls.push({command,args});
      if(command==="qa_resume_save")return true;
      if(command==="qa_resume_choose")return restored;
      if(command==="qa_choose")return {root_id:ID,initial_parent:null};
      if(command==="qa_close")return undefined;
      throw new Error("unexpected IPC "+command);
    });
    assert.equal(calls.length,0);
    await assert.rejects(api.choose({kind:"treemap",scan_id:1,block_index:0}));
    await assert.rejects(api.resume.save({...resume,path:"C:/synthetic"}));
    await assert.rejects(api.resume.save({...resume,tabs:[{...pane,favorites:[{root_id:"root-1",id:"entry-1"}]}]}));
    await assert.rejects(api.close("C:/synthetic"));
    assert.deepEqual(calls,[]);
    assert.deepEqual(await api.choose(null),{root_id:ID,initial_parent:null});
    assert.equal(await api.resume.save(resume),true);
    assert.deepEqual(await api.resume.choose(),restored);
    await api.close(ID);
    assert.deepEqual(calls,[
      {command:"qa_choose",args:undefined},
      {command:"qa_resume_save",args:{request:resume}},
      {command:"qa_resume_choose",args:undefined},
      {command:"qa_close",args:{rootId:ID}},
    ]);
  }finally{await server.close();}
});
