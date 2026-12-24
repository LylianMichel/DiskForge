// Fixed chart series, deliberately independent of the selectable accent.
// Colors distinguish observed groups, not inferred file categories.
const tones=[
  "bg-amber-100 dark:bg-amber-900/40",
  "bg-sky-100 dark:bg-sky-900/40",
  "bg-emerald-100 dark:bg-emerald-900/40",
  "bg-violet-100 dark:bg-violet-900/40",
  "bg-yellow-100 dark:bg-yellow-900/40",
  "bg-pink-100 dark:bg-pink-900/40",
  "bg-slate-200 dark:bg-slate-700/50",
];
export const STORAGE_SERIES=["#C57321","#168EBE","#16865D","#8C65C8","#B29020","#BA537F","#698094"] as const;
export function storageTone(index:number){return tones[index%tones.length];}
