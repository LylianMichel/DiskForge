import {safeDisplayLocale} from "./locale";
import type {Page} from "./viewState";

type HelpContext={label:string;text:string};
type FutureHelpRoute="fileforge"|"recherche"|"syncforge"|"synchronisation"|"conflits"|"sauvegardes"|"homecloud"|"partages-cloud"|"restauration-cloud"|"parametres";

export type HelpMessages={
  headings:readonly [string,string,string];
  stepLabel:(step:number,total:number)=>string;
  header:string; trigger:string; close:string; open:string; introduction:string;
  selectionTitle:string; selectionText:string; confirmationTitle:string; confirmationText:string;
  hashTitle:string; hashText:string; privacy:string; demoContext:string; closing:string;
  ignoreLabel:string; ignore:string; previousLabel:string; previous:string;
  nextLabel:string; next:string; finishLabel:string; finish:string;
  unavailable:string; nativeDiskStatus:string; demoDiskStatus:string; nativeDiskDescription:string; demoDiskDescription:string;
  fileAvailable:string; fileUnavailable:string; fileDescription:string;
  syncAvailable:string; syncDescription:string; syncUnavailableDescription:string; homeDescription:string;
  futureLabels:Readonly<Record<FutureHelpRoute,string>>;
  homeContext:string; syncContext:string; syncUnavailableContext:string; futureContext:string;
  legacy:Readonly<Record<Page,HelpContext>>;
};

