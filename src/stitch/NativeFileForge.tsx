import { FileForgeLayoutLoad, FileForgeLayoutSave } from "./FileForgeSessionControls";
import { checkLayout, MAX_LAYOUT_TABS, type FileForgeLayout, type FileForgeLayoutApi } from "./fileForgeSessionApi";
import type { FileForgeViewMode } from "./fileforge/FileForgePresentation";
import type { EditControls } from "./FileForgeEditControls";
import { useEffect, useRef, useState, type PointerEvent, type MouseEvent, type KeyboardEvent } from "react";
import { useCopyIntentPointer, type CopyPane } from "./fileForgeCopyIntent";
import { FolderOpen, PanelLeft, Plus, X } from "lucide-react";
import { FileForgePagination, fileForgeScopeKey } from "./FileForgePagination";
import type { EntryRef, FileDetailsCatalog } from "./fileForgeCatalog";
import type { NativeFileForge as NativeFileForgeState } from "./useFileForge";

const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const button="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";

type WorkspaceProps={api:FileDetailsCatalog;selection:{root_id:string;initial_parent:EntryRef|null};edits?:EditControls;copyIntentAvailable?:boolean;layoutApi?:FileForgeLayoutApi;initialLayout?:FileForgeLayout;layoutBlocked?:boolean};
export function FileForgeWorkspace(props:WorkspaceProps) {
  const {api,selection}=props;
  // A fresh origin (for example a different treemap result) must not retain
  // hidden tabs or intentions of the previous explicit selection.
  return <ScopedWorkspace key={fileForgeScopeKey(api,selection.root_id,"native",selection.initial_parent)} {...props}/>;
}
function ScopedWorkspace({api,selection,edits,copyIntentAvailable=false,layoutApi,initialLayout,layoutBlocked=false}:WorkspaceProps) {
  // The actual root was selected just before mounting. Restored tabs start
  // from that root only; no persisted path or previous ID is available.
  const [layout]=useState(()=>initialLayout?checkLayout(initialLayout):null);
  const [double,setDouble]=useState(layout?.right_mode!=null);
  const [rightMode,setRightMode]=useState<FileForgeViewMode>(layout?.right_mode??"list");
  const [tabs,setTabs]=useState<{id:number;parent:EntryRef|null;view:FileForgeViewMode}[]>(()=>layout?layout.tabs.map((view,index)=>({id:index+1,parent:null,view})):[{id:1,parent:selection.initial_parent,view:"list"}]);
  const [active,setActive]=useState((layout?.active??0)+1);
  const [next,setNext]=useState((layout?.tabs.length??1)+1);
  const tabGroup=useRef<HTMLDivElement>(null);
  const [intention,setIntention]=useState(false);
  const [keyboardSource,setKeyboardSource]=useState<CopyPane|null>(null);
  const keyboardSourceButton=useRef<HTMLButtonElement|null>(null);
  const leftPane=useRef<HTMLElement>(null);
  const rightPane=useRef<HTMLElement>(null);
  const focusIntentNext=useRef(false);
  const intentContinue=useRef<HTMLButtonElement|null>(null);
  // The keyboard target disappears when accepted. Move focus only after
  // explicit click/keyboard intent, never issue any native operation here.
  useEffect(()=>{
    if(intention&&focusIntentNext.current){focusIntentNext.current=false;intentContinue.current?.focus();}
  },[intention]);
  const enabled=double&&copyIntentAvailable;
  const clearState=()=>{focusIntentNext.current=false;keyboardSourceButton.current=null;setKeyboardSource(null);setIntention(false);};
  const pointer=useCopyIntentPointer(enabled,{left:leftPane,right:rightPane},clearState,()=>{clearState();setIntention(true);});
  const clear=()=>{pointer.cancel();clearState();};
  const sourceControls=(pane:CopyPane)=>enabled?{
    start:(event:PointerEvent<HTMLButtonElement>)=>pointer.start(pane,event),
    choose:(event:MouseEvent<HTMLButtonElement>)=>{if(pointer.consumeClick(event))return;clear();keyboardSourceButton.current=event.currentTarget;setKeyboardSource(pane);},
  }:undefined;
  const cancelKeyboardIntent=(event:KeyboardEvent<HTMLElement>)=>{
    if(event.key!=="Escape"||keyboardSource===null||event.defaultPrevented)return;
    const target=event.target;
    // Do not override Escape in a search field or other native form control.
    if(target instanceof HTMLElement&&target.closest("input, select, textarea, [contenteditable=true]"))return;
    event.preventDefault();
    const source=keyboardSourceButton.current;
    clear();
    if(source?.isConnected&&!source.disabled&&!source.closest("[hidden]"))source.focus();
    else tabGroup.current?.querySelector<HTMLButtonElement>(`[data-fileforge-tab="${active}"]`)?.focus();
  };
  const keyboardTarget=(pane:CopyPane)=>enabled&&keyboardSource!==null&&keyboardSource!==pane
    ?<button className={button} type="button" onClick={()=>{clear();focusIntentNext.current=true;setIntention(true);}}>Marquer ce panneau comme destination</button>:null;
  const focusCopy=()=>{
    const panel=document.getElementById("fileforge-native-copy");
    panel?.focus();panel?.scrollIntoView?.({block:"start"});
  };

  const create=(parent:EntryRef|null)=>{
    if(tabs.length>=MAX_LAYOUT_TABS)return;
    clear();
    setTabs(v=>[...v,{id:next,parent,view:"list"}]);setActive(next);setNext(v=>v+1);
  };
  const remove=(id:number)=>{
    if(tabs.length<=1)return;
    clear();
    const remaining=tabs.filter(tab=>tab.id!==id);
    const nextActive=active===id?remaining[0].id:active;
    setTabs(remaining);setActive(nextActive);
    // The remaining tab button already exists; retain focus instead of
    // leaving it on the close button which is about to be removed.
    tabGroup.current?.querySelector<HTMLButtonElement>(`[data-fileforge-tab="${nextActive}"]`)?.focus();
  };
  return <>
    <div className="flex flex-wrap gap-gutter-xs items-center justify-between">
      <div ref={tabGroup} role="group" aria-label="Onglets FileForge" className="flex flex-wrap items-center gap-gutter-xs">
        {tabs.map(tab=><span className="flex gap-gutter-xs" key={tab.id}>
          <button type="button" data-fileforge-tab={tab.id} className={button+(active===tab.id?" bg-light-primary-container dark:bg-dark-primary-container":"")} aria-pressed={active===tab.id} onClick={()=>{clear();setActive(tab.id);}}>Onglet {tab.id}</button>
          {tabs.length>1&&<button type="button" className={button} aria-label={"Fermer l’onglet "+tab.id} onClick={()=>remove(tab.id)}><X className="w-4 h-4"/></button>}
        </span>)}
        <button type="button" className={button} disabled={tabs.length>=MAX_LAYOUT_TABS} onClick={()=>create(null)}><Plus className="w-4 h-4"/>Nouvel onglet</button>
      </div>
      <button type="button" className={button} aria-pressed={double} onClick={()=>{clear();setDouble(v=>!v);}}><PanelLeft className="w-4 h-4"/>Double panneau</button>
    </div>
    {layoutApi&&<FileForgeLayoutSave api={layoutApi} blocked={layoutBlocked} layout={{version:1,tabs:tabs.map(tab=>tab.view),active:tabs.findIndex(tab=>tab.id===active),right_mode:double?rightMode:null}}/>}
    {enabled&&<section aria-label="Intention de copie FileForge" className={surface+" p-gutter-md flex flex-col gap-gutter-xs"}>
      <p className={muted+" text-body-sm"}>Maintenez puis glissez le bouton Intention de copie d’un fichier ordinaire vers l’autre panneau, ou cliquez sur ce bouton puis sur Marquer ce panneau comme destination. Aucun chemin ou identifiant n’est transmis. Aucune opération ne démarre ici.</p>
      {pointer.target!==null&&<p role="status">Relâchez sur le panneau opposé pour marquer l’intention.</p>}
      {keyboardSource!==null&&<p role="status">Choisissez l’autre panneau pour marquer l’intention. Échap annule ce choix.</p>}
      {intention&&<><p role="status">Intention marquée. Ce geste n’a lancé aucune copie. Le fichier et le dossier cible doivent être choisis à nouveau dans les dialogues natifs, puis confirmés.</p><div className="flex flex-wrap gap-gutter-xs"><button className={button} type="button" aria-controls="fileforge-native-copy" ref={intentContinue} onClick={focusCopy}>Aller à la copie native</button><button type="button" className={button} onClick={clear}>Effacer l’intention</button></div></>}
    </section>}
    <div className={"grid gap-gutter-md "+(double?"grid-cols-1 xl:grid-cols-2":"grid-cols-1")}>
      <section ref={leftPane} aria-label="Panneau gauche FileForge" onKeyDown={cancelKeyboardIntent} data-copy-intent-target={pointer.target==="left"?"true":undefined} className={"min-w-0 "+(pointer.target==="left"?"ring-2 ring-accent rounded-md":"")}>
        {keyboardTarget("left")}
        {tabs.map(tab=><div key={tab.id} hidden={tab.id!==active}>
          <FileForgePagination catalog={api} detailsCatalog={api} rootId={selection.root_id} mode="native" initialParent={tab.parent} edits={edits} copyIntent={sourceControls("left")} viewMode={tab.view} onViewModeChange={view=>setTabs(items=>items.map(item=>item.id===tab.id?{...item,view}:item))}/>
        </div>)}
      </section>
      {double&&<section ref={rightPane} aria-label="Panneau droit FileForge" onKeyDown={cancelKeyboardIntent} data-copy-intent-target={pointer.target==="right"?"true":undefined} className={"min-w-0 "+(pointer.target==="right"?"ring-2 ring-accent rounded-md":"")}>
        {keyboardTarget("right")}
        <FileForgePagination catalog={api} detailsCatalog={api} rootId={selection.root_id} mode="native" edits={edits} copyIntent={sourceControls("right")} viewMode={rightMode} onViewModeChange={setRightMode}/>
      </section>}
    </div>
  </>;
}
export function NativeFileForge({session,copyIntentAvailable=false}:{session:NativeFileForgeState;copyIntentAvailable?:boolean}){
  if(!session.api)return null;
  return <section aria-label="FileForge natif" className={surface+" p-gutter-lg flex flex-col gap-gutter-lg"}>
    <header className="flex gap-gutter-md items-start justify-between flex-wrap">
      <div><h2 className="font-headline text-headline-md">FileForge — navigation locale</h2>
        <p className={muted+" text-body-sm"}>Intégration partielle. Le catalogue ne lit aucun contenu. Choisissez explicitement un dossier. La création et le renommage exigent une confirmation système ; la copie vérifiée possède son propre parcours de sélection et confirmation. Aucune ouverture, suppression ou migration de fichier dans ce navigateur.</p>
        <p className={muted+" text-body-sm"}>Les pages sont des observations de la session ; choisissez de nouveau la racine pour actualiser. Aucun index cache n’accorde d’accès.</p>
      </div>
      <div className="flex gap-gutter-xs flex-wrap">
        <button type="button" className={button} disabled={session.busy} onClick={()=>void session.choose()}><FolderOpen className="w-4 h-4"/>Choisir la racine FileForge</button>
        {session.selection&&<button type="button" className={button} disabled={session.busy} onClick={()=>void session.close()}>Fermer la racine FileForge</button>}
      </div>
    </header>
    {session.operationMessage&&<p role="status">{session.operationMessage}</p>}
    {session.error&&<p role="alert" className="text-light-error dark:text-dark-error">{session.error}</p>}
    {session.busy&&<p role="status">Sélection en cours…</p>}
    <div hidden={session.busy}>
      {session.selection&&<FileForgeWorkspace key={session.selection.root_id} api={session.api} selection={session.selection} copyIntentAvailable={copyIntentAvailable} layoutApi={session.api.layout} initialLayout={session.restoredLayout?.root_id===session.selection.root_id?session.restoredLayout.layout:undefined} layoutBlocked={session.busy} edits={session.editApi?{busy:session.busy,execute:session.performEdit}:undefined}/>}
    </div>
    {!session.selection&&session.api.layout&&<FileForgeLayoutLoad key={fileForgeScopeKey(session.api,"layout","native",null)} api={session.api.layout} blocked={session.busy} onRestore={session.chooseRestoredLayout}/>}
    {!session.selection&&!session.busy&&<p className={muted}>Aucun accès FileForge tant qu’un dossier n’a pas été choisi.</p>}
  </section>;
}
