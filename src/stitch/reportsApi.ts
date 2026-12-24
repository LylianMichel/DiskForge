import { invoke } from "@tauri-apps/api/core";

export type ReportStatus = "planned" | "copying" | "verified" | "published" | "interrupted" | "failed" | "verified_unpublished";
export interface ReportRow {
  id: number;
  total_bytes: number;
  copied_bytes: number;
  status: ReportStatus;
  updated_at: number;
  restore_candidate: boolean;
}
export interface ReportsApi {
  listReports(): Promise<ReportRow[]>;
  exportReport(id: number, format: "json" | "csv"): Promise<string | null>;
  restoreReport(id: number): Promise<ReportRow | null>;
}
export const reportsApi: ReportsApi = {
  listReports: () => invoke("list_reports"),
  exportReport: (id, format) => invoke("export_report", { id, format }),
  restoreReport: id => invoke("restore_report", { id }),
};
