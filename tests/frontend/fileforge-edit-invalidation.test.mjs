import assert from "node:assert/strict";
import {test} from "node:test";
import {JSDOM} from "jsdom";
import {createServer} from "vite";
import React,{act} from "react";
import {createRoot} from "react-dom/client";

const deferred=()=>{let resolve;const promise=new Promise(r=>resolve=r);return {promise,resolve};};
const report=(id,status="completed",cached=false)=>({scan_id:id,root:"X:/fixture",status,complete:status==="completed",entry_count:2,file_count:2,logical_bytes:6,allocated_bytes:null,issue_count:0,entries:[],issues:[],visualization:{folders:[],types:[]},cached});
const dup=(id,scan_id)=>({job_id:id,scan_id,status:"completed",complete:true,candidate_count:2,hashed_count:2,group_count:1,issue_count:0,issues:[]});
const result=(root_id,status,scan_id=null,duplicate_job_id=null)=>({root_id,status,selection_revoked:status!=="cancelled",invalidated_analysis:{scan_id,duplicate_job_id},message:status==="cancelled"?"Annulé":"Action traitée"});

test("FileForge : invalidation exacte des analyses, réponses tardives refusées, cache historique et scan récent préservé",async()=>{
  const dom=new JSDOM("<!doctype html><body><div id='root'></div></body>",{url:"http://localhost/"});
  for(const name of ["window","document","location","localStorage","HTMLElement","Event","MouseEvent"])Object.defineProperty(globalThis,name,{value:dom.window[name],configurable:true});
  globalThis.IS_REACT_ACT_ENVIRONMENT=true;
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  let reactRoot,state,nextScan=0,nextJob=0,nextRoot=0,scanChoices=0,duplicateStarts=0,snapshotCalls=0,cacheLoads=0,cancels=0,fileReads=0,groupReads=0;
  let backendScan=null,backendDuplicate=null,nextStatus="completed",mode="cancelled",pendingEdit=null,lateFiles=null,lateGroups=null,transportError=false,lateSnapshot=null;
  const api={
    listVolumes:async()=>[],
    async chooseAndStart(){scanChoices++;backendScan=report(++nextScan,nextStatus);backendDuplicate=null;return {scan_id:nextScan,root:backendScan.root};},
    async snapshot(id){snapshotCalls++;if(lateSnapshot?.id===id)return lateSnapshot.promise;if(transportError)throw Error("transport indisponible");if(backendScan?.scan_id!==id)throw Error("Identifiant de scan inconnu.");return backendScan;},
    async cancel(){cancels++;},
    async files(id){fileReads++;if(lateFiles)return lateFiles.promise;return {scan_id:id,total:1,files:[]};},
    async startDuplicates(id){duplicateStarts++;backendDuplicate=dup(++nextJob,id);return backendDuplicate;},
    async duplicateSummary(id){assert.equal(id,backendDuplicate?.job_id);return backendDuplicate;},
    async duplicateGroups(id){groupReads++;if(lateGroups)return lateGroups.promise;return {job_id:id,total:1,groups:[]};},
    async duplicatePaths(){return {};},async reviewGroup(){return {};},
    async loadCache(){cacheLoads++;backendScan=report(++nextScan,"completed",true);backendDuplicate=null;return backendScan;},
    fileForgeApi:{async choose(){return {root_id:"root-"+(++nextRoot),initial_parent:null};},async close(){}},
    fileForgeEditApi:{async edit(request){
      if(mode==="cancelled")return result(request.root_id,"cancelled");
      if(mode==="refused")throw Error("Prévalidation refusée");
      if(mode==="transport-active"){transportError=true;throw Error("IPC non confirmé");}
      const old=backendScan?.scan_id??null,job=backendDuplicate?.job_id??null;
      backendScan=null;backendDuplicate=null;
      if(mode==="lost")throw Error("Réponse perdue");
      if(mode==="delayed"){await pendingEdit.promise;return result(request.root_id,"applied",old,job);}
      return result(request.root_id,mode,old,job);
    }}
  };
  try{
    const {useNative}=await server.ssrLoadModule("/src/stitch/useNative.ts");
    const {checkedEditResult}=await server.ssrLoadModule("/src/stitch/fileForgeEditApi.ts");
    assert.throws(()=>checkedEditResult(result("root-1","cancelled",1),"root-1"));
    assert.throws(()=>checkedEditResult({...result("root-1","applied"),invalidated_analysis:{scan_id:-1,duplicate_job_id:null}},"root-1"));
    assert.throws(()=>checkedEditResult({root_id:"root-1",status:"applied",selection_revoked:true,message:"missing ids"},"root-1"));
    function Probe({adapter=api}){state=useNative(adapter);return React.createElement("p",null,state.report?String(state.report.scan_id):"aucune");}
    reactRoot=createRoot(document.getElementById("root"));
    await act(async()=>reactRoot.render(React.createElement(Probe)));
    const chooseRoot=()=>act(async()=>state.fileForge.choose());
    const editRequest=()=>({kind:"rename",root_id:state.fileForge.selection.root_id,entry:{root_id:state.fileForge.selection.root_id,id:"entry-1"},name:"renamed.txt"});
    const edit=()=>act(async()=>state.fileForge.performEdit(editRequest()));
    await act(async()=>state.choose());
    assert.equal(state.report.scan_id,1);assert.equal(state.active,false);
    await act(async()=>state.startDuplicates());assert.equal(state.duplicate.job_id,1);
    await chooseRoot();
    const beforeCancel=snapshotCalls;
    await edit(); // Native cancellation: no effect or invalidation.
    assert.equal(state.report.scan_id,1);assert.equal(state.duplicate.job_id,1);assert.equal(snapshotCalls,beforeCancel);
    mode="refused";await edit(); // Pre-effect failure: read-only recheck preserves the current report.
    assert.equal(state.report.scan_id,1);assert.equal(state.duplicate.job_id,1);assert.equal(snapshotCalls,beforeCancel+1);
    await chooseRoot();
    lateFiles=deferred();lateGroups=deferred();
    const oldFiles=state.files(1,"path-asc",0,false,{}).then(()=>false,()=>true);
    const oldGroups=state.duplicateGroups(1,0).then(()=>false,()=>true);
    mode="uncertain";await edit();
    assert.equal(state.scan,null);assert.equal(state.report,null);assert.equal(state.duplicate,null);
    assert.equal(state.reportReceivedAt,null);assert.equal(state.duplicateReceivedAt,null);
    assert.match(state.scanError,/obsolète/);assert.equal(scanChoices,1);assert.equal(cancels,0);
    lateFiles.resolve({scan_id:1,total:1,files:[]});lateGroups.resolve({job_id:1,total:1,groups:[]});
    assert.equal(await oldFiles,true);assert.equal(await oldGroups,true);
    assert.equal(fileReads,1);assert.equal(groupReads,1);
    await assert.rejects(state.files(1,"path-asc",0,false,{}));await assert.rejects(state.duplicateGroups(1,0));
    assert.equal(fileReads,1);assert.equal(groupReads,1);
    // Explicit cache load is still possible, with a new ID, historical provenance,
    // never a fresh scan or new duplicate/hash authorization.
    await act(async()=>state.cacheAction("load"));assert.equal(cacheLoads,1);assert.equal(scanChoices,1);
    assert.equal(state.report.scan_id,2);assert.equal(state.report.cached,true);
    await act(async()=>state.startDuplicates());assert.equal(duplicateStarts,1);
    await act(async()=>state.choose());assert.equal(state.report.scan_id,3);assert.equal(state.report.cached,false);
    await chooseRoot();
    // Simulate an already-issued/stale callback selecting a new scan after the
    // kernel effect, but before its old-result IPC is delivered. Never revoke 4.
    const staleChoose=state.choose, request=editRequest();mode="delayed";pendingEdit=deferred();let operation;
    await act(async()=>{operation=state.fileForge.performEdit(request);await Promise.resolve();});
    assert.equal(state.fileForge.busy,true);
    await act(async()=>state.choose());assert.equal(scanChoices,2,"new callback is blocked during edit");
    await act(async()=>staleChoose());assert.equal(state.report.scan_id,4);
    await act(async()=>{pendingEdit.resolve();await operation;});
    assert.equal(state.scan.scan_id,4);assert.equal(state.report.scan_id,4);
    assert.equal(scanChoices,3);assert.equal(cancels,0);
    // A genuinely running scan rejected before the native kernel effect must
    // survive an ambiguous IPC failure and a communication error. No auto rescan.
    nextStatus="running";await act(async()=>state.choose());assert.equal(state.report.scan_id,5);assert.equal(state.active,true);
    await chooseRoot();mode="transport-active";await edit();
    assert.equal(state.scan.scan_id,5);assert.equal(state.report.status,"running");assert.equal(state.active,true);
    assert.match(state.scanError,/à vérifier/);assert.equal(cancels,0);assert.equal(scanChoices,4);
    transportError=false;await chooseRoot();mode="lost";await edit(); // Worker has finished natively before the kernel attempt; UI still saw running. Exact absence after lost response.
    assert.equal(state.scan,null);assert.equal(state.report,null);assert.equal(state.active,false);
    assert.match(state.scanError,/non confirmé/);assert.equal(scanChoices,4);assert.equal(cancels,0);
    // An old completed report's retry poll has an unresolved reply when a
    // newer explicit selection commits. Resolve before effect cleanup.
    nextStatus="completed";await act(async()=>state.choose());assert.equal(state.report.scan_id,6);
    lateSnapshot={id:6,...deferred()};
    await act(async()=>state.retryScan());
    const oldSnapshot=lateSnapshot;
    await act(async()=>{await state.choose();oldSnapshot.resolve(report(6));});
    lateSnapshot=null;assert.equal(state.scan.scan_id,7);assert.equal(state.report.scan_id,7);
    await chooseRoot();await act(async()=>state.startDuplicates());
    const staleFiles=state.files,staleChooseAfterAdapter=state.choose,staleEdit=state.fileForge.performEdit,oldRequest=editRequest();
    const replacement={...api};lateSnapshot={id:7,...deferred()};
    await act(async()=>state.retryScan());
    const priorSnapshot=lateSnapshot;
    await act(async()=>{reactRoot.render(React.createElement(Probe,{adapter:replacement}));});
    assert.equal(state.scan,null);assert.equal(state.report,null);assert.equal(state.duplicate,null);assert.equal(state.fileForge.selection,null);
    assert.match(state.scanError,/Moteur remplacé/);
    const priorChoices=scanChoices;
    await act(async()=>{await staleChooseAfterAdapter();await staleEdit(oldRequest);priorSnapshot.resolve(report(7));});
    lateSnapshot=null;assert.equal(scanChoices,priorChoices);assert.equal(state.report,null);
    await assert.rejects(staleFiles(7,"path-asc",0,false,{}));
    // Even a replacement wrapping the same backend is not permission to
    // reset revoked ID high-water. A replayed ID is rejected; a genuinely
    // newer explicit selection works without an automatic scan.
    nextScan=6;await act(async()=>state.choose());assert.equal(state.report,null);assert.equal(state.scan,null);
    await act(async()=>state.choose());assert.equal(state.report.scan_id,8);assert.equal(state.scan.scan_id,8);
    assert.equal(scanChoices,priorChoices+2);assert.equal(cancels,0);

  } finally {if(reactRoot)await act(async()=>reactRoot.unmount());await server.close();dom.window.close();}
});
