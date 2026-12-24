// DFU-027 : contrat de présentation uniquement. Aucun IPC et aucun lanceur.
export const APPLICATION_MANAGEMENT_VERSION = 1 as const;
export type ManagementMode = "disabled" | "fixture";
export type ManagementState = "idle" | "review" | "cancelled" | "simulated";
export type ManagementEvent = "prepare" | "cancel" | "confirm";

export type SettingsHandoffDraft = Readonly<{
  version: typeof APPLICATION_MANAGEMENT_VERSION;
  kind: "installed_apps_settings";
  scope: "system_settings_only";
  outcome: "simulation_only";
}>;

// Aucun argument de commande ou URL ne traverse ce contrat. Ce brouillon
// n'accorde aucun droit ni au renderer, ni à un autre processus.
export function isSettingsHandoffDraft(value: unknown): value is SettingsHandoffDraft {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const proto = Object.getPrototypeOf(value);
  if (proto !== Object.prototype && proto !== null) return false;
  const entries = Object.getOwnPropertyDescriptors(value);
  const fields: Record<string, unknown> = {
    version: APPLICATION_MANAGEMENT_VERSION,
    kind: "installed_apps_settings",
    scope: "system_settings_only",
    outcome: "simulation_only",
  };
  return Reflect.ownKeys(entries).length === Object.keys(fields).length &&
    Object.keys(fields).every((key) => Object.prototype.hasOwnProperty.call(entries, key) &&
      "value" in entries[key] && entries[key].enumerable && entries[key].value === fields[key]);
}

export function transitionManagement(
  mode: ManagementMode,
  state: ManagementState,
  event: ManagementEvent,
): ManagementState {
  // Seul le harness de maquette est interactif; aucun mode "live".
  if (mode !== "fixture") return "idle";
  if (event === "prepare" && state !== "review") return "review";
  if (state !== "review") return state;
  if (event === "cancel") return "cancelled";
  if (event === "confirm") return "simulated";
  return state;
}

export function reviewedSettingsDraft(mode: ManagementMode, state: ManagementState): SettingsHandoffDraft | null {
  if (mode !== "fixture" || state !== "simulated") return null;
  return Object.freeze({
    version: APPLICATION_MANAGEMENT_VERSION,
    kind: "installed_apps_settings",
    scope: "system_settings_only",
    outcome: "simulation_only",
  });
}
