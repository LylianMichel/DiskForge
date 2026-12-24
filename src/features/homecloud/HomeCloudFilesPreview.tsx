// Dormant render-only prototype. No IPC/fetch, tokens, path or actions.
export type HomeCloudFilePreview = {
  readonly id: string;
  readonly label: string;
  readonly sizeBytes: number | null;
};

export type HomeCloudFileView =
  | { readonly kind: "offline" }
  | { readonly kind: "refused" }
  | { readonly kind: "unavailable" }
  | { readonly kind: "empty" }
  | { readonly kind: "ready"; readonly entries: readonly HomeCloudFilePreview[] };

export function HomeCloudFilesPreview({ view }: { readonly view: HomeCloudFileView }) {
  // Refused/offline/unavailable never render previous metadata.
  const status =
    view.kind === "offline" ? "Volume distant indisponible."
    : view.kind === "refused" ? "Accès refusé."
    : view.kind === "unavailable" ? "Métadonnées indisponibles."
    : view.kind === "empty" ? "Ce dossier est vide."
    : null;

  return (
    <section aria-label="Aperçu HomeCloud" className="space-y-3">
      <h2 className="text-xl font-semibold">HomeCloud</h2>
      <p className="text-sm">Prévisualisation locale, module distant désactivé.</p>
      {status !== null ? (
        <p role="status">{status}</p>
      ) : view.kind === "ready" && (
        <table aria-label="Métadonnées de fichiers">
          <thead><tr><th scope="col">Nom</th><th scope="col">Taille</th></tr></thead>
          <tbody>{view.entries.map((entry) => (
            <tr key={entry.id}><td>{entry.label}</td><td>{entry.sizeBytes === null ? "Inconnue" : `${entry.sizeBytes} octets`}</td></tr>
          ))}</tbody>
        </table>
      )}
    </section>
  );
}
