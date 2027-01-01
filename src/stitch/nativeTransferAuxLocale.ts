import {safeDisplayLocale} from "./locale";
import type {QueuePhase} from "./fileForgeQueueApi";

// Presentation only; phase identifiers and native confirmation remain unchanged.
const PAUSE_FR=Object.freeze({
  aria:"Pause de copie native",
  pause:"Mettre la copie en pause",
  resume:"Reprendre la copie",
  withdraw:"Retirer la demande de pause",
  requested:"Pause demandée : au prochain point sûr entre blocs, pas encore confirmée.",
  paused:"Copie réellement en pause, progression figée. Reprise dans cette session uniquement ; 2 minutes de pause cumulées maximum.",
  resuming:"Reprise demandée ; vérification native des identités, du partiel et de la capacité en cours.",
  finalizing:"Vérification et préparation : pause indisponible pendant cette phase.",
  publishing:"Publication engagée : annulation désormais indisponible, attendre le résultat confirmé.",
  expired:"Délai de pause expiré ; arrêt de la copie en cours, aucune reprise automatique."
});
const PAUSE_EN=Object.freeze({
  aria:"Native copy pause",
  pause:"Pause copy",
  resume:"Resume copy",
  withdraw:"Withdraw pause request",
  requested:"Pause requested: at the next safe point between blocks, not yet confirmed.",
  paused:"Copy is actually paused; progress is frozen. Resume in this session only; at most 2 minutes of total pause time.",
  resuming:"Resume requested; native verification of identities, partial file and capacity in progress.",
  finalizing:"Verification and preparation: pausing is unavailable during this phase.",
  publishing:"Publication has started: cancellation is now unavailable; wait for the confirmed result.",
  expired:"Pause time expired; stopping the copy, no automatic resumption."
} satisfies Record<keyof typeof PAUSE_FR,string>);
const QUEUE_FR=Object.freeze({
  aria:"File native de copies",
  title:"File de copies — confirmation individuelle",
  description:"16 sélections en attente au maximum, valables 2 minutes. Aucun démarrage automatique ni réessai. Choisissez à nouveau les deux chemins dans les fenêtres natives pour chaque ajout, puis confirmez la première sélection avant chaque copie. Une sélection ne constitue pas un transfert ; aucune autorité issue du catalogue.",
  busy:"Observation ou dialogue natif en cours…",
  unobserved:"File non observée ; actualisez avant une commande.",
  empty:"Aucune sélection ni opération observée.",
  pick:"Ajouter une copie en attente (sélection native)",
  dispatch:"Confirmer et démarrer la première copie",
  refresh:"Actualiser la file",
  unknown:"Progression inconnue",
  removeAria:"Retirer la sélection",
  cancelAria:"Demander annulation de la copie",
  remove:"Retirer",
  cancel:"Demander annulation"
});
const QUEUE_EN=Object.freeze({
  aria:"Native copy queue",
  title:"Copy queue — individual confirmation",
  description:"At most 16 pending selections, valid for 2 minutes. No automatic start or retry. Choose both paths again in the native dialogs for each addition, then confirm the first selection before each copy. A selection is not a transfer; the catalogue grants no authority.",
  busy:"Observation or native dialog in progress…",
  unobserved:"Queue not observed; refresh before issuing a command.",
  empty:"No selection or operation observed.",
  pick:"Add pending copy (native selection)",
  dispatch:"Confirm and start first copy",
  refresh:"Refresh queue",
  unknown:"Unknown progress",
  removeAria:"Remove selection",
  cancelAria:"Request copy cancellation",
  remove:"Remove",
  cancel:"Request cancellation"
} satisfies Record<keyof typeof QUEUE_FR,string>);
const PHASE_FR=Object.freeze({
  waiting_for_confirmation:"En attente de confirmation native",
  running:"Copie en cours",
  cancel_requested:"Annulation demandée",
  copy_published:"Copie vérifiée et publiée",
  cancelled_before_start:"Retirée avant copie",
  declined:"Confirmation refusée",
  expired:"Sélection expirée",
  refused:"Démarrage refusé",
  interrupted:"Interrompue",
  failed:"Échec",
  verified_unpublished:"Vérifiée, non publiée",
  uncertain:"Résultat non confirmé"
} satisfies Record<QueuePhase,string>);
const PHASE_EN=Object.freeze({
  waiting_for_confirmation:"Awaiting native confirmation",
  running:"Copy in progress",
  cancel_requested:"Cancellation requested",
  copy_published:"Copy verified and published",
  cancelled_before_start:"Removed before copying",
  declined:"Confirmation declined",
  expired:"Selection expired",
  refused:"Start refused",
  interrupted:"Interrupted",
  failed:"Failed",
  verified_unpublished:"Verified, not published",
  uncertain:"Result not confirmed"
} satisfies Record<QueuePhase,string>);
export function nativePauseLabels(locale:unknown){return safeDisplayLocale(locale)==="en"?PAUSE_EN:PAUSE_FR;}
export function nativeQueueLabels(locale:unknown){return safeDisplayLocale(locale)==="en"?{text:QUEUE_EN,phase:PHASE_EN}:{text:QUEUE_FR,phase:PHASE_FR};}
