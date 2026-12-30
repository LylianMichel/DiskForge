/**
 * Display-only FR/EN foundation (#673).
 *
 * The application remains French until the selector AND the in-scope screens
 * are wired and reviewed. These labels are not route IDs, permissions, native
 * command names, file paths or capability flags. Do not use them to grant or
 * infer access. The only persisted value is the exact locale code.
 */
export const SUPPORTED_LOCALES=Object.freeze(["fr","en"] as const);
export type DisplayLocale=typeof SUPPORTED_LOCALES[number];
export const DEFAULT_LOCALE:DisplayLocale="fr";
export const DISPLAY_LOCALE_KEY="diskforge-locale";

const FR=Object.freeze({
  "shell.navigation":"Navigation principale",
  "shell.sidebarCollapse":"Réduire la barre latérale",
  "shell.sidebarExpand":"Développer la barre latérale",
  "shell.localPreview":"Outils locaux · actions explicites",
  "shell.previewLocalName":"Outils locaux à confirmer",
  "shell.previewLocalTitle":"Outils locaux, sans synchronisation automatique",
  "shell.previewUnavailableName":"Aperçu de disponibilité",
  "shell.previewUnavailableTitle":"Aperçu, opérations indisponibles",
  "shell.nativeMode":"Mode natif • choix explicites",
  "shell.demoMode":"Mode démonstration • local",
  "shell.demoFooter":"DiskForge • aperçu Stitch",
  "shell.unavailable":"Indisponible",
  "shell.noOperation":"Aucune opération de ce module n’a été lancée.",
  "shell.backDashboard":"Retour au tableau de bord",
  "shell.dismissNotice":"Fermer la notification",
  "shell.refreshDemo":"Données de démonstration actualisées.",
  "navigation.overview":"Aperçu",
  "navigation.analysis":"Analyse",
  "navigation.files":"Fichiers",
  "navigation.operations":"Opérations",
  "navigation.sync":"Synchronisation",
  "navigation.integrations":"Intégrations",
  "navigation.preferences":"Préférences",
  "navigation.dashboard":"Tableau de bord",
  "navigation.disks":"Disques",
  "navigation.treemap":"Cartographie Treemap",
  "navigation.explorer":"Explorateur",
  "navigation.largeFiles":"Fichiers volumineux",
  "navigation.duplicates":"Doublons",
  "navigation.transfer":"Assistant de transfert",
  "navigation.history":"Historique",
  "navigation.games":"Bibliothèques de jeux",
  "navigation.reports":"Rapports et restauration",
  "navigation.search":"Recherche",
  "navigation.syncPreview":"Synchronisation",
  "navigation.conflicts":"Différences & conflits",
  "navigation.backups":"Sauvegardes & versions",
  "navigation.cloudExplorer":"Explorateur Cloud / NAS",
  "navigation.cloudPermissions":"Partages & permissions",
  "navigation.cloudRestore":"Restauration",
  "navigation.settings":"Paramètres",
  "availability.inProgress":"Intégration en cours",
  "availability.unavailable":"Non disponible",
  "appearance.title":"Apparence",
  "appearance.toggleTheme":"Basculer le thème d’apparence",
  "appearance.toggleThemeTip":"Changer de thème ; déployez la barre pour choisir l’accent",
  "appearance.theme":"Thème",
  "appearance.dark":"Sombre",
  "appearance.light":"Clair doux",
  "appearance.accent":"Couleur d’accent",
  "appearance.forge":"Iris Forge",
  "appearance.blue":"Saphir",
  "appearance.teal":"Jade",
  "appearance.violet":"Améthyste",
  "appearance.rose":"Grenat",
  "appearance.reset":"Rétablir Forge",
  "appearance.localOnly":"Préférences visuelles locales, sans accès supplémentaire aux fichiers.",
  "locale.label":"Langue",
  "locale.french":"Français",
  "locale.english":"English",
});
export type ShellMessageKey=keyof typeof FR;

