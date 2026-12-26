"""P07-041 static regressions. Prints paths/rule labels, never secret contents.

Not a complete security scanner and not a substitute for review or dynamic tests.
No reading untracked files, local journals, environment values or user directories.
"""
from pathlib import Path
import json
import re
import subprocess
import sys
import tomllib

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
    # Match the entire invocation including the reviewed #[cfg(...)]
    # annotations, not the first closing attribute bracket. Reject unknown
    # list syntax, duplicate entries and conditionally hidden old commands.
    require(handler.count("tauri::generate_handler![") == 1, "liste IPC unique requise")
    registered_block = re.search(r"tauri::generate_handler!\[(.*?)\]\)", handler, re.S)
    require(registered_block is not None, "liste de handlers IPC introuvable")
    cfg = '#[cfg(all(windows, feature = "homecloud-native"))]'
    entry = re.compile(r"(?:(?P<gate>" + re.escape(cfg) + r")\s*)?commands::(?P<name>\w+(?:::\w+)*),")
    contents = registered_block.group(1)
    require(not entry.sub("", contents).strip(), "syntaxe handler IPC non reconnue")
    registered = {}
    for match in entry.finditer(contents):
        name = match.group("name")
        require(name not in registered, f"handler IPC dupliqué : {name}")
        registered[name] = match.group("gate") is not None
    require(set(registered) == set(commands), "la liste des commandes IPC déclarées et enregistrées diverge")
    homecloud = {
        "homecloud::homecloud_session_snapshot": "window:WebviewWindow,state:State<'_,HomeCloudState>",
        "homecloud::homecloud_begin_connect": "window:WebviewWindow,state:State<'_,HomeCloudState>,epoch:String",
        "homecloud::homecloud_list_roots": "window:WebviewWindow,state:State<'_,HomeCloudState>,epoch:String",
        "homecloud::homecloud_open_root": "window:WebviewWindow,state:State<'_,HomeCloudState>,epoch:String,revision:String,slot:u16",
        "homecloud::homecloud_disconnect": "window:WebviewWindow,state:State<'_,HomeCloudState>,epoch:String",
    }
    require({name for name, gated in registered.items() if gated} == set(homecloud),
            "seuls les cinq IPC HomeCloud évalués doivent être Windows feature-on")
    require({name for name in registered if name.startswith("homecloud::")} == set(homecloud),
            "surface IPC HomeCloud exacte")
    for name, expected in homecloud.items():
        actual = re.sub(r"\s+", "", commands[name]).rstrip(",")
        require(actual == expected, f"signature IPC HomeCloud imprévue : {name}")
    copy_queue = {
        "fileforge_queue::fileforge_queue_snapshot": "window:WebviewWindow,state:State<'_,QueueOwner>",
        "fileforge_queue::fileforge_queue_pick": "window:WebviewWindow,state:State<'_,QueueOwner>,epoch:u64,revision:u64",
        "fileforge_queue::fileforge_queue_dispatch": "window:WebviewWindow,state:State<'_,QueueOwner>,epoch:u64,revision:u64,id:u64",
        "fileforge_queue::fileforge_queue_cancel": "window:WebviewWindow,state:State<'_,QueueOwner>,epoch:u64,revision:u64,id:u64",
    }
    require({name for name in registered if name.startswith("fileforge_queue::")} == set(copy_queue),
            "surface IPC file candidate exacte")
    for name, expected in copy_queue.items():
        actual = re.sub(r"\s+", "", commands[name]).rstrip(",")
        require(actual == expected, f"signature IPC file imprévue : {name}")
    require("const QUEUE_RUNTIME_ALLOWED: bool = false;" in (command_root / "fileforge_queue.rs").read_text(encoding="utf-8"),
            "file candidate : activation interdite sans recette native")
    require("NATIVE_QUEUE_CANDIDATE=false" in (ROOT / "src/stitch/fileForgeQueueApi.ts").read_text(encoding="utf-8"),
            "file candidate : pas d’IPC spontané en production")
    require("QueueOwner::new(transfer.clone())" in handler and ".manage(transfer)" in handler,
            "file candidate : même worker natif géré")
    for event_owner in ("webview", "window"):
        require(re.search(r"if commands::fileforge_queue::QUEUE_RUNTIME_ALLOWED\s*\{\s*if let Some\(state\) = " + event_owner + r"\.try_state::<QueueOwner>\(\)", handler),
                "file candidate : aucun accès au propriétaire dormant depuis le cycle de vie")
    layout_ipc = {"fileforge_session::fileforge_layout_load", "fileforge_session::fileforge_layout_save", "fileforge_session::fileforge_layout_clear"}
    require({name for name in registered if name.startswith("fileforge_session::")} == layout_ipc,
            "session FileForge : les trois IPC de disposition restent seuls autorisés")
    # Only the reviewed, dormant bridge can refer to the native resume owner.
    # Preserve the three layout-only IPC and prohibit all other access.
    resume_ipc = {
        "fileforge_resume::fileforge_resume_save": "app:AppHandle,state:State<'_,NativeFileForgeState>,request:ResumeSaveRequest",
        "fileforge_resume::fileforge_resume_choose": "app:AppHandle,state:State<'_,NativeFileForgeState>",
    }
    require({name for name in registered if name.startswith("fileforge_resume::")} == set(resume_ipc),
            "session FileForge candidate : surface IPC exacte")
    for name, expected in resume_ipc.items():
        actual = re.sub(r"\s+", "", commands[name]).rstrip(",")
        require(actual == expected, f"signature IPC reprise imprévue : {name}")
    resume_path = command_root / "fileforge_resume.rs"
    resume_bridge = resume_path.read_text(encoding="utf-8")
    require("const RESUME_RUNTIME_ALLOWED: bool = false;" in resume_bridge,
            "reprise candidate : activation interdite sans recette native")
    require(re.search(r"fn require_runtime\(\).*?\{\s*if !RESUME_RUNTIME_ALLOWED\s*\{\s*return Err\(", resume_bridge, re.S),
            "reprise candidate : refus explicite par défaut")
    for command in ("fileforge_resume_save", "fileforge_resume_choose"):
        require(re.search(r"pub async fn " + command + r"\(.*?\)\s*->.*?\{\s*require_runtime\(\)\?;", resume_bridge, re.S),
                "reprise candidate : refus avant toute consultation, dialogue et écriture")
    require(resume_bridge.count(".blocking_pick_folder()") == 1
            and resume_bridge.count(".blocking_show()") == 2
            and ".set_can_create_directories(false)" in resume_bridge,
            "reprise candidate : dialogue de confirmation et choix natif dédiés")
    require("resume_with_confirmation(" in resume_bridge and "state.save_workspace_session(" in resume_bridge,
            "reprise candidate : seul propriétaire natif autorisé")
    require(not re.search(r"\b(?:path|approved|confirmed|fingerprint|revision)\s*:", resume_bridge),
            "reprise candidate : ni chemin, consentement, ni témoin libre dans IPC")
    api = (ROOT / "src/stitch/fileForgeResumeApi.ts").read_text(encoding="utf-8")
    native_api = (ROOT / "src/stitch/fileForgeNativeApi.ts").read_text(encoding="utf-8")
    require("NATIVE_RESUME_CANDIDATE=false" in api
            and "...(NATIVE_RESUME_CANDIDATE?{resume:fileForgeResumeApi}:{})" in native_api,
            "reprise candidate : aucun adapter actif ni IPC spontané par défaut")
    resume_symbols = ("ResumeStore", "save_resume_session", "finish_resume", "restore_selected", "fileforge-session.sqlite3",
                      "NativeResumePreview", "NativeResumeSelectionPermit", "begin_resume_selection",
                      "preview_workspace_session", "save_workspace_session", "clear_workspace_session",
                      "resume_with_confirmation")
    for path in (ROOT / "src-tauri/src").rglob("*.rs"):
        if path != resume_path:
            require(not any(symbol in path.read_text(encoding="utf-8") for symbol in resume_symbols),
                    f"session FileForge candidate : accès Tauri hors pont dédié ({path.relative_to(ROOT)})")
    for path in (ROOT / "src").rglob("*.ts*"):
        require(not any(symbol in path.read_text(encoding="utf-8") for symbol in resume_symbols),
                f"session FileForge candidate : accès renderer à l’owner natif interdit ({path.relative_to(ROOT)})")
    scheduled = (command_root / "scheduled_backup.rs").read_text(encoding="utf-8")
    require("const SCHEDULED_BACKUP_RUNTIME_ALLOWED: bool = false;" in scheduled,
            "sauvegarde planifiée candidate : activation interdite sans revue")
    require(not any(name.startswith("scheduled_backup::") for name in registered),
            "sauvegarde planifiée candidate : aucun handler IPC")
    require("#[tauri::command]" not in scheduled,
            "sauvegarde planifiée candidate : aucun accès IPC")
    module = (command_root / "mod.rs").read_text(encoding="utf-8")
    require(cfg + "\npub mod homecloud;" in module, "module HomeCloud doit rester Windows feature-on")
    require(cfg + "\n    let builder =" in handler, "état HomeCloud doit rester Windows feature-on")
    services = (ROOT / "src-tauri/src/services/mod.rs").read_text(encoding="utf-8")
    require(cfg + "\npub(crate) mod homecloud_host;" in services,
            "dispatcher HomeCloud doit rester Windows feature-on")
    manifest = tomllib.loads((ROOT / "src-tauri/Cargo.toml").read_text(encoding="utf-8"))
    require(manifest["features"].get("default") == [], "feature HomeCloud OFF par défaut")
    require(manifest["features"].get("homecloud-native") ==
            ["dep:diskforge-homecloud", "dep:tokio", "dep:windows-sys", "dep:zeroize"],
            "feature HomeCloud doit sélectionner exactement les dépendances natives revues")
    host_module = (ROOT / "src-tauri/src/services/homecloud_host.rs").read_text(encoding="utf-8")
    require("const HOST_RUNTIME_ALLOWED: bool = false;" in host_module,
            "dispatcher candidat compile/test seulement : activation interdite sans revue")
    hc = manifest["target"]["cfg(windows)"]["dependencies"]["diskforge-homecloud"]
    require(hc.get("optional") is True and hc.get("default-features") is False
            and hc.get("features") == ["desktop-host-candidate"]
            and "diskforge-homecloud" not in manifest["dependencies"],
            "HomeCloud doit rester dépendance cliente Windows optionnelle")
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
