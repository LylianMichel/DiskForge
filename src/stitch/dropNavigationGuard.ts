/**
 * Windows WebView2 must receive HTML DnD instead of Tauri's native file-drop
 * handler for the internal FileForge gesture. Never allow the browser's
 * default drop action (navigation/opening external documents) anywhere.
 *
 * Capture cancellation preserves bubbling: FileForge can still inspect its
 * private MIME marker and its in-memory gesture state. No DataTransfer
 * payload, file list, path, IPC or navigation is consulted here.
 */
export function installDropNavigationGuard(document:Document):()=>void {
  const preventNavigation=(event:Event)=>{event.preventDefault();};
  document.addEventListener("dragover",preventNavigation,true);
  document.addEventListener("drop",preventNavigation,true);
  return ()=>{
    document.removeEventListener("dragover",preventNavigation,true);
    document.removeEventListener("drop",preventNavigation,true);
  };
}