const FR:HelpMessages={
  headings:["Bienvenue dans DiskForge Ultimate","Choisir et vérifier avant d’agir","Aide liée à la page ouverte"],
  stepLabel:(step,total)=>`Étape ${step} sur ${total}`,
  header:"Storage Suite • prise en main",trigger:"Aide et tutoriel",close:"Fermer l’aide",open:"Aide",
  introduction:"Découvrez les modules réellement accessibles. Cette aide ne lance aucune analyse, connexion ou opération de fichier.",
  selectionTitle:"Sélection explicite :",selectionText:"vous choisissez le dossier, le lecteur ou les fichiers autorisés. Les scans de métadonnées sont bornés et peuvent être incomplets.",
  confirmationTitle:"Confirmation native :",confirmationText:"relisez l’action, la source et la destination avant une opération sensible. Les fichiers protégés, collisions et chemins non confirmés sont refusés ; aucun remplacement silencieux.",
  hashTitle:"SHA-256 :",hashText:"une empreinte identique vérifie l’égalité du contenu principal contrôlé, mais ne prouve pas tous les attributs ou permissions. Les copies et résultats restent soumis aux vérifications du moteur.",
  privacy:"Aucune télémétrie ni accès supplémentaire par ce tutoriel. Seule la préférence d’affichage est enregistrée localement.",
  demoContext:"Mode démonstration : aucun moteur natif n’est connecté. Les conseils ci-dessous décrivent le parcours natif, pas une opération réelle.",
  closing:"Revenez à Aide depuis toute page pour relire ces conseils. Vous pouvez ignorer ou terminer le tutoriel sans activer de fonctionnalité.",
  ignoreLabel:"Ignorer le tutoriel",ignore:"Ignorer",previousLabel:"Étape précédente du tutoriel",previous:"Précédent",
  nextLabel:"Étape suivante du tutoriel",next:"Suivant",finishLabel:"Terminer le tutoriel",finish:"Terminer",
  unavailable:"Indisponible",nativeDiskStatus:"Parcours local natif",demoDiskStatus:"Démonstration",
  nativeDiskDescription:"Inventaire et analyses explicites, revue de doublons et copies vérifiées selon les contrôles du moteur.",
  demoDiskDescription:"Aperçu de l’interface, sans accès réel au disque.",
  fileAvailable:"Explorateur local proposé",fileUnavailable:"Fonctions avancées non confirmées",
  fileDescription:"Navigation et métadonnées selon les capacités disponibles ; chaque lecteur et autorisation restent à vérifier. Les routes de la suite complète restent à intégrer.",
  syncAvailable:"Aperçu local disponible",syncDescription:"Comparaison et autres opérations locales seulement si elles sont proposées et confirmées. Aucun appairage ni transport distant.",
  syncUnavailableDescription:"Les actions de synchronisation nécessitent un moteur natif confirmé.",
  homeDescription:"Aucun serveur connecté ici. Exploration, permissions et restauration distantes non intégrées à cette interface.",
  futureLabels:{fileforge:"FileForge",recherche:"Recherche",syncforge:"SyncForge",synchronisation:"Synchronisation",conflits:"Différences et conflits",sauvegardes:"Sauvegardes",homecloud:"HomeCloud","partages-cloud":"Partages et permissions","restauration-cloud":"Restauration Cloud / NAS",parametres:"Paramètres"},
  homeContext:"Aucun serveur HomeCloud connecté par cette application. Exploration, partage et restauration distants restent indisponibles.",
  syncContext:"L’aperçu local peut être demandé par choix de deux dossiers. Les contrôles natifs limitent les opérations proposées. Aucun appairage, synchronisation réseau ou suppression automatique.",
  syncUnavailableContext:"Cette vue ne lance aucune opération. Les fonctions indisponibles restent désactivées.",
  futureContext:"Cette vue est réservée à une intégration future. Les opérations existantes restent accessibles uniquement depuis les vues qui les proposent.",
  legacy:{
    dashboard:{label:"Tableau de bord",text:"Les volumes inventoriés indiquent seulement les capacités connues. Une analyse de dossier nécessite votre choix explicite. Les résultats peuvent être partiels."},
    disques:{label:"Disques",text:"Choisissez un lecteur local confirmé ou un dossier précis. Les éléments protégés, liens et autres profils restent exclus de la navigation du volume."},
    treemap:{label:"Cartographie Treemap",text:"La carte représente les métadonnées déjà observées. Elle ne modifie aucun fichier ; les tailles inconnues ou partielles le restent."},
    explorateur:{label:"Explorateur",text:"Choisissez un dossier ou lecteur local éligible. La navigation d’un volume est en lecture seule ; les actions sensibles nécessitent une sélection de dossier distincte."},
    "fichiers-volumineux":{label:"Fichiers volumineux",text:"Le tri porte sur les entrées réellement observées lors de l’analyse. Une grande taille n’est pas une autorisation de suppression."},
    doublons:{label:"Doublons",text:"La vérification SHA-256 est une action explicite après analyse. Les résultats servent à la revue ; aucune suppression automatique."},
    transfert:{label:"Assistant de transfert",text:"Vérifiez la source et la destination, puis confirmez dans le dialogue natif. Une collision est refusée : aucun remplacement silencieux."},
    historique:{label:"Historique",text:"L’historique décrit les opérations enregistrées ; il ne signifie pas que les dossiers ou fichiers existent encore. Toute nouvelle action nécessite une validation."},
    jeux:{label:"Bibliothèques de jeux",text:"L’inventaire inspecte les bibliothèques accessibles sur demande. Les déplacements de jeux protégés ne sont pas improvisés ; suivez les outils officiels du client."},
    rapports:{label:"Rapports et restauration",text:"Choisissez explicitement un export ou une restauration proposée. Un rapport n’accorde aucun droit d’écriture et la restauration distante reste indisponible."}
  }
};

