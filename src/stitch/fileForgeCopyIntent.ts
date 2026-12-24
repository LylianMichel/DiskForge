/** A private renderer gesture marker, never a path, EntryRef or IPC authority. */
export const COPY_INTENT_TYPE="application/x-diskforge-copy-intent";
export const COPY_INTENT_VALUE="fileforge-local-gesture";
export type CopyPane="left"|"right";

export function markCopyDrag(data:DataTransfer):void {
  data.clearData();
  data.effectAllowed="copy";
  data.setData(COPY_INTENT_TYPE,COPY_INTENT_VALUE);
}
export function acceptsCopyDrag(source:CopyPane|null,target:CopyPane,data:DataTransfer):boolean {
  // Never read data.files, an OS path, text/uri-list or text/plain. A marker
  // alone does not count: an in-memory local source gesture is required.
  return source!==null&&source!==target&&Array.from(data.types).includes(COPY_INTENT_TYPE);
}
