import {safeDisplayLocale} from "./locale";
import type {DashboardWidget,FavoritePage} from "./dashboardPreferences";

type DashboardCopy={
  summary:string; widgetsLegend:string; widgetsHint:string;
  showPrefix:string; moveUpPrefix:string; moveDownPrefix:string;
  favoritesLegend:string; favoritesHint:string; favoritePrefix:string;
  reset:string; shortcutsLabel:string; favoritesTitle:string; keyboardHint:string; emptyFavorites:string;
  orderChanged:string; visibilityChanged:string; favoritesChanged:string; temporarySuffix:string;
  resetSaved:string; resetTemporary:string;
};

const FR:DashboardCopy={
  summary:"Personnaliser le tableau de bord",widgetsLegend:"Ordre et visibilité des cartes",
  widgetsHint:"Le panneau d’analyse et les contrôles du cache restent accessibles. Masquer une carte ne supprime aucune observation.",
  showPrefix:"Afficher : ",moveUpPrefix:"Remonter ",moveDownPrefix:"Descendre ",
  favoritesLegend:"Favoris de navigation",
  favoritesHint:"Pages déjà accessibles uniquement. Les nouveaux favoris sont ajoutés en fin de liste. Aucune opération n’est lancée par ces liens.",
  favoritePrefix:"Favori : ",reset:"Réinitialiser la disposition et les favoris",
  shortcutsLabel:"Raccourcis Storage Suite",favoritesTitle:"Favoris du tableau de bord",
  keyboardHint:"Placez le focus (Tab) sur la zone des favoris ou un lien, puis utilisez le chiffre affiché (1–9). Tab et Entrée restent disponibles ; aucun raccourci global.",
  emptyFavorites:"Aucun favori. Ajoutez-en depuis la personnalisation.",
  orderChanged:"Ordre des cartes modifié.",visibilityChanged:"Visibilité de la carte modifiée.",favoritesChanged:"Favoris de navigation modifiés.",
  temporarySuffix:" Préférences actives tant que cette vue reste ouverte.",
  resetSaved:"Disposition et favoris réinitialisés. Données inchangées.",
  resetTemporary:"Disposition réinitialisée dans cette vue. Stockage des préférences indisponible."
};
const EN:DashboardCopy={
  summary:"Personalise the dashboard",widgetsLegend:"Card order and visibility",
  widgetsHint:"The analysis panel and cache controls remain accessible. Hiding a card does not delete any observation.",
  showPrefix:"Show: ",moveUpPrefix:"Move up ",moveDownPrefix:"Move down ",
  favoritesLegend:"Navigation favourites",
  favoritesHint:"Only pages already accessible. New favourites are added at the end of the list. These links start no operation.",
  favoritePrefix:"Favourite: ",reset:"Reset layout and favourites",
  shortcutsLabel:"Storage Suite shortcuts",favoritesTitle:"Dashboard favourites",
  keyboardHint:"Focus (Tab) the favourites area or a link, then use the displayed digit (1–9). Tab and Enter remain available; there is no global shortcut.",
  emptyFavorites:"No favourites. Add them from personalisation.",
  orderChanged:"Card order changed.",visibilityChanged:"Card visibility changed.",favoritesChanged:"Navigation favourites changed.",
  temporarySuffix:" Preferences remain active while this view stays open.",
  resetSaved:"Layout and favourites reset. Data unchanged.",
  resetTemporary:"Layout reset in this view. Preference storage unavailable."
};

const EN_WIDGETS:Readonly<Record<DashboardWidget,string>>=Object.freeze({
  capacity:"Capacity summary",volumes:"Drives and volumes",treemap:"Proportional treemap",
  types:"Breakdown by type",largest:"Largest folders",operations:"Storage operations"
});
const EN_FAVORITES:Readonly<Record<FavoritePage,string>>=Object.freeze({
  disques:"Drives",treemap:"Treemap",explorateur:"File explorer","fichiers-volumineux":"Large files",
  doublons:"Duplicates",transfert:"Transfer assistant",historique:"History",jeux:"Game libraries",rapports:"Reports and recovery"
});

export type DashboardPreferenceChange="order"|"visibility"|"favorites";
export type DashboardPreferenceNotice=DashboardPreferenceChange|"reset";

export function dashboardPersonalizationMessages(locale:unknown):DashboardCopy {
  return safeDisplayLocale(locale)==="en"?EN:FR;
}
// Localized labels never replace the model's allowlisted widget/route identifiers.
export function dashboardWidgetLabel(locale:unknown,id:DashboardWidget,frenchLabel:string):string {
  return safeDisplayLocale(locale)==="en"?EN_WIDGETS[id]:frenchLabel;
}
export function dashboardFavoriteLabel(locale:unknown,page:FavoritePage,frenchLabel:string):string {
  return safeDisplayLocale(locale)==="en"?EN_FAVORITES[page]:frenchLabel;
}
export function dashboardPreferenceNotice(locale:unknown,event:DashboardPreferenceNotice,saved:boolean):string {
  const t=dashboardPersonalizationMessages(locale);
  if(event==="reset")return saved?t.resetSaved:t.resetTemporary;
  const message=event==="order"?t.orderChanged:event==="visibility"?t.visibilityChanged:t.favoritesChanged;
  return saved?message:message+t.temporarySuffix;
}