const EN=Object.freeze({
  "shell.navigation":"Main navigation",
  "shell.sidebarCollapse":"Collapse the sidebar",
  "shell.sidebarExpand":"Expand the sidebar",
  "shell.localPreview":"Local tools · explicit actions",
  "shell.previewLocalName":"Local tools requiring confirmation",
  "shell.previewLocalTitle":"Local tools, without automatic synchronisation",
  "shell.previewUnavailableName":"Availability preview",
  "shell.previewUnavailableTitle":"Preview, operations unavailable",
  "shell.nativeMode":"Native mode • explicit choices",
  "shell.demoMode":"Demo mode • local",
  "shell.demoFooter":"DiskForge • Stitch preview",
  "shell.unavailable":"Unavailable",
  "shell.noOperation":"No operation from this module has been started.",
  "shell.backDashboard":"Back to dashboard",
  "shell.dismissNotice":"Dismiss notification",
  "shell.refreshDemo":"Demo data refreshed.",
  "navigation.overview":"Overview",
  "navigation.analysis":"Analysis",
  "navigation.files":"Files",
  "navigation.operations":"Operations",
  "navigation.sync":"Synchronisation",
  "navigation.integrations":"Integrations",
  "navigation.preferences":"Preferences",
  "navigation.dashboard":"Dashboard",
  "navigation.disks":"Drives",
  "navigation.treemap":"Treemap",
  "navigation.explorer":"File explorer",
  "navigation.largeFiles":"Large files",
  "navigation.duplicates":"Duplicates",
  "navigation.transfer":"Transfer assistant",
  "navigation.history":"History",
  "navigation.games":"Game libraries",
  "navigation.reports":"Reports and recovery",
  "navigation.search":"Search",
  "navigation.syncPreview":"Synchronisation",
  "navigation.conflicts":"Differences & conflicts",
  "navigation.backups":"Backups & versions",
  "navigation.cloudExplorer":"Cloud / NAS explorer",
  "navigation.cloudPermissions":"Shares & permissions",
  "navigation.cloudRestore":"Recovery",
  "navigation.settings":"Settings",
  "availability.inProgress":"Integration in progress",
  "availability.unavailable":"Not available",
  "appearance.title":"Appearance",
  "appearance.toggleTheme":"Toggle appearance theme",
  "appearance.toggleThemeTip":"Change theme; expand the sidebar to choose an accent",
  "appearance.theme":"Theme",
  "appearance.dark":"Dark",
  "appearance.light":"Soft light",
  "appearance.accent":"Accent colour",
  "appearance.forge":"Forge Iris",
  "appearance.blue":"Sapphire",
  "appearance.teal":"Jade",
  "appearance.violet":"Amethyst",
  "appearance.rose":"Garnet",
  "appearance.reset":"Restore Forge defaults",
  "appearance.localOnly":"Local appearance preferences, with no additional file access.",
  "locale.label":"Language",
  "locale.french":"Français",
  "locale.english":"English",
} satisfies Record<ShellMessageKey,string>);

export const SHELL_MESSAGES=Object.freeze({fr:FR,en:EN});

export function isDisplayLocale(value:unknown):value is DisplayLocale{
  return value==="fr"||value==="en";
}
export function safeDisplayLocale(value:unknown):DisplayLocale{
  return isDisplayLocale(value)?value:DEFAULT_LOCALE;
}
export function shellMessage(locale:unknown,key:ShellMessageKey):string{
  return SHELL_MESSAGES[safeDisplayLocale(locale)][key];
}

/** Unknown, absent or inaccessible preferences safely retain French. */
export function readDisplayLocale(storage?:Pick<Storage,"getItem">):DisplayLocale{
  try{return safeDisplayLocale((storage??globalThis.localStorage).getItem(DISPLAY_LOCALE_KEY));}
  catch{return DEFAULT_LOCALE;}
}
/** Invalid requests do not overwrite a valid preference; failure is optional. */
export function saveDisplayLocale(value:unknown,storage?:Pick<Storage,"setItem">):boolean{
  if(!isDisplayLocale(value))return false;
  try{(storage??globalThis.localStorage).setItem(DISPLAY_LOCALE_KEY,value);return true;}
  catch{return false;}
}
/** Only call from the future fully localised shell's presentation layer. */
export function applyDisplayLocale(value:unknown,root:Pick<HTMLElement,"lang">):void{
  root.lang=safeDisplayLocale(value);
}
