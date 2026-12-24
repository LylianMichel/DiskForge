import type { DuplicateSummary, NativeVolume, ScanSnapshot } from '../nativeApi';

// Dormant local projection only. Never invoke an operation or infer authorization.
export const LOCAL_ADVICE_ENABLED = false as const;
const MIN_FOLDER_BYTES = 1_000_000_000;
const MAX_SCAN_AGE = 86_400;
const MAX_VOLUME_AGE = 300;
type ScanEvidence = Pick<ScanSnapshot, 'scan_id' | 'status' | 'complete' | 'cached' | 'scanned_at' | 'logical_bytes' | 'issue_count' | 'visualization'>;
type DuplicateEvidence = Pick<DuplicateSummary, 'job_id' | 'scan_id' | 'status' | 'complete' | 'group_count' | 'issue_count'>;
type DestinationEvidence = { volume: Pick<NativeVolume, 'id' | 'free_bytes'>; observed_at: number; source_volume_id: string | null };
export type AdviceInput = { scan: ScanEvidence; duplicates?: DuplicateEvidence | null; destination?: DestinationEvidence | null; now: number };
type Basis = { scan_id: number; observed_at: number; action: 'review_only' };
export type LocalAdvice = Basis & (
  | { kind: 'large_folder'; label: string; logical_bytes: number }
  | { kind: 'duplicate_review'; group_count: number; job_id: number }
  | { kind: 'migration_review'; logical_bytes: number; destination_free_bytes: number; destination_observed_at: number }
);
const uint = (x: unknown): x is number => typeof x === 'number' && Number.isSafeInteger(x) && x >= 0;
const recent = (x: unknown, now: number, maxAge: number): x is number => uint(x) && x <= now && now-x <= maxAge;
const safeId = (x: unknown): x is string => typeof x === 'string' && x.length > 0 && x.length <= 256 && !/[\x00-\x1f\x7f]/.test(x);
const displayLabel = (label: unknown): string => typeof label === 'string' && label.trim() && label.length <= 160 && !/[\x00-\x1f\x7f\u202a-\u202e\u2066-\u2069]/.test(label) ? label : 'Dossier analysé';

/** A pure, bounded, explainable suggestion list; output is not an operation plan. */
export function buildLocalAdvice(input: AdviceInput): LocalAdvice[] {
  const { scan, duplicates, destination, now } = input;
  if (!uint(now) || !uint(scan.scan_id) || scan.status !== 'completed' || !scan.complete || scan.cached !== false ||
    scan.issue_count !== 0 || !recent(scan.scanned_at, now, MAX_SCAN_AGE) || !uint(scan.logical_bytes)) return [];
  const basis: Basis = {scan_id:scan.scan_id, observed_at:scan.scanned_at, action:'review_only'};
  const folders = (scan.visualization?.folders ?? []).slice(0, 1000).filter(folder =>
    typeof folder.path === 'string' && folder.path.length > 0 && uint(folder.logical_bytes) &&
    folder.logical_bytes >= MIN_FOLDER_BYTES && folder.logical_bytes <= scan.logical_bytes!);
  const seen = new Set<string>();
  const largest = folders.sort((a,b)=>b.logical_bytes!-a.logical_bytes!).filter(folder=>{
    if(seen.has(folder.path!)) return false;
    seen.add(folder.path!); return true;
  }).slice(0,3);
  const advice: LocalAdvice[] = largest.map(folder=>({...basis,kind:'large_folder',label:displayLabel(folder.label),logical_bytes:folder.logical_bytes!}));
  if (duplicates && duplicates.status==='completed' && duplicates.complete && duplicates.issue_count===0 &&
    duplicates.scan_id===scan.scan_id && uint(duplicates.job_id) && uint(duplicates.group_count) && duplicates.group_count>0) {
    advice.push({...basis,kind:'duplicate_review',group_count:duplicates.group_count,job_id:duplicates.job_id});
  }
  if (destination && largest.length>0 && safeId(destination.source_volume_id) && safeId(destination.volume.id) &&
    destination.source_volume_id!==destination.volume.id && uint(destination.volume.free_bytes) &&
    recent(destination.observed_at,now,MAX_VOLUME_AGE) && destination.volume.free_bytes>=largest[0].logical_bytes!) {
    advice.push({...basis,kind:'migration_review',logical_bytes:largest[0].logical_bytes!,destination_free_bytes:destination.volume.free_bytes,destination_observed_at:destination.observed_at});
  }
  return advice;
}
