import {useEffect,useRef,useState,type MouseEvent,type PointerEvent as ReactPointerEvent,type RefObject} from "react";

export type CopyPane="left"|"right";
type PaneRefs=Record<CopyPane,RefObject<HTMLElement|null>>;
type Gesture={source:CopyPane;button:HTMLButtonElement;pointerId:number;x:number;y:number;moved:boolean};
const THRESHOLD=8;

/** Internal pointer gesture only. No path, EntryRef, DataTransfer or IPC. */
export function useCopyIntentPointer(enabled:boolean,panes:PaneRefs,onStart:()=>void,onIntent:()=>void){
  const gesture=useRef<Gesture|null>(null);
  const suppressed=useRef<HTMLButtonElement|null>(null);
  const callbacks=useRef({onStart,onIntent});
  callbacks.current={onStart,onIntent};
  const [target,setTarget]=useState<CopyPane|null>(null);

  function cancel(suppressClick=true){
    const current=gesture.current;
    gesture.current=null;
    setTarget(null);
    if(!current)return;
    if(suppressClick)suppressed.current=current.button;
    try{
      if(current.button.hasPointerCapture?.(current.pointerId))current.button.releasePointerCapture(current.pointerId);
    }catch{/* capture may already be gone */}
  }

  function valid(current:Gesture){
    return current.button.isConnected&&!current.button.disabled&&!current.button.closest("[hidden]")&&
      current.button.hasAttribute("data-copy-intent-source")&&panes[current.source].current?.contains(current.button);
  }
  function crossed(current:Gesture,event:PointerEvent){
    return Math.hypot(event.clientX-current.x,event.clientY-current.y)>=THRESHOLD;
  }
  function hit(current:Gesture,event:PointerEvent):CopyPane|null{
    const other=current.source==="left"?"right":"left";
    const pane=panes[other].current;
    const element=current.button.ownerDocument.elementFromPoint?.(event.clientX,event.clientY);
    return pane?.isConnected&&!pane.closest("[hidden]")&&element&&pane.contains(element)?other:null;
  }

  useEffect(()=>{
    if(!enabled){cancel();return;}
    const move=(event:PointerEvent)=>{
      const current=gesture.current;
      if(!current||current.pointerId!==event.pointerId)return;
      if(!valid(current)||(event.buttons&1)===0){cancel();return;}
      current.moved ||= crossed(current,event);
      if(!current.moved)return;
      event.preventDefault();
      suppressed.current=current.button;
      setTarget(hit(current,event));
    };
    const up=(event:PointerEvent)=>{
      const current=gesture.current;
      if(!current||current.pointerId!==event.pointerId)return;
      current.moved ||= crossed(current,event);
      const accepted=event.button===0&&current.moved&&valid(current)&&hit(current,event)!==null;
      if(current.moved)event.preventDefault();
      cancel(current.moved);
      if(accepted)callbacks.current.onIntent();
    };
    const aborted=(event:PointerEvent)=>{if(gesture.current?.pointerId===event.pointerId)cancel();};
    // A new down for the same pointer proves the prior gesture ended outside
    // the document. Clear that stale state before the next button handler.
    const restarted=(event:PointerEvent)=>{if(gesture.current?.pointerId===event.pointerId)cancel();};
    const escape=(event:KeyboardEvent)=>{if(event.key==="Escape")cancel();};
    const hidden=()=>{if(document.hidden)cancel();};
    document.addEventListener("pointerdown",restarted,true);
    document.addEventListener("pointermove",move,true);
    document.addEventListener("pointerup",up,true);
    document.addEventListener("pointercancel",aborted,true);
    document.addEventListener("lostpointercapture",aborted,true);
    document.addEventListener("keydown",escape,true);
    document.addEventListener("visibilitychange",hidden);
    const blur=()=>cancel();
    window.addEventListener("blur",blur);
    return ()=>{
      document.removeEventListener("pointerdown",restarted,true);
      document.removeEventListener("pointermove",move,true);
      document.removeEventListener("pointerup",up,true);
      document.removeEventListener("pointercancel",aborted,true);
      document.removeEventListener("lostpointercapture",aborted,true);
      document.removeEventListener("keydown",escape,true);
      document.removeEventListener("visibilitychange",hidden);
      window.removeEventListener("blur",blur);
      cancel();
    };
    // The pane refs are stable for the workspace. The callbacks are updated
    // above so a rerender during a pointer gesture does not lose its capture.
  },[enabled,panes.left,panes.right]);

  function start(pane:CopyPane,event:ReactPointerEvent<HTMLButtonElement>){
    if(!enabled||!event.isPrimary||event.button!==0||gesture.current)return;
    const button=event.currentTarget;
    if(!button.isConnected||button.disabled||button.closest("[hidden]")||!panes[pane].current?.contains(button))return;
    suppressed.current=null;
    callbacks.current.onStart();
    gesture.current={source:pane,button,pointerId:event.pointerId,x:event.clientX,y:event.clientY,moved:false};
    try{button.setPointerCapture?.(event.pointerId);}catch{/* document listeners are the fallback */}
  }

  function consumeClick(event:MouseEvent<HTMLButtonElement>){
    if(event.detail!==0&&suppressed.current===event.currentTarget){
      suppressed.current=null;
      event.preventDefault();
      return true;
    }
    return false;
  }

  return {start,cancel,consumeClick,target};
}
