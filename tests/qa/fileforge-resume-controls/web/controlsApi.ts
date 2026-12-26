import { invoke } from "@tauri-apps/api/core";
import {
  isEntryRef,validateListRequest,validateMetadata,validateBreadcrumb,
  type ListPage,type DisplayMetadata,type BreadcrumbItem,
} from "../../../../src/stitch/fileForgeCatalog";
import {checkSelection,type FileForgeNativeApi} from "../../../../src/stitch/fileForgeNativeApi";
import {bindFileForgeResumeApi} from "../../../../src/stitch/fileForgeResumeApi";

export type StageAction="choose"|"save"|"resume";
export type StageView={id:string;action:StageAction;counts:{tabs:number;history:number;favorites:number;right:boolean}};
export type Choice="selected"|"wrong"|"confirm"|null;
export type ControlsInvoke=(command:string,args?:Record<string,unknown>)=>Promise<unknown>;
export type Prompt=(stage:StageView)=>Promise<Choice>;
const fail=()=>new Error("Contrôle de fixture QA incohérent.");
function fields(value:unknown,keys:string[]):Record<string,unknown>{
  if(typeof value!=="object"||value===null||Array.isArray(value))throw fail();
  const prototype=Object.getPrototypeOf(value),descriptors=Object.getOwnPropertyDescriptors(value);
  if((prototype!==Object.prototype&&prototype!==null)||Reflect.ownKeys(descriptors).length!==keys.length||
    !keys.every(key=>Object.prototype.hasOwnProperty.call(descriptors,key)&&"value" in descriptors[key]&&descriptors[key].enumerable))throw fail();
  return value as Record<string,unknown>;
}
function bounded(value:unknown,max:number):value is number{
  return typeof value==="number"&&Number.isSafeInteger(value)&&value>=0&&value<=max;
}
export function checkStage(value:unknown,action:StageAction):StageView{
  const stage=fields(value,["id","action","counts"]),counts=fields(stage.counts,["tabs","history","favorites","right"]);
  if(typeof stage.id!=="string"||stage.id.length>96||!/^qa-[0-9]+-[0-9]+-[0-9]+$/.test(stage.id)||
    stage.action!==action||!bounded(counts.tabs,8)||!bounded(counts.history,576)||!bounded(counts.favorites,576)||
    typeof counts.right!=="boolean")throw fail();
  if(action==="choose"){
    if(counts.tabs!==0||counts.history!==0||counts.favorites!==0||counts.right)throw fail();
  }else if(counts.tabs<1||counts.history<counts.tabs+(counts.right?1:0))throw fail();
  return {id:stage.id,action,counts:{tabs:counts.tabs,history:counts.history,favorites:counts.favorites,right:counts.right}};
}
export function createControlsApi(call:ControlsInvoke,ask:Prompt):FileForgeNativeApi{
  const cancel=async(stage:StageView)=>{await call("qa_controls_cancel",{stageId:stage.id});};
  // This is a separate QA transport, not a way to invoke a dormant product
  // command. Only staged controls with a fixed enum can confirm; never a
  // path, approval boolean, SQLite digest or cached root identifier.
  async function askChecked(stage:StageView):Promise<Choice>{
    try{
      const answer=await ask(stage);
      if(answer===null||(stage.action==="save"?answer==="confirm":answer==="selected"||answer==="wrong"))return answer;
      throw fail();
    }catch(error){await cancel(stage).catch(()=>{});throw error;}
  }
  return {
    resume:bindFileForgeResumeApi({
      async save(request){
        const stage=checkStage(await call("qa_controls_save_stage",{request}),"save");
        const answer=await askChecked(stage);
        if(answer===null){await cancel(stage);return false;}
        return call("qa_controls_save_confirm",{stageId:stage.id});
      },
      async choose(){
        const raw=await call("qa_controls_resume_stage");
        if(raw===null)return null;
        const stage=checkStage(raw,"resume"),choice=await askChecked(stage);
        if(choice===null){await cancel(stage);return null;}
        return call("qa_controls_resume_confirm",{stageId:stage.id,fixture:choice});
      },
    }),
    async choose(origin){
      if(origin!==null)throw fail();
      const stage=checkStage(await call("qa_controls_choose_stage"),"choose"),choice=await askChecked(stage);
      if(choice===null){await cancel(stage);return null;}
      return checkSelection(await call("qa_controls_choose_confirm",{stageId:stage.id,fixture:choice}));
    },
    async list(request){validateListRequest(request);return await call("qa_controls_list",{request}) as ListPage;},
    async inspect(entry){
      if(!isEntryRef(entry,entry.root_id))throw fail();
      return validateMetadata(await call("qa_controls_inspect",{entry}) as DisplayMetadata,entry);
    },
    async breadcrumb(root_id,parent){
      if(typeof root_id!=="string"||root_id.length>64||!/^root-[0-9]+$/.test(root_id)||(parent!==null&&!isEntryRef(parent,root_id)))throw fail();
      return validateBreadcrumb(await call("qa_controls_breadcrumb",{rootId:root_id,parent}) as BreadcrumbItem[],root_id,parent);
    },
    async close(rootId){
      if(typeof rootId!=="string"||rootId.length>64||!/^root-[0-9]+$/.test(rootId))throw fail();
      await call("qa_controls_close",{rootId});
    },
  };
}
export const controlsInvoke:ControlsInvoke=(command,args)=>invoke<unknown>(command,args);
export const collectEvidence=()=>invoke<unknown>("qa_controls_evidence");
