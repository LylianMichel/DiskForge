/** Renderer projection of P11-006; identifiers correlate fixture entries, never OS authority. */
import { isContract, VERSION, type Entry } from "./contracts/v1";
export type EntryRef = NonNullable<Entry["entry_ref"]>;
export type FileKind = Entry["kind"];
export type FileItem = Omit<Entry, "entry_ref"> & { entry_ref: EntryRef };
export function isFileItem(item: unknown, rootId: string): item is FileItem {
  const envelope={version:VERSION,payload:{type:"entry",data:item}};
  if(!isContract(envelope)||envelope.payload.type!=="entry")return false;
  const entry=envelope.payload.data;
  return entry.entry_ref!==null && entry.entry_ref.root_id===rootId && (entry.kind==="file" || entry.size_bytes===null);
}
export type ListRequest = { root_id: string; parent: EntryRef|null; offset: number; limit: number };
export type ListPage = { items: FileItem[]; offset: number; total: number };
export interface FileCatalog {
  list(request: ListRequest): Promise<ListPage>;
}
/** Explicit display-only projection: no path in metadata or breadcrumb DTO. */
export type DisplayMetadata = { entry_ref: EntryRef; label: string; kind: FileKind; size_bytes: number|null; modified_unix_seconds: number|null };
export type BreadcrumbItem = { label: string; entry_ref: EntryRef|null };
export interface FileDetailsCatalog extends FileCatalog {
  inspect(ref: EntryRef): Promise<DisplayMetadata>;
  breadcrumb(root_id: string, parent: EntryRef|null): Promise<BreadcrumbItem[]>;
}
export const MAX_PAGE_ITEMS = 200;
export const FIXTURE_ROOT = "fixture-files";
const ident=(value:unknown):value is string=>typeof value==="string"&&value.length>=1&&value.length<=64&&!/[^A-Za-z0-9_-]/u.test(value);
function exactFields(value:unknown,fields:string[]):boolean {
  if(typeof value!=="object"||value===null||Array.isArray(value))return false;
  const proto=Object.getPrototypeOf(value);
  if(proto!==Object.prototype&&proto!==null)return false;
  const descriptors=Object.getOwnPropertyDescriptors(value);
  return Reflect.ownKeys(descriptors).length===fields.length&&fields.every(k=>Object.prototype.hasOwnProperty.call(descriptors,k)&&"value" in descriptors[k]&&descriptors[k].enumerable);
}
export function isEntryRef(ref:unknown,root:string):ref is EntryRef {
  if(!exactFields(ref,["root_id","id"]))return false;
  const r=ref as EntryRef;
  return typeof r.root_id==="string"&&ident(r.root_id)&&r.root_id===root&&typeof r.id==="string"&&ident(r.id);
}
export function validateListRequest(request: ListRequest): void {
  if (typeof request.root_id!=="string"||!ident(request.root_id) || (request.parent!==null&&!isEntryRef(request.parent,request.root_id))) throw new Error("Référence invalide.");
  if (!Number.isSafeInteger(request.offset) || request.offset < 0 || !Number.isSafeInteger(request.limit) || request.limit < 1 || request.limit > MAX_PAGE_ITEMS || !Number.isSafeInteger(request.offset + request.limit)) throw new Error("Pagination invalide.");
}
function safeLabel(label:unknown):label is string {
  return typeof label==="string"&&label.trim().length>0&&label===label.trim()&&label.length<=256&&label!=="."&&label!==".."&&!label.includes(":")&&!/[\\/\u0000-\u001f\u007f-\u009f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069]/u.test(label);
}
export function validateMetadata(value:DisplayMetadata,expected:EntryRef):DisplayMetadata {
  if(!exactFields(value,["entry_ref","label","kind","size_bytes","modified_unix_seconds"])||
    !isEntryRef(value.entry_ref,expected.root_id)||value.entry_ref.id!==expected.id||!safeLabel(value.label)||
    !isFileItem({entry_ref:value.entry_ref,display_path:value.label,kind:value.kind,size_bytes:value.size_bytes,modified_unix_seconds:value.modified_unix_seconds},expected.root_id)||
    (value.modified_unix_seconds!==null&&Math.abs(value.modified_unix_seconds)>8_640_000_000_000))
    throw new Error("Métadonnées incohérentes.");
  return value;
}
export function validateBreadcrumb(value:BreadcrumbItem[],root:string,parent:EntryRef|null):BreadcrumbItem[] {
  if(!Array.isArray(value)||value.length<1||value.length>65)throw new Error("Fil d’Ariane incohérent.");
  const seen=new Set<string>();
  for(let i=0;i<value.length;i++){
    const item=value[i];
    if(!exactFields(item,["label","entry_ref"])||!safeLabel(item.label))throw new Error("Libellé incohérent.");
    if(i===0){if(item.entry_ref!==null)throw new Error("Racine incohérente.");continue;}
    if(!isEntryRef(item.entry_ref,root)||seen.has(item.entry_ref.id))throw new Error("Référence incohérente.");
    seen.add(item.entry_ref.id);
  }
  const last=value[value.length-1].entry_ref;
  if(parent===null?last!==null:(!isEntryRef(parent,root)||!isEntryRef(last,root)||last.id!==parent.id))
    throw new Error("Dossier incohérent.");
  return value;
}
type FixtureEntry={item:FileItem;label:string;parent:EntryRef|null;failure?:string};
function fixtureEntry(id:string,label:string,kind:FileKind,size:number|null=null,parent:EntryRef|null=null,displayPath?:string,failure?:string):FixtureEntry {
  return {label,parent,failure,item:{entry_ref:{root_id:FIXTURE_ROOT,id},display_path:displayPath??"X:\\FileForgeFixture\\"+label,kind,size_bytes:size,modified_unix_seconds:id==="empty"?1_700_000_000:id==="unicode"?1_700_000_001:null}};
}
export function fixtureCatalog(): FileDetailsCatalog {
  // Synthetic projection of the #92 fixture, extended by 245 ordinary directories
  // to exercise pagination. Neither paths nor IDs are passed to an OS API.
  const entries = [
    fixtureEntry("folder","Dossiers","directory"),
    fixtureEntry("empty-folder","Dossier vide","directory"),
    fixtureEntry("denied-folder","Accès simulé refusé","directory",null,null,undefined,"Accès refusé (fixture)."),
    fixtureEntry("absent-folder","Volume simulé absent","directory",null,null,undefined,"Volume indisponible (fixture)."),
    fixtureEntry("empty","vide.txt","file",0),
    fixtureEntry("unknown","mesure-inconnue.bin","file"),
    fixtureEntry("link","lien-fictif","symlink"),
    ...Array.from({length:245},(_,i)=>fixtureEntry("dir-"+i,"Dossier "+String(i+1).padStart(3,"0"),"directory")),
    fixtureEntry("unicode","épreuve.txt","file",42,{root_id:FIXTURE_ROOT,id:"folder"},"X:\\FileForgeFixture\\Dossiers\\épreuve.txt"),
  ];
  const lookup=(ref:EntryRef):FixtureEntry=>{
    if(!isEntryRef(ref,FIXTURE_ROOT))throw new Error("Racine inconnue.");
    const found=entries.find(x=>x.item.entry_ref.id===ref.id);
    if(!found)throw new Error("Entrée indisponible.");
    if(found.failure)throw new Error(found.failure);
    return found;
  };
  const requireFolder=(ref:EntryRef):FixtureEntry=>{
    const found=lookup(ref);
    if(found.item.kind!=="directory")throw new Error("Dossier indisponible.");
    return found;
  };
  return {
    async list(request) {
      validateListRequest(request);
      if (request.root_id!==FIXTURE_ROOT) throw new Error("Racine inconnue.");
      if(request.parent!==null)requireFolder(request.parent);
      const items=entries.filter(x=>x.parent?.id===request.parent?.id).map(x=>x.item);
      return {items:items.slice(request.offset,request.offset+request.limit),offset:request.offset,total:items.length};
    },
    async inspect(ref) {
      const found=lookup(ref);
      const {entry_ref,kind,size_bytes,modified_unix_seconds}=found.item;
      return validateMetadata({entry_ref,kind,size_bytes,modified_unix_seconds,label:found.label},ref);
    },
    async breadcrumb(root,parent) {
      if(root!==FIXTURE_ROOT)throw new Error("Racine inconnue.");
      const chain:BreadcrumbItem[]=[];
      const seen=new Set<string>();
      let current=parent;
      while(current!==null){
        const found=requireFolder(current);
        if(seen.has(current.id)||chain.length>=64)throw new Error("Fil d’Ariane incohérent.");
        seen.add(current.id);
        chain.unshift({label:found.label,entry_ref:found.item.entry_ref});
        current=found.parent;
      }
      chain.unshift({label:"Racine fictive",entry_ref:null});
      return validateBreadcrumb(chain,root,parent);
    },
  };
}
