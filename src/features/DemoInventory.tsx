import fixture from "../../tests/fixtures/inventory.json";
import { EntryList } from "../components/EntryList";

export function DemoInventory() {
  const total = fixture.entries.reduce((sum, entry) => sum + entry.size, 0);
  return (
    <section aria-labelledby="sample-title">
      <h2 id="sample-title">Inventaire fictif</h2>
      <EntryList entries={fixture.entries} />
      <p>Total logique : {total} octets</p>
    </section>
  );
}
