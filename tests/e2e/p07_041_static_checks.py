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
    text = (ROOT / "src-tauri/src/commands/mod.rs").read_text(encoding="utf-8")
    commands = re.findall(r"#\[tauri::command\]\s*pub\s+(?:async\s+)?fn\s+(\w+)\s*\((.*?)\)\s*->", text, re.S)
    required = {"choose_and_start_scan", "choose_and_start_transfer", "review_duplicate_group"}
    require(required <= {name for name, _ in commands}, "commandes sensibles absentes de la revue")
    for name, params in commands:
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
