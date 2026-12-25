import {fileForgeQueueApi,NATIVE_QUEUE_CANDIDATE,type FileForgeQueueApi} from "./fileForgeQueueApi";
import {volumeBrowseApi,type VolumeBrowseApi} from "./volumeBrowseApi";
import { fileForgeEditApi, type FileForgeEditApi } from "./fileForgeEditApi";
import { fileForgeNativeApi, type FileForgeNativeApi } from "./fileForgeNativeApi";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { reportsApi, type ReportsApi } from "./reportsApi";
import { fileForgeSearchApi, type FileForgeSearchApi } from "./fileForgeSearchApi";

export interface NativeVolume {
  id: string;
  root: string;
  name: string;
  filesystem: string | null;
  kind: string | null;
  total_bytes: number | null;
  free_bytes: number | null;
  removable: boolean | null;
}
export interface ScanStart { scan_id: number; root: string }
export interface VisualBlock { label: string; path: string | null; file_count: number; logical_bytes: number | null }
export interface Visualization { folders: VisualBlock[]; types: VisualBlock[] }
export type FileSort = "size-desc" | "size-asc" | "path-asc" | "path-desc" | "date-asc" | "date-desc";
export interface FileFilters { extension?: string; no_extension?: boolean; path_contains?: string; modified_from?: number; modified_before?: number }
export interface IndexedFile { path: string; size: number | null; mtime: number | null }
export interface FilePage { scan_id: number; total: number; page: number; page_size: number; files: IndexedFile[] }
export interface ScanSnapshot extends ScanStart {
  status: "running" | "completed" | "cancelled" | "failed";
  complete: boolean;
  entry_count: number;
  file_count: number;
  logical_bytes: number | null;
  allocated_bytes: number | null;
  issue_count: number;
  entries: Array<{ path: string; kind: string; size: number | null }>;
  issues: Array<{ path: string; kind: string }>;
  visualization?: Visualization | null;
  scanned_at?: number | null;
  cached?: boolean;
}
export interface DuplicateSummary { job_id:number; scan_id:number; status:"running"|"completed"|"failed"; complete:boolean; candidate_count:number; hashed_count:number; group_count:number; issue_count:number; issues:string[] }
export interface GroupDecision { group_index:number; keep_index:number|null }
export interface DuplicateGroup { group_index:number; size:number|null; sha256:string; path_count:number; decision:GroupDecision|null }
export interface DuplicatePage { job_id:number; total:number; page:number; page_size:number; groups:DuplicateGroup[] }
export interface DuplicatePaths { job_id:number; group_index:number; total:number; page:number; page_size:number; paths:string[] }
export type TransferPhase="copying"|"pause_requested"|"paused"|"resume_requested"|"finalizing"|"publishing"|"pause_expired";
export interface TransferRecord {
  id:number; source:string; destination:string; total_bytes:number; copied_bytes:number;
  status:"planned"|"copying"|"verified"|"published"|"interrupted"|"failed"|"verified_unpublished";
  partial_name:string|null; sha256:string|null; error:string|null; updated_at:number;
  origin?:"unknown"|"sync_forge_distinct";
  phase?:TransferPhase;
}
export type GameClient = "steam"|"epic_games"|"battle_net"|"xbox"|"riot"|"unknown";
export type GameMigrationDecision = "official_client_guide"|"unsupported_client"|"unknown_client"|"installation_unverified"|"installation_absent"|"permission_denied"|"protected_system"|"link_or_remote"|"source_unverified"|"protection_restricted"|"protection_unverified";
export interface GameMigrationPlan { decision:GameMigrationDecision; explanation:string; support_url:string|null; steps:string[] }
export type GameDirectoryClassificationCode = "ordinary_folder_candidate"|"installed_application"|"protected"|"inaccessible_or_unsupported"|"unknown";
export interface GameDirectoryClassification { code:GameDirectoryClassificationCode; explanation:string }
export interface GameEntry { id:string; title:string; client:GameClient; installation_path:string|null; size_bytes:number|null; provenance:string; installed:boolean; migration_plan:GameMigrationPlan; directory_classification:GameDirectoryClassification }
export interface GameLibraryReport { games:GameEntry[]; clients:GameClient[]; diagnostics:Array<{client:GameClient;manifest:string|null;message:string}>;source:string;complete:boolean;observed_unix_seconds?:number|null }
export type GameDiscoveryStatus = "detected"|"no_games_observed"|"not_detected"|"partial"|"unavailable";
export interface GameDiscoveryReport { reports:GameLibraryReport[]; clients:Array<{client:"steam"|"epic_games";status:GameDiscoveryStatus}>; issues:Array<{client:"steam"|"epic_games";code:string}> }
export type BackupQuotaMiB=64|256|1024;
export interface NativeApi {
  fileForgeQueueApi?:FileForgeQueueApi;
  volumeBrowseApi?:VolumeBrowseApi;
  fileForgeSearchApi?: FileForgeSearchApi;
  reportsApi?: ReportsApi;
  fileForgeApi?: FileForgeNativeApi;
  fileForgeEditApi?: FileForgeEditApi;
  discoverGameLibraries?():Promise<GameDiscoveryReport>;
  chooseGameLibrary(client:GameClient):Promise<GameLibraryReport|null>;
  chooseTransfer():Promise<TransferRecord|null>;
  chooseDistinctCopy?():Promise<TransferRecord|null>;
  chooseSyncBackup?(quotaMib:BackupQuotaMiB):Promise<TransferRecord|null>;
  transferStatus():Promise<TransferRecord|null>;
  cancelTransfer(id:number):Promise<void>;
  setTransferPaused?(id:number,paused:boolean):Promise<void>;
  transferHistory():Promise<TransferRecord[]>;
  reviewGroup(jobId:number,groupIndex:number,keepIndex:number|null,confirmed:boolean):Promise<GroupDecision>;
  startDuplicates(scanId:number):Promise<DuplicateSummary>;
  duplicateSummary(jobId:number):Promise<DuplicateSummary>;
  cancelDuplicates(jobId:number):Promise<void>;
  duplicateGroups(jobId:number,page:number):Promise<DuplicatePage>;
  duplicatePaths(jobId:number,groupIndex:number,page:number):Promise<DuplicatePaths>;
  listVolumes(): Promise<NativeVolume[]>;
  chooseAndStart(): Promise<ScanStart | null>;
  snapshot(scanId: number): Promise<ScanSnapshot>;
  cancel(scanId: number): Promise<void>;
  saveCache(scanId:number):Promise<void>;
  loadCache():Promise<ScanSnapshot | null>;
  clearCache():Promise<void>;
  files(scanId: number, sort: FileSort, page: number, largeOnly: boolean, filters?: FileFilters): Promise<FilePage>;
}
export const nativeApi: NativeApi = {
  ...(NATIVE_QUEUE_CANDIDATE?{fileForgeQueueApi}:{}),
  volumeBrowseApi,
  fileForgeSearchApi,
  reportsApi,
  fileForgeApi:fileForgeNativeApi,
  fileForgeEditApi,
  discoverGameLibraries:()=>invoke("discover_game_libraries"),
  chooseGameLibrary:client=>invoke("choose_game_library",{client}),
  chooseTransfer:()=>invoke("choose_and_start_transfer"),
  chooseDistinctCopy:()=>invoke("choose_and_start_distinct_copy"),
  chooseSyncBackup:quotaMib=>invoke("choose_and_start_sync_backup",{quotaMib}),
  transferStatus:()=>invoke("transfer_status"),
  cancelTransfer:id=>invoke("cancel_transfer",{id}),
  setTransferPaused:(id,paused)=>invoke("set_transfer_paused",{id,paused}),
  transferHistory:()=>invoke("transfer_history"),
  reviewGroup:(jobId,groupIndex,keepIndex,confirmed)=>invoke("review_duplicate_group",{jobId,groupIndex,keepIndex,confirmed}),
  startDuplicates:scanId=>invoke("start_duplicates",{scanId}),
  duplicateSummary:jobId=>invoke("duplicate_summary",{jobId}),
  cancelDuplicates:jobId=>invoke("cancel_duplicates",{jobId}),
  duplicateGroups:(jobId,page)=>invoke("duplicate_groups",{jobId,page}),
  duplicatePaths:(jobId,groupIndex,page)=>invoke("duplicate_paths",{jobId,groupIndex,page}),
  listVolumes: () => invoke("list_native_volumes"),
  chooseAndStart: () => invoke("choose_and_start_scan"),
  snapshot: scanId => invoke("scan_snapshot", { scanId }),
  cancel: scanId => invoke("cancel_native_scan", { scanId }),
  saveCache: scanId => invoke("save_scan_cache", {scanId}),
  loadCache: () => invoke("load_scan_cache"),
  clearCache: () => invoke("clear_scan_cache"),
  files: (scanId, sort, page, largeOnly, filters) => invoke("scan_files", {scanId, sort, page, largeOnly, filters}),
};
export function detectNative(): boolean { return isTauri(); }
export function bytes(value: number | null): string {
  if (value === null || !Number.isFinite(value) || value < 0) return "Indisponible";
  const units = ["o", "Ko", "Mo", "Go", "To"];
  let unit=0;
  while (value >= 1000 && unit < units.length-1) { value /= 1000; unit++; }
  return value.toLocaleString("fr-FR", {maximumFractionDigits:2})+" "+units[unit];
}
export function errorText(error: unknown): string {
  const message = typeof error === "string" ? error
    : error instanceof Error ? error.message
    : typeof error === "object" && error && "message" in error && typeof error.message === "string" ? error.message
    : "Erreur de communication avec le moteur natif.";
  return message === "Destination refusée : entity already exists"
    ? "Destination refusée : un élément existe déjà à cet emplacement. Aucun remplacement."
    : message;
}
