// Dormant wire contract; not an IPC endpoint or authorization token.
export const VERSION = 1 as const;
export type Root = { root_id: string | null; display_path: string; volume_id: string | null; origin: "live_selection" | "cached_snapshot" };
export type Entry = { entry_ref: { root_id: string; id: string } | null; display_path: string; kind: "file" | "directory" | "symlink" | "unknown"; size_bytes: number | null; modified_unix_seconds: number | null };
const kinds = ["scan","duplicates","transfer","directory_compare","game_library","report_export","report_restore"] as const;
export type JobKind = typeof kinds[number];
const statuses = ["selecting","running","completed","cancelled","failed","interrupted","uncertain"] as const;
export type JobStatus = typeof statuses[number];
const errors = ["invalid_input","invalid_root","unsupported_volume","access_denied","link_forbidden","stale_selection","collision","busy","cancelled","limit_exceeded","integrity_mismatch","io","journal_unavailable","unknown_result"] as const;
export type ErrorCode = typeof errors[number];
export type JobRef = { kind: JobKind; id: string };
export type JobResult = { kind: Exclude<JobKind,"transfer"> } | { kind: "transfer"; outcome: "verified" | "verified_unpublished" | "published" };
export type Progress = { processed_bytes: number | null; total_bytes: number | null; processed_entries: number | null; total_entries: number | null };
export type Job = { job_ref: JobRef; status: JobStatus; complete: boolean; result: JobResult | null; progress: Progress | null; error: ErrorCode | null };
export type JobEvent = Omit<Job,"result"> & { seq: number };
export type Payload = { type: "root"; data: Root } | { type: "entry"; data: Entry } | { type: "job"; data: Job } | { type: "error"; data: ErrorCode } | { type: "job_event"; data: JobEvent };
export type Contract = { version: typeof VERSION; payload: Payload };

const exact = (x: unknown, keys: string[]): x is Record<string,unknown> => {
  if (x === null || typeof x !== "object" || Array.isArray(x)) return false;
  const proto = Object.getPrototypeOf(x);
  if (proto !== Object.prototype && proto !== null) return false;
  const descriptors = Object.getOwnPropertyDescriptors(x);
  const own = Reflect.ownKeys(descriptors);
  return own.length === keys.length && keys.every(k => Object.prototype.hasOwnProperty.call(descriptors,k) && "value" in descriptors[k] && descriptors[k].enumerable);
};
const oneOf = <T>(x: unknown, values: readonly T[]): x is T => values.some(v => v === x);
const number = (x: unknown): x is number => typeof x === "number" && Number.isSafeInteger(x) && x >= 0;
const timestamp = (x: unknown): x is number => typeof x === "number" && Number.isSafeInteger(x);
const id = (x: unknown): x is string => typeof x === "string" && x.length >= 1 && x.length <= 64 && !/[^A-Za-z0-9_-]/.test(x);
const display = (x: unknown): x is string => typeof x === "string" && x.length > 0 && !x.includes("\0") && !/[\uD800-\uDFFF]/u.test(x) && new TextEncoder().encode(x).length <= 131072;
const nullable = <T>(x: unknown, guard: (x: unknown)=>x is T): x is T|null => x === null || guard(x);
const root = (x: unknown): x is Root =>
  exact(x,["root_id","display_path","volume_id","origin"]) && display(x.display_path) && nullable(x.volume_id,id) &&
  ((x.origin === "live_selection" && id(x.root_id)) || (x.origin === "cached_snapshot" && x.root_id === null));
const entryRef = (x: unknown): x is NonNullable<Entry["entry_ref"]> => exact(x,["root_id","id"]) && id(x.root_id) && id(x.id);
const entry = (x: unknown): x is Entry =>
  exact(x,["entry_ref","display_path","kind","size_bytes","modified_unix_seconds"]) && nullable(x.entry_ref,entryRef) &&
  display(x.display_path) && oneOf(x.kind,["file","directory","symlink","unknown"]) && nullable(x.size_bytes,number) && nullable(x.modified_unix_seconds,timestamp);
const progress = (x: unknown): x is Progress =>
  exact(x,["processed_bytes","total_bytes","processed_entries","total_entries"]) && nullable(x.processed_bytes,number) && nullable(x.total_bytes,number) &&
  nullable(x.processed_entries,number) && nullable(x.total_entries,number) &&
  (x.processed_bytes===null || x.total_bytes===null || x.processed_bytes<=x.total_bytes) &&
  (x.processed_entries===null || x.total_entries===null || x.processed_entries<=x.total_entries);
const ref = (x: unknown): x is JobRef => exact(x,["kind","id"]) && oneOf(x.kind,kinds) && id(x.id);
const error = (x: unknown): x is ErrorCode => oneOf(x,errors);
const result = (x: unknown): x is JobResult =>
  (exact(x,["kind","outcome"]) && x.kind==="transfer" && oneOf(x.outcome,["verified","verified_unpublished","published"])) ||
  (exact(x,["kind"]) && oneOf(x.kind,kinds) && x.kind!=="transfer");
const job = (x: unknown): x is Job => {
  if (!exact(x,["job_ref","status","complete","result","progress","error"]) || !ref(x.job_ref) || !oneOf(x.status,statuses) ||
      typeof x.complete!=="boolean" || !nullable(x.result,result) || !nullable(x.progress,progress) || !nullable(x.error,error)) return false;
  if (x.complete && x.status!=="completed" || x.result!==null && x.result.kind!==x.job_ref.kind) return false;
  if (x.status==="completed") {
    if (x.error!==null || x.result===null) return false;
    if (x.job_ref.kind==="transfer") return x.complete && x.result.kind==="transfer" && x.result.outcome==="published";
    if (oneOf(x.job_ref.kind,["directory_compare","report_export","report_restore"])) return x.complete;
    return true;
  }
  if (x.result!==null) {
    if (x.result.kind!=="transfer") return false;
    if (x.result.outcome==="verified" && !oneOf(x.status,["running","interrupted","uncertain","failed"])) return false;
    if (x.result.outcome==="verified_unpublished" && !oneOf(x.status,["interrupted","uncertain","failed"])) return false;
    if (x.result.outcome==="published") return false;
  }
  return !oneOf(x.status,["selecting","running"]) || x.error===null;
};
const event = (x: unknown): x is JobEvent =>
  exact(x,["job_ref","seq","status","complete","progress","error"]) && ref(x.job_ref) && number(x.seq) && oneOf(x.status,statuses) &&
  typeof x.complete==="boolean" && (!x.complete || x.status==="completed") && nullable(x.progress,progress) && nullable(x.error,error) &&
  (!oneOf(x.status,["selecting","running","completed"]) || x.error===null);
export function isContract(x: unknown): x is Contract {
  if (!exact(x,["version","payload"]) || x.version!==VERSION || !exact(x.payload,["type","data"])) return false;
  const p=x.payload;
  switch(p.type) {
    case "root": return root(p.data);
    case "entry": return entry(p.data);
    case "job": return job(p.data);
    case "error": return error(p.data);
    case "job_event": return event(p.data);
    default: return false;
  }
}
