import type {ReactNode} from "react";
import type {Difference} from "./localSyncPreviewApi";
import type {ConflictRow} from "./localSyncConflictApi";

/** This projection uses only the validated relative observations already
 * returned by the native comparison. It has no IPC, file access, drag/drop
 * handler, path authority, snapshot or transfer decision. */
type ObservedRow=Difference|ConflictRow;
type Tone="neutral"|"presence"|"modified"|"conflict"|"absent";
type Side={name:string|null;label:string;tone:Tone};
interface Presentation {status:string;source:Side;destination:Side;proof:string;explanation:string}
const colors:Record<Tone,string>={
  neutral:"border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface dark:text-dark-on-surface",
  presence:"border-l-light-success dark:border-l-dark-success text-light-success dark:text-dark-success",
  modified:"border-l-light-warning dark:border-l-dark-warning text-light-warning dark:text-dark-warning",
  conflict:"border-l-light-error dark:border-l-dark-error text-light-error dark:text-dark-error",
  absent:"border-light-outline-variant dark:border-dark-outline-variant text-light-on-surface-variant dark:text-dark-on-surface-variant",
};
function observed(name:string|null,label:string,tone:Tone):Side{
  // Missing data is never represented as a deleted, empty or modified file.
  return name===null?{name:null,label:"Non observé",tone:"absent"}:{name,label,tone};
}
export function comparisonPresentation(row:ObservedRow):Presentation{
  const proof="base_revision" in row&&row.base_revision!==null?"Révision commune "+row.base_revision:"Base commune non prouvée";
  let status:string, leftLabel="Présent observé",rightLabel="Présent observé",left:Tone="neutral",right:Tone="neutral";
  let explanation="Observation relative uniquement ; aucun transfert, suppression ou remplacement déduit.";
  switch(row.kind){
    case "source_only": status="Source seulement";leftLabel="Présent uniquement à gauche";left="presence";explanation="L’absence à droite est une observation, pas une suppression ni une demande de copie.";break;
    case "destination_only":status="Destination seulement";rightLabel="Présent uniquement à droite";right="presence";explanation="L’absence à gauche est une observation, pas une suppression ni une demande de copie.";break;
    case "content_different":status="Contenu différent";leftLabel=rightLabel="Contenu différent (sens inconnu)";left=right="modified";explanation="Les contenus diffèrent. Sans base commune, aucune version plus récente ou prioritaire n’est déduite.";break;
    case "type_conflict":status="Conflit de type";leftLabel=rightLabel="Type incompatible";left=right="conflict";break;
    case "case_conflict":status="Conflit de casse";leftLabel=rightLabel="Nom distinct par la casse";left=right="conflict";break;
    case "source_changed":status="Édition source";leftLabel="Version modifiée à gauche";rightLabel="Version de référence observée";left="modified";explanation="L’écart à gauche est établi relativement à la dernière base commune observée, sans autoriser une opération.";break;
    case "destination_changed":status="Édition destination";rightLabel="Version modifiée à droite";leftLabel="Version de référence observée";right="modified";explanation="L’écart à droite est établi relativement à la dernière base commune observée, sans autoriser une opération.";break;
    case "concurrent_change":status="Éditions concurrentes possibles";leftLabel=rightLabel="Écart concurrent possible";left=right="conflict";explanation="Les états diffèrent de la base commune. Ne choisissez aucune version automatiquement.";break;
    case "source_absent":status="Source absente";rightLabel="Présent à droite";right="presence";explanation="L’absence observée à gauche ne prouve ni une suppression volontaire ni son autorisation.";break;
    case "destination_absent":status="Destination absente";leftLabel="Présent à gauche";left="presence";explanation="L’absence observée à droite ne prouve ni une suppression volontaire ni son autorisation.";break;
    case "structural_conflict":status="Conflit de type ou casse";leftLabel=rightLabel="Structure incompatible";left=right="conflict";break;
    case "indeterminate":status="Base commune indéterminée";leftLabel=rightLabel="État non départagé";explanation="La preuve de base manque : aucune causalité, priorité, suppression ou restauration n’est déduite.";break;
  }
  return {status,source:observed(row.source,leftLabel,left),destination:observed(row.destination,rightLabel,right),proof,explanation};
}
function SideObservation({side}:{side:Side}){
  return <div data-tone={side.tone} className={"min-w-0 border-l-4 rounded-sm p-gutter-sm flex flex-col gap-1 "+colors[side.tone]}>
    <span className="font-semibold text-label-md">{side.label}</span>
    {side.name!==null?<span className="font-mono break-all text-light-on-surface dark:text-dark-on-surface">{side.name}</span>:<span aria-label="Aucune entrée observée">—</span>}
  </div>;
}
export function NativeSyncDiffTable({rows,selected=null,renderDecision}:{rows:readonly ObservedRow[];selected?:number|null;renderDecision?:(index:number)=>ReactNode}){
  const hasDecisions=!!renderDecision;
  return <div className="flex flex-col gap-gutter-sm">
    <p className="text-body-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">Comparaison côte à côte : vert = présence d’un seul côté, jaune = contenu ou version différent(e), rouge = conflit, gris = absence ou état non départagé. Les libellés restent explicites sans couleur.</p>
    <div className="overflow-x-auto"><table aria-label="Comparaison locale gauche droite" className={"w-full text-body-sm table-fixed "+(hasDecisions?"min-w-[48rem]":"min-w-[36rem]")}>
      <thead><tr className="text-left"><th scope="col" className={(hasDecisions?"w-[30%]":"w-[36%]")+" p-gutter-sm"}>Source (gauche)</th><th scope="col" className={(hasDecisions?"w-[30%]":"w-[36%]")+" p-gutter-sm"}>Destination (droite)</th><th scope="col" className={(hasDecisions?"w-[25%]":"")+" p-gutter-sm"}>État et preuve</th>{hasDecisions&&<th scope="col" className="w-[15%] p-gutter-sm">Décision</th>}</tr></thead>
      <tbody>{rows.map((row,index)=>{
        const view=comparisonPresentation(row);
        return <tr key={row.source??row.destination??index} data-kind={row.kind} className={"align-top border-t border-light-outline-variant dark:border-dark-outline-variant "+(selected===index?"bg-light-surface-container-high dark:bg-dark-surface-container-high":"")}>
          <td className="align-top p-1"><SideObservation side={view.source}/></td><td className="align-top p-1"><SideObservation side={view.destination}/></td>
          <td className="align-top p-gutter-sm break-words"><span className="font-semibold">{view.status}</span>{hasDecisions&&<p className="text-label-sm">{view.proof}</p>}</td>
          {hasDecisions&&<td className="align-top p-gutter-sm">{renderDecision(index)}</td>}
        </tr>;
      })}</tbody>
    </table></div>
  </div>;
}
export function NativeSyncDecisionPreview({row}:{row:ConflictRow}){
  const view=comparisonPresentation(row);
  return <aside aria-label="Aperçu avant décision" className="rounded border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md flex flex-col gap-gutter-sm">
    <h4 className="font-title">Aperçu avant décision : {view.status}</h4>
    <div className="grid grid-cols-1 sm:grid-cols-2 gap-gutter-sm">
      <div><h5 className="font-semibold text-label-lg mb-1">Source (gauche)</h5><SideObservation side={view.source}/></div>
      <div><h5 className="font-semibold text-label-lg mb-1">Destination (droite)</h5><SideObservation side={view.destination}/></div>
    </div>
    <p className="text-label-md font-semibold">{view.proof}</p>
    <p className="text-body-sm">{view.explanation} Aucun aperçu du contenu du fichier ni preuve de restauration n’est disponible dans ce rapport.</p>
  </aside>;
}