const EN:HelpMessages={
  headings:["Welcome to DiskForge Ultimate","Choose and check before acting","Help for the current page"],
  stepLabel:(step,total)=>`Step ${step} of ${total}`,
  header:"Storage Suite • getting started",trigger:"Help and tutorial",close:"Close help",open:"Help",
  introduction:"Discover which modules are actually accessible. This guide starts no scan, connection or file operation.",
  selectionTitle:"Explicit selection:",selectionText:"you choose the authorised folder, drive or files. Metadata scans are bounded and may be incomplete.",
  confirmationTitle:"Native confirmation:",confirmationText:"review the action, source and destination before a sensitive operation. Protected files, collisions and unconfirmed paths are refused; no silent replacement.",
  hashTitle:"SHA-256:",hashText:"a matching hash verifies equality of the checked primary content, but does not prove all attributes or permissions. Copies and results remain subject to engine checks.",
  privacy:"This tutorial adds no telemetry or access. Only the display preference is stored locally.",
  demoContext:"Demo mode: no native engine is connected. The advice below describes the native workflow, not an actual operation.",
  closing:"Open Help from any page to review this advice. You can skip or finish the tutorial without activating any feature.",
  ignoreLabel:"Skip tutorial",ignore:"Skip",previousLabel:"Previous tutorial step",previous:"Previous",
  nextLabel:"Next tutorial step",next:"Next",finishLabel:"Finish tutorial",finish:"Finish",
  unavailable:"Unavailable",nativeDiskStatus:"Native local workflow",demoDiskStatus:"Demo",
  nativeDiskDescription:"Explicit inventory and scans, duplicate review and verified copies subject to engine checks.",
  demoDiskDescription:"Interface preview, without actual disk access.",
  fileAvailable:"Local file explorer offered",fileUnavailable:"Advanced features not confirmed",
  fileDescription:"Navigation and metadata depend on available capabilities; each drive and permission must still be checked. The full suite's routes remain to be integrated.",
  syncAvailable:"Local preview available",syncDescription:"Comparison and other local operations only when offered and confirmed. No pairing or remote transport.",
  syncUnavailableDescription:"Synchronisation actions require a confirmed native engine.",
  homeDescription:"No server connected here. Remote exploration, permissions and recovery are not integrated in this interface.",
  futureLabels:{fileforge:"FileForge",recherche:"Search",syncforge:"SyncForge",synchronisation:"Synchronisation",conflits:"Differences and conflicts",sauvegardes:"Backups",homecloud:"HomeCloud","partages-cloud":"Shares and permissions","restauration-cloud":"Cloud / NAS recovery",parametres:"Settings"},
  homeContext:"No HomeCloud server is connected by this application. Remote exploration, sharing and recovery remain unavailable.",
  syncContext:"A local preview may be requested by selecting two folders. Native checks limit the operations offered. No pairing, network synchronisation or automatic deletion.",
  syncUnavailableContext:"This view starts no operation. Unavailable features remain disabled.",
  futureContext:"This view is reserved for a future integration. Existing operations remain accessible only from the views that offer them.",
  legacy:{
    dashboard:{label:"Dashboard",text:"Inventoried volumes indicate only known capabilities. A folder scan requires your explicit selection. Results may be partial."},
    disques:{label:"Drives",text:"Choose a confirmed local drive or a specific folder. Protected items, links and other profiles remain excluded from volume browsing."},
    treemap:{label:"Treemap",text:"The map represents previously observed metadata. It modifies no files; unknown or partial sizes remain so."},
    explorateur:{label:"File explorer",text:"Choose an eligible local folder or drive. Volume browsing is read-only; sensitive actions require a separate folder selection."},
    "fichiers-volumineux":{label:"Large files",text:"Sorting covers entries actually observed during the scan. A large size is not permission to delete."},
    doublons:{label:"Duplicates",text:"SHA-256 verification is an explicit action after scanning. Results are for review; there is no automatic deletion."},
    transfert:{label:"Transfer assistant",text:"Check the source and destination, then confirm in the native dialog. A collision is refused: no silent replacement."},
    historique:{label:"History",text:"History describes recorded operations; it does not mean folders or files still exist. Every new action requires confirmation."},
    jeux:{label:"Game libraries",text:"Inventory checks accessible libraries on request. Do not improvise moves of protected games; follow the client's official tools."},
    rapports:{label:"Reports and recovery",text:"Explicitly choose an offered export or recovery. A report grants no write permission and remote recovery remains unavailable."}
  }
};

// Display strings only. Locale selection cannot change a feature's availability or authority.
export function onboardingMessages(locale:unknown):HelpMessages {
  return safeDisplayLocale(locale)==="en"?EN:FR;
}
export function onboardingFutureLabel(messages:HelpMessages,route:string,fallback:string):string {
  return Object.prototype.hasOwnProperty.call(messages.futureLabels,route)
    ? messages.futureLabels[route as FutureHelpRoute]
    : fallback;
}
