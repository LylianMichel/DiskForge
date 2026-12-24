"""P07-041 static regressions. Prints paths/rule labels, never secret contents.

Not a complete security scanner and not a substitute for review or dynamic tests.
No reading untracked files, local journals, environment values or user directories.
"""
from pathlib import Path
import json
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def require(condition, label):
    if not condition:
        raise AssertionError(label)


def main():
    conf = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
    csp = conf["app"]["security"]["csp"]
    directives = {row.split()[0]: row.split()[1:] for row in csp.split(";") if row.strip()}
    require(directives.get("default-src") == ["'self'"], "default-src local uniquement")
    require(set(directives.get("connect-src", [])) <= {"ipc:", "http://ipc.localhost", "'self'"},
            "connect-src ne doit pas autoriser réseau externe")
    require("'unsafe-eval'" not in csp and "*" not in csp, "CSP assouplie")
    require("remote" not in conf["app"]["security"], "pas de capacité distante dans configuration")
    for path in (ROOT / "src-tauri/capabilities").glob("*.json"):
        data = json.loads(path.read_text(encoding="utf-8"))
        require(not data.get("remote"), f"capacité distante : {path.name}")
        require(not data.get("permissions"), f"permissions renderer ajoutées : {path.name} — revue obligatoire")
    # All IPC modules, not just commands/mod.rs: S5/S6 add dedicated modules.
    command_root = ROOT / "src-tauri/src/commands"
    commands = {}
    seen = set()
    for path in sorted(command_root.rglob("*.rs")):
        text = path.read_text(encoding="utf-8")
        found = re.findall(r"#\[tauri::command\]\s*pub\s+(?:async\s+)?fn\s+(\w+)\s*\((.*?)\)\s*->", text, re.S)
        # Fail closed if an annotation is present but the reviewed signature parser missed it.
        require(len(found) == text.count("#[tauri::command]"),
                f"signature IPC non reconnue : {path.relative_to(ROOT)}")
        parts = list(path.relative_to(command_root).with_suffix("").parts)
        if parts[-1] == "mod":
            parts.pop()
        for name, params in found:
            qualified = "::".join(parts + [name])
            require(qualified not in seen, f"commande IPC dupliquée : {qualified}")
            seen.add(qualified)
            commands[qualified] = params
    required = {"choose_and_start_scan", "choose_and_start_transfer", "review_duplicate_group",
                "choose_game_library", "games_discovery::discover_game_libraries", "directory_compare::choose_and_compare_directories",
                "directory_compare::cancel_directory_comparison", "reports::list_reports",
                "reports::export_report", "reports::restore_report"}
    require(required <= set(commands), "commandes sensibles absentes de la revue")
    handler = (ROOT / "src-tauri/src/lib.rs").read_text(encoding="utf-8")
    registered_block = re.search(r"tauri::generate_handler!\[(.*?)\]", handler, re.S)
    require(registered_block is not None, "liste de handlers IPC introuvable")
    registered = set(re.findall(r"commands::(\w+(?:::\w+)*)", registered_block.group(1)))
    require(registered == set(commands), "la liste des commandes IPC déclarées et enregistrées diverge")
    for name, params in commands.items():
        require(not re.search(r"\b(?:source|destination|target|path|root|command|shell|url)\s*:", params),
                f"{name}: entrée de chemin/commande arbitraire à examiner")
        require(not re.search(r"\b(?:PathBuf|Path)\b", params), f"{name}: paramètre de chemin à examiner")
    for path in [".env", ".env.local", "fake.pem", "fake.key", "fake.sqlite3", "fake.db", "fake.log",
                 "scans/example.json", "exports/example.json"]:
        result = subprocess.run(["git", "-C", str(ROOT), "check-ignore", "-q", "--", path])
        require(result.returncode == 0, f"fichier sensible non ignoré : {path}")

    # Heuristiques sur les seuls blobs suivis. N'afficher ni caractères capturés ni extraits.
    patterns = {
        "clé privée PEM": rb"-----BEGIN (?:RSA |EC |OPENSSH |DSA |ENCRYPTED )?PRIVATE KEY-----",
        "jeton GitHub": rb"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,})\b",
        "identifiant AWS": rb"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b",
    }
    for raw in git("ls-files", "-z").split(b"\0"):
        if not raw:
            continue
        rel = raw.decode("utf-8")
        path = ROOT / rel
        require(not path.is_symlink(), f"lien suivi non prévu : {rel}")
        require(path.suffix.lower() not in {".sqlite", ".sqlite3", ".db", ".pem", ".key", ".pfx", ".p12"},
                f"extension sensible suivie : {rel}")
        require(not (path.name.startswith(".env") and path.name != ".env.example"), f"configuration locale suivie : {rel}")
        if path.stat().st_size > 4 * 1024 * 1024:
            print(f"NON INSPECTÉ (taille) : {rel}")
            continue
        data = path.read_bytes()
        if b"\0" in data:
            continue
        for label, pattern in patterns.items():
            require(not re.search(pattern, data), f"suspect {label} : {rel}")
    print("P07-041 : garde-fous statiques et heuristiques vérifiés (pas d'audit exhaustif).")


if __name__ == "__main__":
    try:
        main()
    except (AssertionError, OSError, subprocess.SubprocessError, KeyError, ValueError) as err:
        print(f"REFUS / REVUE : {err}", file=sys.stderr)
        raise SystemExit(1)
