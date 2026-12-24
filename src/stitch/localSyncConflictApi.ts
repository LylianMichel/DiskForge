const conflictKinds=["source_changed","destination_changed","concurrent_change","source_absent","destination_absent","structural_conflict","indeterminate"] as const;
export type ConflictKind=typeof conflictKinds[number];
export type ConflictRow={kind:ConflictKind;source:string|null;destination:string|null;base_revision:number|null};
export type ConflictReport={source_entries:number;destination_entries:number;equal:number;history_revision:number|null;preview:ConflictRow[];preview_truncated:boolean}&Record<ConflictKind,number>;
function count(value:unknown,max:number):value is number{return typeof value==="number"&&Number.isSafeInteger(value)&&value>=0&&value<=max;}
function relative(value:unknown):value is string{return typeof value==="string"&&value.length<=4096&&value.split("/").every(p=>p.length>0&&p.length<=255&&p!=="."&&p!==".."&&!p.startsWith(" ")&&!/[ .]$/.test(p)&&/^[\x20-\x7e]+$/.test(p)&&!/[<>:"\\|?*~]/.test(p)&&!/^(?:con|prn|aux|nul|com[0-9]|lpt[0-9]|clock\$|conin\$|conout\$)$/i.test(p.split(".")[0].trimEnd()));}
export function checkedConflictReport(value:unknown):ConflictReport|null{
  const fail=()=>{throw Error("Rapport des conflits incohérent ; aucun résultat confirmé.");};
  if(value===null)return null;
  if(!value||typeof value!=="object")return fail();
  const r=value as Record<string,unknown>;
  if(!count(r.source_entries,20000)||!count(r.destination_entries,20000)||!count(r.equal,20000)||!(r.history_revision===null||count(r.history_revision,1000000)&&r.history_revision>0)||!conflictKinds.every(k=>count(r[k],40000)))return fail();
  const history=r.history_revision as number|null;
  const counts=Object.fromEntries(conflictKinds.map(k=>[k,r[k]])) as Record<ConflictKind,number>;
  const diff=conflictKinds.reduce((n,k)=>n+counts[k],0),union=diff+r.equal;
  if(union<Math.max(r.source_entries,r.destination_entries)||union>r.source_entries+r.destination_entries
      ||r.equal>Math.min(r.source_entries,r.destination_entries)
      ||!Array.isArray(r.preview)||r.preview.length!==Math.min(diff,100)||r.preview_truncated!==(diff>100))return fail();
  const rows:ConflictRow[]=[],seen=new Set<string>(),tally:Record<ConflictKind,number>=Object.fromEntries(conflictKinds.map(k=>[k,0])) as Record<ConflictKind,number>;
  for(const entry of r.preview){
    if(!entry||typeof entry!=="object"||!conflictKinds.includes(entry.kind))return fail();
    const row=entry as ConflictRow;
    if(!(row.source===null||relative(row.source))||!(row.destination===null||relative(row.destination))||row.source===null&&row.destination===null)return fail();
    if(row.source!==null&&row.destination!==null&&row.source.toLowerCase()!==row.destination.toLowerCase())return fail();
    if(row.kind==="source_absent"&&(row.source!==null||row.destination===null)||row.kind==="destination_absent"&&(row.destination!==null||row.source===null))return fail();
    if(["source_changed","destination_changed","structural_conflict"].includes(row.kind)&&(row.source===null||row.destination===null))return fail();
    if(row.kind==="structural_conflict"||row.kind==="indeterminate"){if(row.base_revision!==null)return fail();}
    else if(history===null||!count(row.base_revision,history)||row.base_revision===0)return fail();
    const key=(row.source??row.destination)!.toLowerCase();if(seen.has(key))return fail();seen.add(key);tally[row.kind]++;
    rows.push({kind:row.kind,source:row.source,destination:row.destination,base_revision:row.base_revision});
  }
  if(conflictKinds.some(k=>tally[k]>counts[k])||history===null&&(counts.source_changed+counts.destination_changed+counts.concurrent_change+counts.source_absent+counts.destination_absent)>0)return fail();
  return {...counts,source_entries:r.source_entries,destination_entries:r.destination_entries,equal:r.equal,history_revision:history,preview:rows,preview_truncated:diff>100};
}
