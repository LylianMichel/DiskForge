import type {FileItem} from "./fileForgeCatalog";

export type LibraryFilter="all"|"games"|"projects"|"documents"|"large";
export type PageSort="original"|"name"|"size";
export const LARGE_FILE_BYTES=1024**3;
const doc=/\.(pdf|docx?|odt|xlsx?|ods|pptx?|odp|txt|md|csv)$/iu;
const projectMarkers=/^(package\.json|cargo\.toml|pom\.xml|build\.gradle(?:\.kts)?|composer\.json|go\.mod|pyproject\.toml|project\.godot|.*\.(sln|csproj))$/iu;
export function entryName(item:FileItem):string {
  const parts=item.display_path.split(/[\\/]/u);return parts[parts.length-1]||item.display_path;
}
/** Library hints ONLY from already observed names/extensions/size; not a filesystem scan. */
export function libraryMatches(item:FileItem,filter:LibraryFilter):boolean{
  const name=entryName(item);
  if(filter==="all")return true;
  if(filter==="large")return item.kind==="file"&&item.size_bytes!==null&&item.size_bytes>=LARGE_FILE_BYTES;
  if(filter==="games")return item.kind==="directory"&&/^(steamapps|steamlibrary|epic games|games|jeux)$/iu.test(name);
  if(filter==="projects")return item.kind==="directory"?/^(projects|projets|src|code|repos|repositories)$/iu.test(name):item.kind==="file"&&projectMarkers.test(name);
  return item.kind==="directory"?/^(documents|docs|cours)$/iu.test(name):item.kind==="file"&&doc.test(name);
}
export function displayedEntries(items:FileItem[],query:string,library:LibraryFilter,sort:PageSort):FileItem[]{
  const term=query.trim().toLocaleLowerCase("fr");
  const filtered=items.filter(item=>item.display_path.toLocaleLowerCase("fr").includes(term)&&libraryMatches(item,library));
  if(sort==="name")return filtered.sort((a,b)=>entryName(a).localeCompare(entryName(b),"fr"));
  if(sort==="size")return filtered.sort((a,b)=>(b.size_bytes??-1)-(a.size_bytes??-1));
  return filtered;
}
export function pageRecommendations(items:FileItem[]){
  // Logical bytes are a fact, not expected savings; hard links, compression, use
  // and ownership are not established by this DTO. No reclaim estimate.
  return items.filter(item=>item.kind==="file"&&item.size_bytes!==null&&item.size_bytes>=LARGE_FILE_BYTES)
    .sort((a,b)=>(b.size_bytes??0)-(a.size_bytes??0)).slice(0,5);
}
