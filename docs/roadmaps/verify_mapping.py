#!/usr/bin/env python3
"""Verify frozen roadmap bytes and exact 132-entry mapping, without GitHub or writes."""
from pathlib import Path
import hashlib
import json
import re

ROOT = Path(__file__).resolve().parent
SOURCES = {"originaux/07-diskforge.md": "P07", "originaux/11-fileforge.md": "P11", "originaux/14-syncforge.md": "P14"}
EXPECTED = {f"{prefix}-{i:03d}" for prefix in SOURCES.values() for i in range(1, 45)}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify(root=ROOT, mapping=None):
    if mapping is None:
        mapping = json.loads((root / "mapping-original-tickets.json").read_text(encoding="utf-8"))
    require(mapping.get("schema_version") == 1, "Version de schéma inconnue")
    require(mapping.get("repository") == "LylianMichel/DiskForge", "Dépôt inattendu")
    metas = mapping.get("sources", [])
    require(len(metas) == 3 and {m["path"] for m in metas} == set(SOURCES), "Sources inattendues ou dupliquées")
    original_rows = {}
    for meta in metas:
        path = meta["path"]
        require(meta["project"] == SOURCES[path], f"Projet source incohérent : {path}")
        raw = (root / path).read_bytes()
        require(len(raw) == meta["bytes"], f"Longueur source différente : {path}")
        require(hashlib.sha256(raw).hexdigest() == meta["sha256"], f"Empreinte source différente : {path}")
        pattern = rf"^\|\s*☐\s+({SOURCES[path]}-\d{{3}})\s*\|\s*(.*?)\s*\|"
        for lineno, line in enumerate(raw.decode("utf-8").splitlines(), 1):
            match = re.match(pattern, line)
            if match:
                ticket_id, title = match.groups()
                require(ticket_id not in original_rows, f"ID source dupliqué : {ticket_id}")
                original_rows[ticket_id] = (path, lineno, title)
    require(set(original_rows) == EXPECTED, "Ensemble des lignes source différent de P07/P11/P14 001–044")
    entries = mapping.get("tickets", [])
    require(len(entries) == 132 and {e["id"] for e in entries} == EXPECTED, "Mapping incomplet ou IDs dupliqués")
    issue_numbers = [e["github_issue"] for e in entries]
    require(all(type(i) is int and i > 0 for i in issue_numbers), "Numéro GitHub invalide")
    require(len(set(issue_numbers)) == 132, "Numéro GitHub dupliqué")
    for entry in entries:
        ticket_id = entry["id"]
        require((entry["source"], entry["source_line"], entry["title"]) == original_rows[ticket_id], f"Ligne ou titre d'origine différent : {ticket_id}")
        require(type(entry["sprint"]) is int and entry["sprint"] >= 0 and type(entry["milestone"]) is int and entry["milestone"] > 0, f"Sprint/milestone invalide : {ticket_id}")
    return len(entries)


if __name__ == "__main__":
    try:
        count = verify()
    except (ValueError, KeyError, TypeError, OSError) as exc:
        raise SystemExit(f"Mapping refusé : {exc}")
    print(f"Mapping valide : {count}/132 tickets, 132 issues uniques, trois empreintes originales exactes.")
