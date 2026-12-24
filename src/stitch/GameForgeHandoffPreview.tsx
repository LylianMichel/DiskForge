// DFU-029: local text export only. No link, launch, file save, IPC or network.
import {useEffect,useState} from "react";
import type {GameEntry} from "./nativeApi";
type GameRow = {
  client: "steam" | "epic_games";
  game_id: string;
  declared_size_bytes: number | null;
  location_kind: "observed_directory" | "unverified_manifest_path" | "unknown";
};
type Preview = {
  version: 1;
  consumer: "gameforge";
  state: "preview_only";
  observed_unix_seconds: number;
  games: GameRow[];
};

function exactObject(value: unknown, keys: string[]): value is Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  return Object.keys(value).length === keys.length && keys.every(key => Object.prototype.hasOwnProperty.call(value, key));
}

export function readGameForgePreview(input: unknown): Preview | null {
  if (!exactObject(input, ["version", "consumer", "state", "observed_unix_seconds", "games"])) return null;
  if (input.version !== 1 || input.consumer !== "gameforge" || input.state !== "preview_only" ||
      typeof input.observed_unix_seconds !== "number" || !Number.isSafeInteger(input.observed_unix_seconds) ||
      input.observed_unix_seconds < 0 || !Array.isArray(input.games) || input.games.length < 1 || input.games.length > 256) return null;
  const ids = new Set<string>();
  for (const row of input.games) {
    if (!exactObject(row, ["client", "game_id", "declared_size_bytes", "location_kind"])) return null;
    if (typeof row.game_id !== "string" ||
      !(row.client === "steam" && /^steam:[1-9][0-9]{0,9}$/.test(row.game_id) && Number(row.game_id.slice(6)) <= 4294967295 ||
        row.client === "epic_games" && /^epic:[^<>:"/\\|?*~\p{Cc}\p{Cf}]{1,255}$/u.test(row.game_id))) return null;
    if (row.declared_size_bytes !== null &&
        (typeof row.declared_size_bytes !== "number" || !Number.isSafeInteger(row.declared_size_bytes) || row.declared_size_bytes < 0)) return null;
    if (row.location_kind !== "observed_directory" && row.location_kind !== "unverified_manifest_path" && row.location_kind !== "unknown") return null;
    if (row.client === "epic_games" && row.location_kind === "observed_directory") return null;
    const id = row.game_id.toLowerCase();
    if (ids.has(id)) return null;
    ids.add(id);
  }
  return input as unknown as Preview;
}

export function GameForgeHandoffPreview({ preview, localText=false }: { preview: unknown;localText?:boolean }) {
  const data = readGameForgePreview(preview);
  return <section aria-label="Aperçu GameForge" className="rounded-md p-gutter-md border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface-container dark:bg-dark-surface-container">
    <h2 className="font-title text-title-md">GameForge — option désactivée</h2>
    <p role="status" className="text-light-warning dark:text-dark-warning text-body-sm">Aperçu local uniquement. Aucune donnée envoyée, aucun déplacement lancé.</p>
    {data ? <>
      <p className="text-body-sm">Version {data.version} · {data.games.length} titre(s) sélectionné(s) · observation Unix {data.observed_unix_seconds}</p>
      <ul className="mt-gutter-sm space-y-gutter-xs">
        {data.games.map(game => <li key={game.game_id} className="font-mono text-mono-sm break-all">
          {game.game_id} · {game.declared_size_bytes === null ? "Taille inconnue" : `${game.declared_size_bytes} octets déclarés`} · {game.location_kind === "observed_directory" ? "Dossier observé" : "Emplacement non vérifié"}
        </li>)}
      </ul>
    </> : <p role="alert" className="text-body-sm">Aperçu indisponible : sélectionner des observations valides et récentes.</p>}
    {data&&localText&&<div className="mt-gutter-sm"><label htmlFor="gameforge-json" className="text-body-sm">JSON V1 exportable manuellement (lecture seule)</label><textarea id="gameforge-json" aria-label="JSON GameForge minimal" readOnly rows={8} value={JSON.stringify(data,null,2)} className="w-full font-mono text-mono-sm bg-light-surface-container-low dark:bg-dark-surface-container-low rounded p-gutter-xs"/><p className="text-body-sm">Sélectionnez le texte et copiez-le vous-même si vous le souhaitez. Les identifiants peuvent révéler vos habitudes de jeu.</p></div>}
    <button type="button" disabled className="mt-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-primary dark:bg-dark-primary text-light-on-primary dark:text-dark-on-primary text-label-lg opacity-40">Exporter vers GameForge</button>
    <p className="text-body-sm mt-gutter-xs">La migration se fait exclusivement dans le client officiel si disponible. La nouvelle observation ne prouve pas l’intégrité du jeu.</p>
  </section>;
}

/** Display data only: never a native authorization or an importable observation. */
export function localGameForgePreview(game:GameEntry|undefined,observed:number|null|undefined,complete:boolean,now:number):Preview|null {
  if(!complete||!game||!Number.isSafeInteger(observed)||typeof observed!=="number"||observed<0||now<observed||now-observed>=300)return null;
  if(game.client!=="steam"&&game.client!=="epic_games")return null;
  if(typeof game.installed!=="boolean"||(game.installation_path!==null&&typeof game.installation_path!=="string"))return null;
  if(game.installed&&(game.client!=="steam"||!game.installation_path))return null;
  return readGameForgePreview({version:1,consumer:"gameforge",state:"preview_only",observed_unix_seconds:observed,
    games:[{client:game.client,game_id:game.id,declared_size_bytes:game.size_bytes,location_kind:game.installed?"observed_directory":game.installation_path?"unverified_manifest_path":"unknown"}]});
}

export function LocalGameForgeExport({game,observed,complete}:{game:GameEntry|undefined;observed:number|null|undefined;complete:boolean}){
  const [preview,setPreview]=useState<{game:GameEntry|undefined;data:Preview}|null>(null);
  const [clock,setClock]=useState(()=>Math.floor(Date.now()/1000));
  const available=localGameForgePreview(game,observed,complete,clock);
  useEffect(()=>{
    setPreview(null);
    const refresh=()=>setClock(Math.floor(Date.now()/1000));
    refresh();
    const timer=setInterval(refresh,1000);
    return ()=>clearInterval(timer);
  },[game,observed,complete]);
  const active=available&&preview&&preview.game===game&&preview.data.observed_unix_seconds===observed?preview.data:null;
  return <section aria-label="Export GameForge local" className="rounded-md p-gutter-md border border-light-outline-variant dark:border-dark-outline-variant">
    <h2 className="font-title text-title-md">GameForge : inventaire JSON local</h2>
    <p className="text-body-sm">Aucun receveur connecté ou transfert automatique. Préparez uniquement les champs du titre sélectionné, sans chemin, nom de fichier ou compte. Aucune commande de migration.</p>
    <button type="button" disabled={!available} className="mt-gutter-sm px-gutter-md py-gutter-xs rounded bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant disabled:opacity-40" onClick={()=>{const data=localGameForgePreview(game,observed,complete,Math.floor(Date.now()/1000));setPreview(data?{game,data}:null);}}>Préparer le JSON minimal</button>
    {!available&&<p role="status" className="text-body-sm">Aperçu indisponible : sélectionner une observation complète, récente et non ambiguë (moins de 5 minutes).</p>}
    {active&&<GameForgeHandoffPreview preview={active} localText/>}
    <p className="text-body-sm">Après une action réalisée séparément dans un client officiel, relancez la détection ou sélectionnez à nouveau la bibliothèque. Le chemin nouvellement observé ne suffit pas à prouver une migration ni l’intégrité du jeu.</p>
  </section>;
}
