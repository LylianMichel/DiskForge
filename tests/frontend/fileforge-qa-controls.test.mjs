import assert from "node:assert/strict";
import {test} from "node:test";
import {createServer} from "vite";

const root="root-45",ref={root_id:root,id:"entry-1"};
const layout={version:1,tabs:["list"],active:0,right_mode:null};
const pane={history:[null,ref],cursor:1,favorites:[ref]};
const request={root_id:root,layout,tabs:[pane],right:null};
const result={root_id:root,layout,tabs:[ref],right:null,tab_sessions:[pane],right_session:null};
const makeStage=(action,index)=>({id:"qa-123-456-"+index,action,counts:action==="choose"?
  {tabs:0,history:0,favorites:0,right:false}:{tabs:1,history:2,favorites:1,right:false}});

test("fixed-controls QA adapter stages each action and waits for explicit fixture controls",async()=>{
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try{
    const {createControlsApi}=await server.ssrLoadModule("/tests/qa/fileforge-resume-controls/web/controlsApi.ts");
    const calls=[],prompts=[];
    let index=0,answer;
    const api=createControlsApi(async(command,args)=>{
      calls.push({command,args});
      if(command.endsWith("_stage"))return makeStage(command.includes("choose")?"choose":command.includes("save")?"save":"resume",++index);
      if(command==="qa_controls_choose_confirm")return {root_id:root,initial_parent:null};
      if(command==="qa_controls_save_confirm")return true;
      if(command==="qa_controls_resume_confirm")return result;
      if(command==="qa_controls_cancel")return undefined;
      throw new Error("unexpected IPC");
    },stage=>new Promise(resolve=>{prompts.push(stage);answer=resolve;}));
    const settle=async()=>{for(let i=0;i<20&&!answer;i++)await Promise.resolve();assert.equal(typeof answer,"function");};
    assert.deepEqual(calls,[]);
    const chosen=api.choose(null);
    await settle();
    assert.deepEqual(calls,[{command:"qa_controls_choose_stage",args:undefined}]);
    answer("selected");answer=undefined;
    assert.deepEqual(await chosen,{root_id:root,initial_parent:null});
    assert.deepEqual(calls.at(-1),{command:"qa_controls_choose_confirm",args:{stageId:prompts[0].id,fixture:"selected"}});
    const save=api.resume.save(request);
    await settle();assert.equal(calls.at(-1).command,"qa_controls_save_stage");
    answer(null);answer=undefined;
    assert.equal(await save,false);
    assert.deepEqual(calls.at(-1),{command:"qa_controls_cancel",args:{stageId:prompts[1].id}});
    const resume=api.resume.choose();
    await settle();assert.equal(calls.at(-1).command,"qa_controls_resume_stage");
    answer("selected");
    assert.deepEqual(await resume,result);
    assert.deepEqual(calls.at(-1),{command:"qa_controls_resume_confirm",args:{stageId:prompts[2].id,fixture:"selected"}});
  }finally{await server.close();}
});

test("fixed-controls QA adapter refuses arbitrary prompt responses, origins and malformed stages",async()=>{
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try{
    const {createControlsApi,checkStage}=await server.ssrLoadModule("/tests/qa/fileforge-resume-controls/web/controlsApi.ts");
    const stage=makeStage("choose",1);
    for(const bad of [{...stage,path:"C:/synthetic"},{...stage,id:"C:/synthetic"},{...stage,action:"save"},{...stage,counts:{...stage.counts,tabs:1}}])
      assert.throws(()=>checkStage(bad,"choose"));
    const calls=[];
    const api=createControlsApi(async(command,args)=>{
      calls.push({command,args});if(command.endsWith("_stage"))return stage;return undefined;
    },async()=>"/outside-fixture");
    await assert.rejects(api.choose({kind:"treemap",scan_id:1,block_index:0}));
    await assert.rejects(api.resume.save({...request,path:"C:/synthetic"}));
    assert.deepEqual(calls,[]);
    await assert.rejects(api.choose(null));
    assert.deepEqual(calls,[{command:"qa_controls_choose_stage",args:undefined},{command:"qa_controls_cancel",args:{stageId:stage.id}}]);
  }finally{await server.close();}
});
