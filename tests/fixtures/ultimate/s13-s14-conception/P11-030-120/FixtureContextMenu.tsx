import {useEffect,useLayoutEffect,useRef} from "react";
import {menuFocus,type Action,type ActionId} from "./menuPolicy";

/** Fixture-only presentation. No file paths, native calls or operation authority. */
export function FixtureContextMenu({actions,onSelect,onDismiss,returnFocus}:{
  actions:readonly Action[];
  onSelect:(id:ActionId)=>void;
  onDismiss:()=>void;
  returnFocus:HTMLElement|null;
}){
  const menu=useRef<HTMLDivElement>(null);
  const items=useRef(new Map<ActionId,HTMLButtonElement>());
  const dismissed=useRef(false);

  function focus(id:ActionId|null){
    const button=id===null?null:items.current.get(id);
    if(button&&!button.disabled)button.focus();
    else menu.current?.focus();
  }
  function dismiss(restore:boolean){
    if(dismissed.current)return;
    dismissed.current=true;
    onDismiss();
    if(restore&&returnFocus?.isConnected)returnFocus.focus();
  }

  // Repair focus when immutable fixture actions change. No action is invoked here.
  useLayoutEffect(()=>{
    const current=document.activeElement;
    if(current instanceof HTMLButtonElement&&menu.current?.contains(current)&&!current.disabled)return;
    focus(menuFocus(actions,null,"Home"));
  },[actions]);

  useEffect(()=>{
    const outside=(event:PointerEvent)=>{
      if(event.target instanceof Node&&!menu.current?.contains(event.target))dismiss(false);
    };
    document.addEventListener("pointerdown",outside);
    return ()=>document.removeEventListener("pointerdown",outside);
  },[onDismiss]);

  return <div ref={menu} role="menu" aria-label="Actions de la sélection fictive" tabIndex={-1}
    onKeyDown={event=>{
      const key=event.key;
      if(key==="Escape"){event.preventDefault();event.stopPropagation();dismiss(true);return;}
      if(key!=="ArrowUp"&&key!=="ArrowDown"&&key!=="Home"&&key!=="End")return;
      event.preventDefault();
      const current=actions.find(a=>items.current.get(a.id)===document.activeElement)?.id??null;
      focus(menuFocus(actions,current,key));
    }}
    onBlur={event=>{
      if(event.relatedTarget instanceof Node&&!event.currentTarget.contains(event.relatedTarget))dismiss(false);
    }}>
    {actions.map(action=><button key={action.id} type="button" role="menuitem"
      ref={button=>{if(button)items.current.set(action.id,button);else items.current.delete(action.id);}}
      tabIndex={-1} disabled={!action.enabled} aria-disabled={!action.enabled}
      title={action.reason??undefined}
      onClick={()=>{
        if(!action.enabled||dismissed.current)return;
        onSelect(action.id);
        dismiss(true);
      }}>{action.label}</button>)}
  </div>;
}
