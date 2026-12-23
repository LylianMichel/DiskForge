import type { DemoEntry } from "../lib/types";

export function EntryList({ entries }: { entries: DemoEntry[] }) {
  return (
    <ul>
      {entries.map((entry) => (
        <li key={entry.path}>{entry.path} — {entry.size} octets</li>
      ))}
    </ul>
  );
}
