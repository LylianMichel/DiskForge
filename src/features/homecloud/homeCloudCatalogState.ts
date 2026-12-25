// Display-only projection of the bounded P29-022 catalogue. No transport,
// credentials, paths, local file references, grants, or default fixture.
export const CATALOG_PAGE_SIZE = 64;
export const CATALOG_MAX_TOTAL = 4096;
export type HomeCloudCatalogItem = Readonly<{id:string; kind:"folder"|"file"; label:string; sizeBytes:number|null}>;
export type CatalogPage = Readonly<{kind:"page";items:readonly HomeCloudCatalogItem[];offset:number;total:number;limit:number;revision:number}>;
export type CatalogFailure = "offline"|"refused"|"stale"|"unavailable";
export type HomeCloudCatalogState = {readonly kind:CatalogFailure|"idle"|"loading"|"invalid"}|CatalogPage;
export type CatalogRequest = Readonly<{query:string; offset:number; limit:number; expectedRevision:number|null}>;
// A future provider must supply independent native scope/authority; the
// presentation's request, adapter identity and revision are NOT credentials.
export interface HomeCloudCatalogAdapter {
  list(request:CatalogRequest, signal:AbortSignal):Promise<unknown>;
}
const integer=(n:unknown,min:number,max:number):n is number=>typeof n==="number"&&Number.isSafeInteger(n)&&n>=min&&n<=max;
function record(value:unknown,keys:readonly string[]):value is Record<string,unknown>{
  if(typeof value!=="object"||value===null||Array.isArray(value))return false;
  const proto=Object.getPrototypeOf(value);
  if(proto!==Object.prototype&&proto!==null)return false;
  const descriptors=Object.getOwnPropertyDescriptors(value);
  return Reflect.ownKeys(descriptors).length===keys.length&&keys.every(k=>Object.prototype.hasOwnProperty.call(descriptors,k)&&"value" in descriptors[k]&&descriptors[k].enumerable);
}
const identifier=(s:unknown):s is string=>typeof s==="string"&&/^[A-Za-z0-9_-]{1,64}$/u.test(s)&&!/[\r\n]/u.test(s);
function label(s:unknown):s is string{
  if(typeof s!=="string"||s.length<1||s.length>255||s.startsWith(".")||s.endsWith(".")||/[^A-Za-z0-9_.-]/u.test(s))return false;
  return !/^(?:CON|PRN|AUX|NUL|COM[0-9]|LPT[0-9])$/iu.test(s.split(".")[0]);
}
export function normalizedCatalogQuery(query:string):string|null{
  return query.length<=64&&!/[^A-Za-z0-9 _.\-]/u.test(query)?query.trim().toLowerCase():null;
}
/** Defensive display validation mirrors native limits; no inferred authority. */
export function decodeCatalogResponse(raw:unknown,request:CatalogRequest):CatalogPage|{kind:CatalogFailure}{
  const unavailable={kind:"unavailable"} as const;
  if(record(raw,["kind"])&&(raw.kind==="offline"||raw.kind==="refused"||raw.kind==="stale"||raw.kind==="unavailable"))return {kind:raw.kind};
  if(!record(raw,["kind","items","offset","total","limit","revision"])||raw.kind!=="page"||!Array.isArray(raw.items)||
    !integer(raw.offset,0,CATALOG_MAX_TOTAL)||raw.offset!==request.offset||
    !integer(raw.limit,1,CATALOG_PAGE_SIZE)||raw.limit!==request.limit||
    !integer(raw.total,0,CATALOG_MAX_TOTAL)||raw.offset>raw.total||
    !integer(raw.revision,1,Number.MAX_SAFE_INTEGER)||
    raw.items.length!==Math.min(raw.limit,raw.total-raw.offset))return unavailable;
  if(request.expectedRevision!==null&&raw.revision!==request.expectedRevision)return {kind:"stale"};
  const items:HomeCloudCatalogItem[]=[],seen=new Set<string>();
  for(const entry of raw.items){
    if(!record(entry,["id","kind","label","sizeBytes"])||!identifier(entry.id)||!label(entry.label)||
      (entry.kind!=="folder"&&entry.kind!=="file")||
      (entry.sizeBytes!==null&&(!integer(entry.sizeBytes,0,Number.MAX_SAFE_INTEGER)||entry.kind==="folder"))||
      !entry.label.toLowerCase().includes(request.query))return unavailable;
    const key=entry.kind+":"+entry.id;
    if(seen.has(key))return unavailable;
    seen.add(key);items.push({id:entry.id,kind:entry.kind,label:entry.label,sizeBytes:entry.sizeBytes});
  }
  return {kind:"page",items,offset:raw.offset,total:raw.total,limit:raw.limit,revision:raw.revision};
}
