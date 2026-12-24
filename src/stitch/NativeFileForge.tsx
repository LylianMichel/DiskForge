import type { EditControls } from "./FileForgeEditControls";
import { useRef, useState } from "react";
import { FolderOpen, PanelLeft, Plus, X } from "lucide-react";
import { FileForgePagination } from "./FileForgePagination";
import type { EntryRef, FileDetailsCatalog } from "./fileForgeCatalog";
import type { NativeFileForge as NativeFileForgeState } from "./useFileForge";

const surface="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const button="inline-flex items-center gap-gutter-xs px-gutter-md py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";

export function FileForgeWorkspace({api,selection,edits}:{api:FileDetailsCatalog;selection:{root_id:string;initial_parent:EntryRef|null};edits?:EditControls}) {
  const [double,setDouble]=useState(false);
  const [tabs,setTabs]=useState([{id:1,parent:selection.initial_parent}]);
  const [active,setActive]=useState(1);
  const [next,setNext]=useState(2);
  const tabGroup=useRef<HTMLDivElement>(null);
  const create=(parent:EntryRef|null)=>{
    if(tabs.length>=8)return;
    setTabs(v=>[...v,{id:next,parent}]);setActive(next);setNext(v=>v+1);
  };
  const remove=(id:number)=>{
    if(tabs.length<=1)return;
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
          <button type="button" data-fileforge-tab={tab.id} className={button+(active===tab.id?" bg-light-primary-container dark:bg-dark-primary-container":"")} aria-pressed={active===tab.id} onClick={()=>setActive(tab.id)}>Onglet {tab.id}</button>
          {tabs.length>1&&<button type="button" className={button} aria-label={"Fermer l’onglet "+tab.id} onClick={()=>remove(tab.id)}><X className="w-4 h-4"/></button>}
        </span>)}
        <button type="button" className={button} disabled={tabs.length>=8} onClick={()=>create(null)}><Plus className="w-4 h-4"/>Nouvel onglet</button>
      </div>
      <button type="button" className={button} aria-pressed={double} onClick={()=>setDouble(v=>!v)}><PanelLeft className="w-4 h-4"/>Double panneau</button>
    </div>
    <div className={"grid gap-gutter-md "+(double?"grid-cols-1 xl:grid-cols-2":"grid-cols-1")}>
      <section aria-label="Panneau gauche FileForge" className="min-w-0">
        {tabs.map(tab=><div key={tab.id} hidden={tab.id!==active}>
          <FileForgePagination catalog={api} detailsCatalog={api} rootId={selection.root_id} mode="native" initialParent={tab.parent} edits={edits}/>
        </div>)}
      </section>
      {double&&<section aria-label="Panneau droit FileForge" className="min-w-0">
        <FileForgePagination catalog={api} detailsCatalog={api} rootId={selection.root_id} mode="native" edits={edits}/>
      </section>}
    </div>
  </>;
}
export function NativeFileForge({session}:{session:NativeFileForgeState}){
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
      {session.selection&&<FileForgeWorkspace key={session.selection.root_id} api={session.api} selection={session.selection} edits={session.editApi?{busy:session.busy,execute:session.performEdit}:undefined}/>}
    </div>
    {!session.selection&&!session.busy&&<p className={muted}>Aucun accès FileForge tant qu’un dossier n’a pas été choisi.</p>}
  </section>;
}
