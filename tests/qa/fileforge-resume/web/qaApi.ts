import { invoke } from "@tauri-apps/api/core";
import {
  isEntryRef,validateListRequest,validateMetadata,validateBreadcrumb,
  type ListPage,type DisplayMetadata,type BreadcrumbItem,
} from "../../../../src/stitch/fileForgeCatalog";
import {checkSelection,type FileForgeNativeApi} from "../../../../src/stitch/fileForgeNativeApi";
import {bindFileForgeResumeApi} from "../../../../src/stitch/fileForgeResumeApi";

// Exact QA-only transport; never imports or activates the production adapter.
// The only folder choices are native, with a second native fixture allowlist.
export type QaInvoke=(command:string,args?:Record<string,unknown>)=>Promise<unknown>;
export function createQaApi(call:QaInvoke):FileForgeNativeApi{
  return {
    resume:bindFileForgeResumeApi({
      save:request=>call("qa_resume_save",{request}),
      choose:()=>call("qa_resume_choose"),
    }),
    async choose(origin){
      if(origin!==null)throw new Error("Les origines d’analyse sont interdites dans cette fixture.");
      const value=await call("qa_choose");
      return value===null?null:checkSelection(value);
    },
    async list(request){
      validateListRequest(request);
      return await call("qa_list",{request}) as ListPage;
    },
    async inspect(entry){
      if(!isEntryRef(entry,entry.root_id))throw new Error("Référence QA refusée.");
      return validateMetadata(await call("qa_inspect",{entry}) as DisplayMetadata,entry);
    },
    async breadcrumb(root_id,parent){
      if(typeof root_id!=="string"||!/^root-[0-9]+$/.test(root_id)||root_id.length>64||
        (parent!==null&&!isEntryRef(parent,root_id)))throw new Error("Fil d’Ariane QA refusé.");
      return validateBreadcrumb(await call("qa_breadcrumb",{rootId:root_id,parent}) as BreadcrumbItem[],root_id,parent);
    },
    async close(rootId){
      if(typeof rootId!=="string"||rootId.length>64||!/^root-[0-9]+$/.test(rootId))throw new Error("Racine QA refusée.");
      await call("qa_close",{rootId});
    },
  };
}
export const qaApi=createQaApi((command,args)=>invoke<unknown>(command,args));
export async function collectQaEvidence(){
  return invoke<unknown>("qa_evidence");
}
