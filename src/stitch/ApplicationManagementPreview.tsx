import { useEffect, useRef, useState } from "react";
import {
  type ManagementEvent,
  type ManagementMode,
  type ManagementState,
  reviewedSettingsDraft,
  transitionManagement,
} from "./applicationManagement";

const buttonClass = "rounded-md border border-light-outline-variant dark:border-dark-outline-variant px-gutter-md py-gutter-xs focus-visible:ring-2 focus-visible:ring-accent disabled:opacity-50";

// Non monté dans le shell. Accessible uniquement au harness de maquette.
export function ApplicationManagementPreview({ mode = "disabled" }: { mode?: ManagementMode }) {
  return <ManagementPanel key={mode} mode={mode} />;
}

function ManagementPanel({ mode }: { mode: ManagementMode }) {
  const [state, setState] = useState<ManagementState>("idle");
  const prepare = useRef<HTMLButtonElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const action = (event: ManagementEvent) => setState((current) => transitionManagement(mode, current, event));
  const draft = reviewedSettingsDraft(mode, state);

  useEffect(() => {
    if (state === "review") cancel.current?.focus();
    if (state === "cancelled" || state === "simulated") prepare.current?.focus();
  }, [state]);

  return <section aria-label="Gestion des applications" className="rounded-lg border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md space-y-3">
    <h3 className="font-title text-title-md">Applications installées</h3>
    <p>{mode === "fixture" ? "Données fictives — simulation uniquement" : "Option indisponible : validation Windows requise."}</p>
    <p>DiskForge ne désinstalle aucune application et ne supprime aucun dossier.
      Le passage au gestionnaire Windows, s’il est activé dans une future version,
      ouvrira uniquement les Paramètres ; Windows et toi garderez la décision.</p>
    <button ref={prepare} type="button" className={buttonClass}
      disabled={mode !== "fixture" || state === "review"} onClick={() => action("prepare")}>
      Préparer l’ouverture des Paramètres
    </button>
    {state === "review" && <div role="dialog" aria-label="Confirmer la simulation"
      className="rounded-md border border-light-outline-variant dark:border-dark-outline-variant p-gutter-md space-y-3"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          action("cancel");
        }
      }}>
      <p>Simulation : rien ne sera ouvert. Aucun logiciel ne sera désinstallé,
        aucune commande ni modification ne sera effectuée.</p>
      <button ref={cancel} type="button" className={buttonClass} onClick={() => action("cancel")}>Annuler</button>
      <button type="button" className={buttonClass} onClick={() => action("confirm")}>Confirmer la simulation</button>
    </div>}
    {state === "cancelled" && <p role="status">Action annulée avant toute ouverture.</p>}
    {draft !== null && <p role="status">Brouillon de passage aux Paramètres prêt. Aucun lancement effectué.</p>}
  </section>;
}
