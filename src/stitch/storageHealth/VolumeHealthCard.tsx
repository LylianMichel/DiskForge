/** Maquette isolée, NON montée dans les routes natives. N'exécute aucun appel. */
export type FixtureHealthState = "reported_healthy" | "warning" | "unhealthy" | "unknown";
export type FixtureSample = Readonly<{
  source: "fixture";
  state: FixtureHealthState;
  observedAt: number;
  temperatureCelsius: number | null;
  maxOperatingTemperatureCelsius: number | null;
  wearPercent: number | null;
}>;
export type PreparedDriverSample = Readonly<Omit<FixtureSample, "source" | "state" | "wearPercent"> & {source: "windows_storage_ioctl"; state: "warning" | "unknown"; wearPercent: null}>;
type Sample = FixtureSample | PreparedDriverSample;
type Source = Sample["source"];
const labels: Record<FixtureHealthState, string> = {
  reported_healthy: "Sain déclaré par le fournisseur",
  warning: "Avertissement déclaré",
  unhealthy: "Défaillance déclarée",
  unknown: "État inconnu",
};
const maxAge = 15 * 60;
const maxHistory = 16;
function temperature(value: number | null): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= 125;
}
function wear(value: number | null): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 100;
}
function date(value: number): boolean {
  return Number.isSafeInteger(value) && value > 0 && Number.isFinite(new Date(value * 1000).getTime());
}
function current(sample: Sample | undefined, now: number, source: Source): sample is Sample {
  return sample?.source === source && date(now) && date(sample.observedAt) &&
    now >= sample.observedAt && now - sample.observedAt <= maxAge;
}
function normalizedState(sample: Sample): FixtureHealthState {
  // Driver prediction has no portable healthy or wear interpretation.
  if (sample.source === "windows_storage_ioctl") return sample.state === "warning" ? "warning" : "unknown";
  // Aucune approbation par défaut et refus d'une source non prévue.
  if (!Object.prototype.hasOwnProperty.call(labels, sample.state) || (!temperature(sample.temperatureCelsius) && !(wear(sample.wearPercent) && sample.wearPercent > 0))) return "unknown";
  return sample.state;
}
function timestamp(value: number) {
  return date(value) ? new Date(value * 1000).toISOString().replace("T", " ").slice(0, 19) + " UTC" : "Date inconnue";
}

export function VolumeHealthCard(props: {label: string; samples: readonly FixtureSample[]; now: number}) {
  return <HealthCard {...props} source="fixture"/>;
}
/** Dormant illustration of the driver display contract. Not mounted, no IPC.
 * These are synthetic inputs until #187's proof + deadline gate is passed. */
export function PreparedNativeVolumeHealthCard(props: {label: string; samples: readonly PreparedDriverSample[]; now: number}) {
  return <HealthCard {...props} source="windows_storage_ioctl"/>;
}
function HealthCard({label, samples, now, source}: {label: string; samples: readonly Sample[]; now: number; source: Source}) {
  const driver = source === "windows_storage_ioctl";
  const valid = samples.length <= maxHistory && samples.every((sample, index) =>
    sample.source === source && date(sample.observedAt) && (index === 0 || samples[index-1].observedAt < sample.observedAt)
  );
  const latest = valid ? samples[samples.length - 1] : undefined;
  const fresh = current(latest, now, source);
  const state = fresh ? normalizedState(latest) : "unknown";
  const alerts: string[] = [];
  if (fresh && state === "warning") alerts.push(driver ? "Prédiction de panne déclarée par le pilote" : "Avertissement fournisseur");
  if (fresh && state === "unhealthy") alerts.push("Défaillance fournisseur");
  if (fresh && temperature(latest.temperatureCelsius) && temperature(latest.maxOperatingTemperatureCelsius) && latest.temperatureCelsius >= latest.maxOperatingTemperatureCelsius) alerts.push("Température nominale maximale atteinte");
  if (!driver && fresh && wear(latest.wearPercent) && latest.wearPercent === 100) alerts.push("Limite d’usure estimée atteinte");
  const surface = "border border-light-outline-variant dark:border-dark-outline-variant rounded-lg bg-light-surface-container-low dark:bg-dark-surface-container-low";
  const muted = "text-light-on-surface-variant dark:text-dark-on-surface-variant";
  return <article aria-label="Santé du volume — maquette" className={surface + " p-gutter-lg space-y-gutter-md"}>
    <header>
      <p className={"text-label-sm uppercase " + muted}>{driver ? "Contrat pilote Windows • aperçu fictif, option inactive" : "Données fictives • aucune sonde native"}</p>
      <h3 className="font-title text-title-md">{label}</h3>
      <p role="status" className={state === "unhealthy" || state === "warning" ? "text-light-warning dark:text-dark-warning font-medium" : muted}>{driver && state === "warning" ? "Prédiction de panne déclarée" : labels[state]}</p>
      <p className={"text-label-sm " + muted}>{fresh ? "Mesure fictive : " + timestamp(latest.observedAt) : latest ? "Mesure ancienne ou date invalide" : "Aucune mesure exploitable"}</p>
    </header>
    <dl className="grid grid-cols-2 gap-gutter-sm">
      <div><dt className={muted}>Température</dt><dd className="font-mono">{fresh && temperature(latest.temperatureCelsius) ? latest.temperatureCelsius + " °C" : "Indisponible"}</dd></div>
      <div><dt className={muted}>Usure consommée</dt><dd className="font-mono">{!driver && fresh && wear(latest.wearPercent) ? latest.wearPercent + " %" : "Indisponible"}</dd></div>
    </dl>
    {alerts.length > 0 && <aside aria-label="Alertes informatives" className="text-light-warning dark:text-dark-warning">
      <p>Indications uniquement ; aucune action automatique.</p>
      <ul className="list-disc pl-gutter-lg">{alerts.map(alert => <li key={alert}>{alert}</li>)}</ul>
    </aside>}
    <section aria-label="Historique de la session">
      <h4 className="font-title">Historique local fictif</h4>
      {!valid || samples.length === 0 ? <p className={muted}>Historique indisponible</p> :
        <ol className="text-body-sm space-y-gutter-xs">
          {samples.slice().reverse().map(sample => <li key={sample.observedAt} className="flex flex-wrap gap-gutter-sm"><time dateTime={new Date(sample.observedAt * 1000).toISOString()}>{timestamp(sample.observedAt)}</time><span>{labels[normalizedState(sample)]}</span><span>{temperature(sample.temperatureCelsius) ? sample.temperatureCelsius + " °C" : "Température inconnue"}</span></li>)}
        </ol>}
    </section>
  </article>;
}
