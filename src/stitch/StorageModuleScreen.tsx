import {Archive,Cloud,Database,FolderSync,LockKeyhole,RotateCcw,ShieldAlert,ShieldCheck} from "lucide-react";
import type {ReactNode} from "react";
import {DEFAULT_LOCALE,safeDisplayLocale,type DisplayLocale} from "./locale";
import {STORAGE_MODULE_ENGLISH,storageModuleMessage,type StorageModuleMessageKey} from "./storageModuleLocale";

const panel="rounded-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container";
const muted="text-light-on-surface-variant dark:text-dark-on-surface-variant";
const secondaryLink="inline-flex min-h-8 max-w-full items-center rounded px-gutter-md py-gutter-xs border border-light-outline-variant dark:border-dark-outline-variant text-accent text-label-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent [overflow-wrap:anywhere] self-start";
type Layout={module:"SyncForge"|"HomeCloud";title:string;description:string;tableTitle:string;columns:readonly string[];empty:string;inspector:string;inspectorText:string;action:string;cards?:readonly {title:string;note:string}[]};

const layouts:Record<string,Layout>={
  synchronisation:{
    module:"SyncForge",title:"Synchronisation locale C: / D: & appareils",description:"Observation locale et préparation des paires. Aucun appairage ni synchronisation automatique.",
    tableTitle:"Paires de synchronisation",columns:["Source / destination","Mode","Taille","État"],empty:"Aucune paire persistante configurée : l’appairage n’est pas encore disponible.",
    inspector:"Inspecteur de paire",inspectorText:"La comparaison, la surveillance temporaire et l’observation planifiée restent locales et bornées lorsqu’elles sont proposées. Aucune propagation automatique, paire permanente ni appareil connecté n’est supposé.",
    action:"Nouvelle paire",cards:[{title:"Dossiers locaux",note:"Observation et copies distinctes avec sélection et confirmation natives, sur une installation compatible."},{title:"Autre appareil",note:"Appairage non disponible."},{title:"Cloud / NAS",note:"Transport non disponible."}]
  },
  conflits:{
    module:"SyncForge",title:"Aperçu des différences & conflits",description:"Observer les différences de noms, types et contenu principal sans écriture ; conserver des copies distinctes sur décision explicite si la preuve est disponible.",
    tableTitle:"Différences observées",columns:["État","Source relative","Destination relative","Type"],empty:"Aucun rapport de comparaison sélectionné.",
    inspector:"Résolution des conflits",inspectorText:"L’assistant de conservation distincte, lorsqu’il est proposé, demande une confirmation native pour chaque copie. La fusion automatique, la propagation et la suppression restent indisponibles.",
    action:"Résoudre les conflits automatiquement"
  },
  sauvegardes:{
    module:"SyncForge",title:"Sauvegardes & historique des versions",description:"Les observations de versions et les copies mono-fichier avec quota sont proposées depuis Synchronisation locale sur une installation native compatible. Les instantanés complets de dossiers ne sont pas raccordés ici.",
    tableTitle:"Historique des instantanés",columns:["Instantané","Date / heure","Delta","État"],empty:"Aucun instantané de dossier confirmé dans cette vue. Le journal des copies mono-fichier est accessible depuis Synchronisation locale.",
    inspector:"Versions du fichier",inspectorText:"Le journal local propose la récupération d’une copie mono-fichier publiée vers un nouveau dossier vide, après confirmation. La restauration d’instantanés complets reste indisponible.",
    action:"Nouvel instantané",cards:[{title:"Sauvegardes locales",note:"Copies mono-fichier et observations locales : voir Synchronisation locale."},{title:"Système & configuration",note:"Sauvegarde non disponible."},{title:"Archive distante",note:"Transport non disponible."}]
  },
  homecloud:{
    module:"HomeCloud",title:"Explorateur Cloud & NAS",description:"Prévu : navigation réseau, mode hors-ligne, quota et chiffrement. Ces fonctions ne sont ni actives ni vérifiées dans cette vue.",
    tableTitle:"Explorateur distant",columns:["Nom","Statut hors-ligne","Taille","État"],empty:"Aucun serveur connecté. Exploration distante indisponible.",
    inspector:"Inspecteur Cloud & serveur",inspectorText:"Aucun serveur, chemin réseau, cache local, latence, quota ou état de chiffrement n’est mesuré. Aucune connexion réseau lancée.",
    action:"Téléverser",cards:[{title:"Serveur / NAS",note:"Connexion non disponible."},{title:"Stockage distant",note:"Capacité inconnue."}]
  },
  "partages-cloud":{
    module:"HomeCloud",title:"Partages & contrôle d’accès (ACL)",description:"Prévu : permissions explicites, rôles, expiration et historique des partages.",
    tableTitle:"Ressources partagées",columns:["Ressource","Accès / rôle","Expiration","État"],empty:"Aucun partage observé : gestion des accès non disponible.",
    inspector:"Permissions de la ressource",inspectorText:"Lecture et modification des ACL distantes non intégrées. Aucun rôle, lien ou jeton fictif.",
    action:"Créer un partage"
  },
  "restauration-cloud":{
    module:"HomeCloud",title:"Restauration de sauvegardes Cloud & NAS",description:"Prévu : source distante validée, destination locale distincte, comparaison et intégrité vérifiées.",
    tableTitle:"Contenu sélectionné pour restauration",columns:["Dossier / archive","Intégrité","Taille","État"],empty:"Aucune sauvegarde distante sélectionnable.",
    inspector:"Simulation (dry-run)",inspectorText:"La simulation, les conflits, la vérification d'intégrité et l'application de la restauration distante ne sont pas disponibles. La restauration de rapports DiskForge est un autre parcours.",
    action:"Exécuter la restauration",cards:[{title:"1. Source Cloud / NAS",note:"Sélection non disponible."},{title:"2. Destination locale",note:"Aucun dossier choisi."}]
  },
};
export function storageModuleRoute(route:string){const key=route==="syncforge"?"synchronisation":route;return Object.prototype.hasOwnProperty.call(layouts,key)?key:null;}
export function StorageModuleScreen({route,preview,locale=DEFAULT_LOCALE}:{route:string;preview?:ReactNode;locale?:DisplayLocale}){
  const key=storageModuleRoute(route);
  if(!key)return null;
  const baseLayout=layouts[key];
  const layout:Layout=safeDisplayLocale(locale)==="en"?{...baseLayout,...STORAGE_MODULE_ENGLISH[key as keyof typeof STORAGE_MODULE_ENGLISH]}:baseLayout;
  const message=(id:StorageModuleMessageKey)=>storageModuleMessage(locale,id);
  const livePreview=!!preview&&(key==="synchronisation"||key==="conflits");
  // Pure presentation for the four deferred pages; never controls capabilities.
  const informationOnly=key==="sauvegardes"||layout.module==="HomeCloud";
  const Icon=key==="synchronisation"?FolderSync:key==="conflits"?ShieldAlert:key==="sauvegardes"?Archive:key==="homecloud"?Cloud:key==="partages-cloud"?LockKeyhole:RotateCcw;
  return <div className="flex-1 flex flex-col min-w-0">
    <header className="min-h-14 px-gutter-lg py-gutter-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between flex-wrap gap-gutter-md">
      <div className="flex items-center gap-gutter-sm min-w-0"><Icon className="w-5 h-5 text-accent shrink-0" aria-hidden="true"/><div><p className={muted+" uppercase text-label-sm"}>Storage Suite / {layout.module}</p><h1 className="font-headline text-headline-md">{layout.title}</h1></div></div>
      <button type="button" disabled className="rounded px-gutter-md py-gutter-xs bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant opacity-70 cursor-not-allowed text-label-lg" aria-label={layout.action+message("unavailableAria")}>{layout.action} · {message("unavailable")}</button>
    </header>
    <main className="flex-1 p-gutter-lg flex flex-col gap-gutter-md">
      <p role="status" className={panel+" p-gutter-md text-body-md"}>{livePreview?<><ShieldCheck className="w-4 h-4 inline text-accent me-gutter-xs" aria-hidden="true"/>{message("livePreview")}</>:<>{message("unavailableIntro")} {layout.description} {message("unavailableEnd")}</>}</p>
      {layout.cards&&<section aria-label={message("serviceStatus")} className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-gutter-md">
        {layout.cards.map((c,index)=><article className={panel+" p-gutter-md flex flex-col gap-gutter-sm"} key={baseLayout.cards?.[index]?.title??index}><header className="flex items-center gap-gutter-sm"><Database className="w-4 h-4 text-accent" aria-hidden="true"/><h2 className="font-title text-title-md">{c.title}</h2></header><p className={muted+" text-body-sm"}>{c.note}</p></article>)}
      </section>}
      <div className={informationOnly?"flex flex-col gap-gutter-md max-w-5xl":"grid grid-cols-1 xl:grid-cols-[minmax(0,3fr)_minmax(0,1fr)] items-start gap-gutter-md"}>
        <div className="flex flex-col gap-gutter-md min-w-0">
          {livePreview&&preview}
          {(!livePreview||key==="synchronisation")&&<section className={panel+" overflow-hidden"} aria-label={layout.tableTitle}>
            <header className="p-gutter-md border-b border-light-outline-variant dark:border-dark-outline-variant"><h2 className="font-headline text-headline-md">{layout.tableTitle}</h2></header>
            {informationOnly?<p className={muted+" px-gutter-md py-gutter-md text-body-md"}>{layout.empty}</p>:<div className="overflow-auto"><table className="w-full text-left text-body-sm"><thead className={"bg-light-surface-container-low dark:bg-dark-surface-container-low "+muted}><tr>{layout.columns.map((col,index)=><th key={baseLayout.columns[index]} scope="col" className="p-gutter-sm font-label text-label-sm uppercase">{col}</th>)}</tr></thead><tbody><tr><td colSpan={layout.columns.length} className={muted+" p-gutter-md py-gutter-xl text-center"}>{layout.empty}</td></tr></tbody></table></div>}
          </section>}
        </div>
        <aside className={panel+" p-gutter-md flex flex-col gap-gutter-md"} aria-label={layout.inspector}>
          <div className="flex gap-gutter-sm items-center border-b border-light-outline-variant dark:border-dark-outline-variant pb-gutter-sm"><Icon className="w-4 h-4 text-accent" aria-hidden="true"/><h2 className="font-title text-title-md">{layout.inspector}</h2></div>
          <p className={muted+" text-body-sm"}>{layout.inspectorText}</p>
          <div className="p-gutter-sm bg-light-surface-container-high dark:bg-dark-surface-container-high rounded"><p className="text-label-lg">{message(livePreview?"localActions":"noEffect")}</p><p className={muted+" text-body-sm"}>{message(livePreview?"localConfirmation":"futureDisabled")}</p></div>
        </aside>
      </div>
      {key==="sauvegardes"&&<a href="#/synchronisation" className={secondaryLink}>{message("journalLink")}</a>}
      <a href="#/dashboard" className={secondaryLink}>{message("dashboard")}</a>
    </main>
    <footer className="sticky bottom-0 flex justify-between flex-wrap gap-gutter-sm px-gutter-lg py-gutter-xs border-t border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container-low dark:bg-dark-surface-container-low text-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
      <span>{layout.module} • {message(livePreview?"localFooter":key==="sauvegardes"?"fullSnapshots":"engineUnavailable")}</span><span>{message("footer")}</span>
    </footer>
  </div>;
}
