import assert from "node:assert/strict";
import {test} from "node:test";
import {createServer} from "vite";
import React from "react";

test("NativeScreen #673 forwards the display locale to the localized routes",async()=>{
  const server=await createServer({server:{middlewareMode:true,ws:false},appType:"custom"});
  try{
    const {NativeScreen}=await server.ssrLoadModule("/src/stitch/NativeScreens.tsx");
    const {NativeFileForge}=await server.ssrLoadModule("/src/stitch/NativeFileForge.tsx");
    const {NativeDuplicates}=await server.ssrLoadModule("/src/stitch/NativeDuplicates.tsx");
    const {NativeTransfer,NativeTransferHistory}=await server.ssrLoadModule("/src/stitch/NativeTransfer.tsx");
    // Inspect the pure route element tree only. Child components are not mounted;
    // these inert fixture references contain no native API or real files.
    const fileForge=Object.freeze({api:null,selection:null,busy:false,error:null});
    const transferApi=Object.freeze({});
    const state=Object.freeze({fileForge,transferApi,transfer:Object.freeze({available:false}),
      report:Object.freeze({scan_id:21,status:"completed",cached:false}),
      active:false,choosing:false,cacheBusy:false,duplicateBusy:false});
    const toggleTheme=()=>assert.fail("Unexpected theme action");
    const routes=[["explorateur",NativeFileForge],["doublons",NativeDuplicates],["historique",NativeTransferHistory],["transfert",NativeTransfer]];
    function collect(element,type,result=[]){
      if(!React.isValidElement(element))return result;
      if(element.type===type)result.push(element);
      React.Children.forEach(element.props.children,child=>collect(child,type,result));
      return result;
    }
    for(const [page,type] of routes){
      for(const locale of [undefined,"en","fr"]){
        const tree=NativeScreen({page,theme:"dark",toggleTheme,state,locale});
        const nodes=collect(tree,type);
        assert.equal(nodes.length,1);
        for(const [,other] of routes)if(other!==type)assert.equal(collect(tree,other).length,0);
        const {props,key}=nodes[0];
        assert.equal(props.locale,locale??"fr");
        if(type===NativeFileForge){
          assert.equal(props.session,fileForge);
          assert.equal(props.copyIntentAvailable,false);
          assert.equal(key,null);
        }else if(type===NativeDuplicates){
          assert.equal(props.state,state);
          assert.equal(key,"21");
        }else{
          assert.equal(props.api,transferApi);
          if(type===NativeTransfer)assert.equal(props.transfer,state.transfer);
          assert.equal(key,null);
        }
      }
    }
  }finally{await server.close();}
});
