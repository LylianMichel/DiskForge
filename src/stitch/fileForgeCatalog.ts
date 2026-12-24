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
export const MAX_PAGE_ITEMS = 200;
export const FIXTURE_ROOT = "fixture-files";
const ident = /^[A-Za-z0-9_-]{1,64}$/;
export function validateListRequest(request: ListRequest): void {
  if (!ident.test(request.root_id) || (request.parent && (!ident.test(request.parent.id) || request.parent.root_id !== request.root_id))) throw new Error("Référence invalide.");
  if (!Number.isSafeInteger(request.offset) || request.offset < 0 || !Number.isSafeInteger(request.limit) || request.limit < 1 || request.limit > MAX_PAGE_ITEMS || !Number.isSafeInteger(request.offset + request.limit)) throw new Error("Pagination invalide.");
}
function fixtureItem(id: string, label: string, kind: FileKind, size: number|null = null): FileItem {
  return {entry_ref:{ root_id:FIXTURE_ROOT, id }, display_path: "X:\\FileForgeFixture\\" + label, kind, size_bytes:size, modified_unix_seconds:null};
}
export function fixtureCatalog(): FileCatalog {
  // Synthetic projection of the #92 fixture, extended by 245 ordinary directories
  // to exercise pagination. Neither paths nor IDs are passed to an OS API.
  const entries = [
    fixtureItem("folder","Dossiers","directory"),
    fixtureItem("empty-folder","Dossier vide","directory"),
    fixtureItem("denied-folder","Accès simulé refusé","directory"),
    fixtureItem("absent-folder","Volume simulé absent","directory"),
    fixtureItem("empty","vide.txt","file",0),
    fixtureItem("unknown","mesure-inconnue.bin","file"),
    fixtureItem("link","lien-fictif","symlink"),
    ...Array.from({length:245},(_,i)=>fixtureItem("dir-"+i,"Dossier "+String(i+1).padStart(3,"0"),"directory")),
  ];
  return {
    async list(request) {
      validateListRequest(request);
      if (request.root_id!==FIXTURE_ROOT) throw new Error("Racine inconnue.");
      const id=request.parent?.id;
      if(id==="denied-folder") throw new Error("Accès refusé (fixture).");
      if(id==="absent-folder") throw new Error("Volume indisponible (fixture).");
      if(id!==undefined && !entries.some(x=>x.entry_ref.id===id&&x.kind==="directory")) throw new Error("Dossier indisponible.");
      const items=id===undefined?entries:id==="folder"?[fixtureItem("unicode","Dossiers\\épreuve.txt","file",42)]:[];
      return {items:items.slice(request.offset,request.offset+request.limit),offset:request.offset,total:items.length};
    },
  };
}
