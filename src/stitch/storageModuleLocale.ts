import {safeDisplayLocale} from "./locale";

// Display copy only. Operational routing and availability remain in StorageModuleScreen.
type StorageModuleKey="synchronisation"|"conflits"|"sauvegardes"|"homecloud"|"partages-cloud"|"restauration-cloud";
type StorageLayoutText={title:string;description:string;tableTitle:string;columns:readonly string[];empty:string;inspector:string;inspectorText:string;action:string;cards?:readonly {title:string;note:string}[]};

export const STORAGE_MODULE_ENGLISH={
  "synchronisation": {
    "title": "Local synchronisation C: / D: & devices",
    "description": "Local observation and pair preparation. No pairing or automatic synchronisation.",
    "tableTitle": "Synchronisation pairs",
    "columns": [
      "Source / destination",
      "Mode",
      "Size",
      "Status"
    ],
    "empty": "No persistent pair configured: pairing is not available yet.",
    "inspector": "Pair inspector",
    "inspectorText": "Comparison, temporary monitoring and scheduled observation remain local and bounded when offered. No automatic propagation, permanent pair or connected device is assumed.",
    "action": "New pair",
    "cards": [
      {
        "title": "Local folders",
        "note": "Observation and distinct copies with native selection and confirmation, on a compatible installation."
      },
      {
        "title": "Another device",
        "note": "Pairing unavailable."
      },
      {
        "title": "Cloud / NAS",
        "note": "Transport unavailable."
      }
    ]
  },
  "conflits": {
    "title": "Differences & conflicts preview",
    "description": "Observe differences in names, types and main content without writing; keep distinct copies on explicit decision if evidence is available.",
    "tableTitle": "Observed differences",
    "columns": [
      "Status",
      "Relative source",
      "Relative destination",
      "Type"
    ],
    "empty": "No comparison report selected.",
    "inspector": "Conflict resolution",
    "inspectorText": "The distinct-copy retention assistant, when offered, requires native confirmation for each copy. Automatic merging, propagation and deletion remain unavailable.",
    "action": "Resolve conflicts automatically"
  },
  "sauvegardes": {
    "title": "Backups & version history",
    "description": "Version observations and single-file copies with quota are offered from Local synchronisation on a compatible native installation. Full folder snapshots are not connected here.",
    "tableTitle": "Snapshot history",
    "columns": [
      "Snapshot",
      "Date / time",
      "Delta",
      "Status"
    ],
    "empty": "No folder snapshot confirmed in this view. The single-file copy journal is available from Local synchronisation.",
    "inspector": "File versions",
    "inspectorText": "The local journal offers recovery of a published single-file copy into a new empty folder, after confirmation. Restoring full snapshots remains unavailable.",
    "action": "New snapshot",
    "cards": [
      {
        "title": "Local backups",
        "note": "Single-file copies and local observations: see Local synchronisation."
      },
      {
        "title": "System & configuration",
        "note": "Backup unavailable."
      },
      {
        "title": "Remote archive",
        "note": "Transport unavailable."
      }
    ]
  },
  "homecloud": {
    "title": "Cloud & NAS explorer",
    "description": "Planned: network browsing, offline mode, quota and encryption. These features are neither active nor verified in this view.",
    "tableTitle": "Remote explorer",
    "columns": [
      "Name",
      "Offline status",
      "Size",
      "Status"
    ],
    "empty": "No server connected. Remote browsing unavailable.",
    "inspector": "Cloud & server inspector",
    "inspectorText": "No server, network path, local cache, latency, quota or encryption state is measured. No network connection started.",
    "action": "Upload",
    "cards": [
      {
        "title": "Server / NAS",
        "note": "Connection unavailable."
      },
      {
        "title": "Remote storage",
        "note": "Capacity unknown."
      }
    ]
  },
  "partages-cloud": {
    "title": "Shares & access control (ACL)",
    "description": "Planned: explicit permissions, roles, expiration and sharing history.",
    "tableTitle": "Shared resources",
    "columns": [
      "Resource",
      "Access / role",
      "Expiration",
      "Status"
    ],
    "empty": "No share observed: access management unavailable.",
    "inspector": "Resource permissions",
    "inspectorText": "Reading and modifying remote ACLs is not integrated. No fictitious role, link or token.",
    "action": "Create a share"
  },
  "restauration-cloud": {
    "title": "Cloud & NAS backup restoration",
    "description": "Planned: validated remote source, distinct local destination, verified comparison and integrity.",
    "tableTitle": "Content selected for restoration",
    "columns": [
      "Folder / archive",
      "Integrity",
      "Size",
      "Status"
    ],
    "empty": "No remote backup can be selected.",
    "inspector": "Simulation (dry-run)",
    "inspectorText": "Simulation, conflicts, integrity verification and application of remote restoration are unavailable. DiskForge report restoration is a different workflow.",
    "action": "Run restoration",
    "cards": [
      {
        "title": "1. Cloud / NAS source",
        "note": "Selection unavailable."
      },
      {
        "title": "2. Local destination",
        "note": "No folder selected."
      }
    ]
  }
} satisfies Record<StorageModuleKey,StorageLayoutText>;

const FR=Object.freeze({
  unavailableAria:" — indisponible",
  unavailable:"Indisponible",
  livePreview:"Aperçu local disponible. Les opérations sur les fichiers nécessitent une sélection et une confirmation natives ; aucune synchronisation automatique ni connexion réseau.",
  unavailableIntro:"Indisponible.",
  unavailableEnd:"Cette vue ne lance aucune opération.",
  serviceStatus:"État des services du module",
  localActions:"Actions locales explicites",
  noEffect:"Aucun effet autorisé",
  localConfirmation:"Les écritures proposées exigent une confirmation native. Les actions futures restent désactivées.",
  futureDisabled:"Les actions futures restent désactivées tant que leur moteur réel n’est pas validé.",
  journalLink:"Accéder aux copies et au journal SyncForge",
  dashboard:"Retour au tableau de bord",
  localFooter:"Outils locaux, actions à confirmer",
  fullSnapshots:"Instantanés complets non raccordés",
  engineUnavailable:"Moteur non disponible",
  footer:"DiskForge Ultimate • aucune télémétrie fictive",
});
export type StorageModuleMessageKey=keyof typeof FR;
const EN=Object.freeze({
  unavailableAria:" — unavailable",
  unavailable:"Unavailable",
  livePreview:"Local preview available. File operations require native selection and confirmation; no automatic synchronisation or network connection.",
  unavailableIntro:"Unavailable.",
  unavailableEnd:"This view starts no operation.",
  serviceStatus:"Module service status",
  localActions:"Explicit local actions",
  noEffect:"No effect authorised",
  localConfirmation:"Proposed writes require native confirmation. Future actions remain disabled.",
  futureDisabled:"Future actions remain disabled until their actual engine is validated.",
  journalLink:"Open SyncForge copies and journal",
  dashboard:"Back to dashboard",
  localFooter:"Local tools, actions require confirmation",
  fullSnapshots:"Full snapshots not connected",
  engineUnavailable:"Engine unavailable",
  footer:"DiskForge Ultimate • no fictitious telemetry",
} satisfies Record<StorageModuleMessageKey,string>);
export function storageModuleMessage(locale:unknown,key:StorageModuleMessageKey):string{
  return (safeDisplayLocale(locale)==="en"?EN:FR)[key];
}
