import { type FormEvent } from "react";
import { FolderPlus, Pencil } from "lucide-react";
import type { EntryRef, FileItem } from "./fileForgeCatalog";
import type { NativeEditRequest } from "./fileForgeEditApi";
import { entryName } from "./fileForgeIntelligence";

export type EditControls={busy:boolean;execute(request:NativeEditRequest):Promise<void>};
const button="inline-flex items-center gap-gutter-xs px-gutter-sm py-gutter-xs rounded-md border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-accent";
const field="w-full rounded bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant px-gutter-sm py-gutter-xs min-w-0";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";

export function FileForgeEditControls({controls,rootId,parent,selected}:{controls:EditControls;rootId:string;parent:EntryRef|null;selected:FileItem|null}){
  const renameable=selected&&(selected.kind==="directory"||selected.kind==="file")?selected:null;
  const submit=(event:FormEvent<HTMLFormElement>,kind:NativeEditRequest["kind"])=>{
    event.preventDefault();
    if(controls.busy)return;
    const name=String(new window.FormData(event.currentTarget).get("name")??"");
    if(!name.trim()||name.length>255)return;
    if(kind==="create_directory")void controls.execute({kind,root_id:rootId,parent,name});
    else if(renameable)void controls.execute({kind,root_id:rootId,entry:renameable.entry_ref,name});
  };
  return <section aria-label="Opérations locales FileForge" className="min-w-0 flex flex-col gap-gutter-sm border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-sm">
    <h3 className="font-title text-title-md">Création et renommage protégés</h3>
    <p className={muted+" text-body-sm"}>Windows NTFS local uniquement. Un dialogue système présente l’action exacte avant toute modification. Aucun écrasement, déplacement ou suppression. Après opération, resélectionnez la racine.</p>
    <div className="fileforge-edit-fields">
    <form className="min-w-0 flex flex-wrap gap-gutter-xs items-end" aria-label="Créer un dossier" onSubmit={e=>submit(e,"create_directory")}>
      <label className="flex flex-1 min-w-0 flex-col gap-gutter-xs">Nouveau dossier dans ce dossier<input className={field} name="name" required maxLength={255} disabled={controls.busy}/></label>
      <button className={button} type="submit" disabled={controls.busy}><FolderPlus className="w-4 h-4"/>Créer un dossier</button>
    </form>
    <form className="min-w-0 flex flex-wrap gap-gutter-xs items-end" aria-label="Renommer l’entrée" onSubmit={e=>submit(e,"rename")}>
      <label className="flex flex-1 min-w-0 flex-col gap-gutter-xs">Nouveau nom de l’entrée<input className={field} name="name" required maxLength={255} disabled={controls.busy||!renameable}/></label>
      <button className={button} type="submit" disabled={controls.busy||!renameable}><Pencil className="w-4 h-4"/>Renommer</button>
    </form>
    </div>
    <p className={muted+" text-body-sm [overflow-wrap:anywhere]"} title={renameable?.display_path}>{renameable?"Entrée sélectionnée : "+entryName(renameable):"Utilisez Détails pour choisir l’entrée à renommer."}</p>
  </section>;
}
