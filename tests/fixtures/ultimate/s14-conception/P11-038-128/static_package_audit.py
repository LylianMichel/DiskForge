"""Read-only static config check of an exact Git object; no installation."""
import hashlib,json,subprocess,sys,tomllib
SHA="f424cd0b5a395766dba501d3bb0d720cf375f66a"
PATHS=("src-tauri/tauri.conf.json","src-tauri/tauri-installer.conf.json","src-tauri/capabilities/default.json","src-tauri/Cargo.toml",".github/workflows/package-windows.yml")
FORBIDDEN={"fileassociations","fileassociation","deeplinkprotocols","protocols","installerhooks","template","customnsis","shellreplacement"}
def forbidden_keys(obj):
 if isinstance(obj,dict):return [k for k in obj if k.lower() in FORBIDDEN]+[x for v in obj.values() for x in forbidden_keys(v)]
 if isinstance(obj,list):return [x for v in obj for x in forbidden_keys(v)]
 return []
def config_check(main,installer,cap,manifest,workflow,tracked_files):
 nsis=installer.get("bundle",{}).get("windows",{}).get("nsis",{})
 return {"same_product_id":main.get("identifier")=="com.diskforge.app" and main.get("productName")=="DiskForge","single_nsis_current_user": installer.get("bundle",{}).get("targets")==["nsis"] and nsis.get("installMode")=="currentUser","no_visible_association_or_custom_hook_keys":not(forbidden_keys(main)+forbidden_keys(installer)),"no_custom_nsis_scripts_tracked":not any(p.lower().endswith((".nsi",".nsh")) for p in tracked_files),"no_capability_permissions":cap.get("permissions")==[],"no_shell_opener_fs_plugin_declared":not any(k in manifest.get("dependencies",{}) for k in ("tauri-plugin-shell","tauri-plugin-opener","tauri-plugin-fs","tauri-plugin-deep-link")),"windows_targets_and_same_packaging":all(k in workflow for k in ("x86_64-pc-windows-msvc","aarch64-pc-windows-msvc","--config src-tauri/tauri-installer.conf.json --bundles nsis"))}
if __name__=="__main__":
 if len(sys.argv) not in (2,3):raise SystemExit("usage: python static_package_audit.py READ_ONLY_REPO [EXACT_SHA]")
 if len(sys.argv)==3:
  candidate=sys.argv[2]
  if len(candidate)!=40 or any(c not in "0123456789abcdef" for c in candidate):raise SystemExit("expected exact lowercase Git SHA")
  SHA=candidate
 def git(*args):return subprocess.check_output(["git","-C",sys.argv[1],*args])
 assert git("rev-parse",SHA).decode().strip()==SHA
 files={p:git("show",f"{SHA}:{p}") for p in PATHS}
 checks=config_check(json.loads(files[PATHS[0]]),json.loads(files[PATHS[1]]),json.loads(files[PATHS[2]]),tomllib.loads(files[PATHS[3]].decode()),files[PATHS[4]].decode(),git("ls-tree","-r","--name-only",SHA).decode().splitlines())
 print(json.dumps({"source_sha":SHA,"scope":"static-config-only","checks":checks,"files_sha256":{p:hashlib.sha256(v).hexdigest() for p,v in files.items()},"runtime_associations_verified":False,"installation_executed":False,"limitation":"No generated NSIS script, registry, Explorer default or actual installed machine verified; not release approval."},indent=2))
 if not all(checks.values()):raise SystemExit(1)
