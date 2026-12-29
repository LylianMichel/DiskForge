import {useEffect,useRef,useState} from "react";
import {BookOpen,ChevronLeft,ChevronRight,ShieldCheck} from "lucide-react";
import {MODULES,type ShellRoute} from "./moduleRegistry";

const preference="diskforge-help-dismissed";
const panel="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const button="inline-flex items-center gap-gutter-xs rounded-md px-gutter-md py-gutter-xs border border-light-outline-variant dark:border-dark-outline-variant hover:bg-light-surface-container-high dark:hover:bg-dark-surface-container-high focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:opacity-40 disabled:cursor-not-allowed";
const headings=["Bienvenue dans DiskForge Ultimate","Choisir et vérifier avant d’agir","Aide liée à la page ouverte"] as const;

export interface HelpCapabilities {
  native:boolean;
  fileForge:boolean;
  syncPreview:boolean;
}
function initiallyOpen(){
  try{return localStorage.getItem(preference)!=="1";}catch{return true;}
}
function saveDismissed(){
  try{localStorage.setItem(preference,"1");}catch{/* Une préférence locale n'est pas obligatoire. */}
}
function contextFor(route:ShellRoute,cap:HelpCapabilities){
  if(route.kind==="unavailable"){
    const {module,route:key,label}=route.entry;
    if(module==="homecloud")return {label,text:"Aucun serveur HomeCloud connecté par cette application. Exploration, partage et restauration distants restent indisponibles."};
    if(module==="syncforge")return {label,text:cap.syncPreview&&route.exact&&["syncforge","synchronisation","conflits"].includes(key)
      ?"L’aperçu local peut être demandé par choix de deux dossiers. Les contrôles natifs limitent les opérations proposées. Aucun appairage, synchronisation réseau ou suppression automatique."
      :"Cette vue ne lance aucune opération. Les fonctions indisponibles restent désactivées."};
    return {label,text:"Cette vue est réservée à une intégration future. Les opérations existantes restent accessibles uniquement depuis les vues qui les proposent."};
  }
  const descriptions={
    dashboard:{label:"Tableau de bord",text:"Les volumes inventoriés indiquent seulement les capacités connues. Une analyse de dossier nécessite votre choix explicite. Les résultats peuvent être partiels."},
    disques:{label:"Disques",text:"Choisissez un lecteur local confirmé ou un dossier précis. Les éléments protégés, liens et autres profils restent exclus de la navigation du volume."},
    treemap:{label:"Cartographie Treemap",text:"La carte représente les métadonnées déjà observées. Elle ne modifie aucun fichier ; les tailles inconnues ou partielles le restent."},
    explorateur:{label:"Explorateur",text:"Choisissez un dossier ou lecteur local éligible. La navigation d’un volume est en lecture seule ; les actions sensibles nécessitent une sélection de dossier distincte."},
    "fichiers-volumineux":{label:"Fichiers volumineux",text:"Le tri porte sur les entrées réellement observées lors de l’analyse. Une grande taille n’est pas une autorisation de suppression."},
    doublons:{label:"Doublons",text:"La vérification SHA-256 est une action explicite après analyse. Les résultats servent à la revue ; aucune suppression automatique."},
    transfert:{label:"Assistant de transfert",text:"Vérifiez la source et la destination, puis confirmez dans le dialogue natif. Une collision est refusée : aucun remplacement silencieux."},
    historique:{label:"Historique",text:"L’historique décrit les opérations enregistrées ; il ne signifie pas que les dossiers ou fichiers existent encore. Toute nouvelle action nécessite une validation."},
    jeux:{label:"Bibliothèques de jeux",text:"L’inventaire inspecte les bibliothèques accessibles sur demande. Les déplacements de jeux protégés ne sont pas improvisés ; suivez les outils officiels du client."},
    rapports:{label:"Rapports et restauration",text:"Choisissez explicitement un export ou une restauration proposée. Un rapport n’accorde aucun droit d’écriture et la restauration distante reste indisponible."},
  };
  return descriptions[route.page];
}
function ModuleAvailability({cap}:{cap:HelpCapabilities}){
  const cards=[
    {id:"diskforge",status:cap.native?"Parcours local natif":"Démonstration",description:cap.native?"Inventaire et analyses explicites, revue de doublons et copies vérifiées selon les contrôles du moteur.":"Aperçu de l’interface, sans accès réel au disque."},
    {id:"fileforge",status:cap.native&&cap.fileForge?"Explorateur local proposé":"Fonctions avancées non confirmées",description:"Navigation et métadonnées selon les capacités disponibles ; chaque lecteur et autorisation restent à vérifier. Les routes de la suite complète restent à intégrer."},
    {id:"syncforge",status:cap.native&&cap.syncPreview?"Aperçu local disponible":"Indisponible",description:cap.native&&cap.syncPreview?"Comparaison et autres opérations locales seulement si elles sont proposées et confirmées. Aucun appairage ni transport distant.":"Les actions de synchronisation nécessitent un moteur natif confirmé."},
    {id:"homecloud",status:"Indisponible",description:"Aucun serveur connecté ici. Exploration, permissions et restauration distantes non intégrées à cette interface."},
  ] as const;
  return <div className="grid gap-gutter-sm sm:grid-cols-2">
    {cards.map(card=><article key={card.id} data-help-module={card.id} className={panel+" p-gutter-md min-w-0"}>
      <h3 className="font-title text-title-md">{MODULES[card.id].label}</h3>
      <p className="font-label text-label-lg text-accent">{card.status}</p>
      <p className={muted+" text-body-sm mt-gutter-xs"}>{card.description}</p>
    </article>)}
  </div>;
}
/** Non-modal local guide. No IPC, route transition, scan, network or permission. */
export function OnboardingHelp({route,cap}:{route:ShellRoute;cap:HelpCapabilities}){
  const [open,setOpen]=useState(initiallyOpen);
  const [step,setStep]=useState(0);
  const trigger=useRef<HTMLButtonElement>(null);
  const title=useRef<HTMLHeadingElement>(null);
  const focusStep=useRef(false);
  useEffect(()=>{
    if(open&&focusStep.current){title.current?.focus();focusStep.current=false;}
  },[open,step]);
  const dismiss=()=>{saveDismissed();setOpen(false);trigger.current?.focus();};
  const advance=(next:number)=>{focusStep.current=true;setStep(next);};
  const toggle=()=>{
    if(open){dismiss();return;}
    focusStep.current=true;setStep(0);setOpen(true);
  };
  const context=contextFor(route,cap);
  return <div className="px-gutter-lg py-gutter-sm border-b border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container-low">
    <div className="flex items-center justify-between flex-wrap gap-gutter-xs">
      <span className={muted+" text-label-sm"}>Storage Suite • prise en main</span>
      <button ref={trigger} type="button" className={button+" text-label-lg"} aria-label="Aide et tutoriel" aria-expanded={open} aria-controls={open?"diskforge-tour":undefined} onClick={toggle}>
        <BookOpen className="w-4 h-4 shrink-0" aria-hidden="true"/> {open?"Fermer l’aide":"Aide"}
      </button>
    </div>
    {open&&<section id="diskforge-tour" aria-labelledby="diskforge-tour-step" className={panel+" mt-gutter-sm p-gutter-lg flex flex-col gap-gutter-md"} onKeyDown={e=>{if(e.key==="Escape"){e.stopPropagation();dismiss();}}}>
      <div className="flex flex-col gap-gutter-xs">
        <p aria-live="polite" className={muted+" text-label-sm"}>Étape {step+1} sur {headings.length}</p>
        <h2 ref={title} tabIndex={-1} id="diskforge-tour-step" className="font-headline text-headline-md focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent rounded">{headings[step]}</h2>
      </div>
      {step===0&&<><p className={muted+" text-body-sm"}>Découvrez les modules réellement accessibles. Cette aide ne lance aucune analyse, connexion ou opération de fichier.</p><ModuleAvailability cap={cap}/></>}
      {step===1&&<ul className="flex flex-col gap-gutter-sm text-body-md">
        <li><ShieldCheck className="inline w-4 h-4 text-accent" aria-hidden="true"/> <strong>Sélection explicite :</strong> vous choisissez le dossier, le lecteur ou les fichiers autorisés. Les scans de métadonnées sont bornés et peuvent être incomplets.</li>
        <li><strong>Confirmation native :</strong> relisez l’action, la source et la destination avant une opération sensible. Les fichiers protégés, collisions et chemins non confirmés sont refusés ; aucun remplacement silencieux.</li>
        <li><strong>SHA-256 :</strong> une empreinte identique vérifie l’égalité du contenu principal contrôlé, mais ne prouve pas tous les attributs ou permissions. Les copies et résultats restent soumis aux vérifications du moteur.</li>
        <li>Aucune télémétrie ni accès supplémentaire par ce tutoriel. Seule la préférence d’affichage est enregistrée localement.</li>
      </ul>}
      {step===2&&<><div className={panel+" p-gutter-md"}><h3 className="font-title text-title-md">{context.label}</h3>{route.kind==="legacy"&&!cap.native&&<p className={muted+" text-body-sm"}>Mode démonstration : aucun moteur natif n’est connecté. Les conseils ci-dessous décrivent le parcours natif, pas une opération réelle.</p>}<p className={muted+" text-body-md"}>{context.text}</p></div><p className={muted+" text-body-sm"}>Revenez à Aide depuis toute page pour relire ces conseils. Vous pouvez ignorer ou terminer le tutoriel sans activer de fonctionnalité.</p></>}
      <div className="flex items-center justify-between gap-gutter-sm flex-wrap">
        <button type="button" className={button} aria-label="Ignorer le tutoriel" onClick={dismiss}>Ignorer</button>
        <div className="flex gap-gutter-xs flex-wrap">
          <button type="button" className={button} aria-label="Étape précédente du tutoriel" disabled={step===0} onClick={()=>advance(step-1)}><ChevronLeft className="w-4 h-4" aria-hidden="true"/>Précédent</button>
          {step<headings.length-1?<button type="button" className={button} aria-label="Étape suivante du tutoriel" onClick={()=>advance(step+1)}>Suivant<ChevronRight className="w-4 h-4" aria-hidden="true"/></button>:<button type="button" className={button+" bg-light-primary-container dark:bg-dark-primary-container"} aria-label="Terminer le tutoriel" onClick={dismiss}>Terminer</button>}
        </div>
      </div>
    </section>}
  </div>;
}
