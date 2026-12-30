import {safeDisplayLocale} from "./locale";
import type {TransferRecord} from "./nativeApi";

// Presentation only. Status keys and raw journal values are not translated.
const FR=Object.freeze({
  "source": "Source (conservée)",
  "destination": "Destination choisie",
  "copied": "copiés",
  "bytesCopied": "Octets copiés",
  "partial": "Partiel : ",
  "partialWarning": ". Ne pas le réutiliser ni le supprimer automatiquement.",
  "publishedNote": "La copie est vérifiée. Le fichier source n’a pas été supprimé : aucun espace n’est libéré automatiquement.",
  "history": "Journal natif des transferts",
  "local": "Journal local",
  "description": "100 opérations récentes. Un état non terminal après une interruption doit être contrôlé manuellement ; aucune reprise automatique.",
  "refresh": "Actualiser",
  "empty": "Aucun transfert enregistré."
});
const EN:Readonly<Record<keyof typeof FR,string>>=Object.freeze({
  "source": "Source (retained)",
  "destination": "Selected destination",
  "copied": "copied",
  "bytesCopied": "Bytes copied",
  "partial": "Partial file: ",
  "partialWarning": ". Do not reuse or delete it automatically.",
  "publishedNote": "The copy is verified. The source file has not been deleted: no space is freed automatically.",
  "history": "Native transfer log",
  "local": "Local log",
  "description": "100 recent operations. A non-terminal state after an interruption must be checked manually; no automatic resumption.",
  "refresh": "Refresh",
  "empty": "No transfers recorded."
});
const FR_STATUS:Readonly<Record<TransferRecord["status"],string>>=Object.freeze({
  "planned": "Plan enregistré, résultat non confirmé",
  "copying": "Copie en cours / non confirmée",
  "verified": "Contenu vérifié, publication non confirmée",
  "published": "Copie vérifiée et publiée",
  "interrupted": "Interrompu",
  "failed": "Échec ou résultat incertain",
  "verified_unpublished": "Copie vérifiée, publication refusée"
});
const EN_STATUS:Readonly<Record<TransferRecord["status"],string>>=Object.freeze({
  "planned": "Plan recorded, outcome not confirmed",
  "copying": "Copy in progress / not confirmed",
  "verified": "Content verified, publication not confirmed",
  "published": "Copy verified and published",
  "interrupted": "Interrupted",
  "failed": "Failure or uncertain outcome",
  "verified_unpublished": "Copy verified, publication refused"
});
export function transferHistoryLabels(locale:unknown){
  return safeDisplayLocale(locale)==="en"?{text:EN,status:EN_STATUS}:{text:FR,status:FR_STATUS};
}
