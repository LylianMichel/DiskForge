/**
 * Windows WebView2 uses a disabled native file-drop handler. FileForge's
 * internal pointer gesture does not depend on HTML drag/drop. Never allow the browser's
 * default drop action (navigation/opening external documents) anywhere.
 *
 * Capture cancellation preserves bubbling without inspecting the event. No DataTransfer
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
