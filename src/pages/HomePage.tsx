import { DemoInventory } from "../features/DemoInventory";

export function HomePage() {
  return (
    <main>
      <p className="badge">SPRINT 0 · PROTOTYPE</p>
      <h1>DiskForge</h1>
      <p>Analyse et gestion sûre du stockage.</p>
      <DemoInventory />
      <p>Aucun disque réel n’est analysé ou modifié dans ce prototype.</p>
    </main>
  );
}
