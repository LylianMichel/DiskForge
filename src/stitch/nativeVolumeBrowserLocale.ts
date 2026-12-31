import {safeDisplayLocale} from "./locale";
import {volumeUnavailableMessages,type VolumeUnavailableReason} from "./volumeBrowseApi";

// Display only: the native catalogue and its reason-code validation remain unchanged.
const FR=Object.freeze({
  aria:"Explorateur des volumes",
  title:"Explorer vos lecteurs",
  description:"Choisissez un lecteur local NTFS pour ouvrir ses dossiers accessibles et lancer une analyse bornée de métadonnées. Aucun scan au démarrage ; aucune lecture du contenu des fichiers.",
  limits:"Les dossiers système, autres profils, éléments cachés, secrets reconnus et liens sont exclus. Les résultats restent partiels. Tri d'affichage uniquement.",
  refresh:"Actualiser les lecteurs FileForge",
  loading:"Inventaire des lecteurs…",
  busy:"Confirmation du volume et préparation de l’analyse…",
  empty:"Aucun lecteur NTFS local confirmé. Utilisez le sélecteur de dossier natif.",
  available:"Lecteurs disponibles",
  unknown:"Inconnu",
  open:"Ouvrir et analyser",
  unsupported:"Non pris en charge",
  readOnly:"navigation locale en lecture seule",
  close:"Fermer navigation du lecteur",
  back:"Retour à l’explorateur",
  profileIncluded:"Dossiers personnels conventionnels du compte courant inclus si accessibles.",
  profileExcluded:"Profil courant non confirmé sur ce lecteur ; ses dossiers sont exclus. Utilisez le choix explicite d’un dossier précis si nécessaire.",
  noWrite:"Aucun droit d’écriture obtenu.",
});
const EN=Object.freeze({
  aria:"Volume explorer",
  title:"Explore your drives",
  description:"Choose a local NTFS drive to open accessible folders and start a bounded metadata scan. No scan at startup; no file content is read.",
  limits:"System folders, other profiles, hidden items, recognised secrets and links are excluded. Results remain partial. Display sorting only.",
  refresh:"Refresh FileForge drives",
  loading:"Reading drive inventory…",
  busy:"Confirming the volume and preparing the scan…",
  empty:"No confirmed local NTFS drive. Use the native folder picker.",
  available:"Available drives",
  unknown:"Unknown",
  open:"Open and scan",
  unsupported:"Not supported",
  readOnly:"local read-only browsing",
  close:"Close drive browsing",
  back:"Back to File Explorer",
  profileIncluded:"Conventional personal folders of the current account are included if accessible.",
  profileExcluded:"The current profile is not confirmed on this drive; its folders are excluded. Explicitly choose a specific folder if needed.",
  noWrite:"No write permissions obtained.",
} satisfies Record<keyof typeof FR,string>);
const EN_REASONS=Object.freeze({
  invalid_root:"Unsupported drive",
  not_local:"Local drive not confirmed",
  mount_guid:"Mount identity unavailable",
  root_open:"Root inaccessible",
  final_guid:"Volume identity by handle not confirmed",
  root_info:"Root metadata unavailable",
  filesystem_info:"File system by handle not confirmed",
  unsupported_format:"Local NTFS format required",
  root_attributes:"Root attributes not allowed",
  root_identity:"Root identity unavailable",
  volume_changed:"The drive has changed",
} satisfies Record<VolumeUnavailableReason,string>);
export function nativeVolumeBrowserLabels(locale:unknown):Readonly<Record<keyof typeof FR,string>>{
  return safeDisplayLocale(locale)==="en"?EN:FR;
}
export function nativeVolumeUnavailableLabel(locale:unknown,reason:VolumeUnavailableReason):string{
  return safeDisplayLocale(locale)==="en"?EN_REASONS[reason]:volumeUnavailableMessages[reason];
}
