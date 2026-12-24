"""Limited token/config checks, not security approval."""
import json,re,subprocess,sys,hashlib
SHA="f424cd0b5a395766dba501d3bb0d720cf375f66a"
PATHS=("src/stitch/moduleRegistry.ts","src/stitch/Explorateur.tsx","src-tauri/src/lib.rs","src-tauri/capabilities/default.json","crates/diskforge-native/src/fileforge.rs")
if __name__=="__main__":
 if len(sys.argv) not in (2,3):raise SystemExit("usage: python static-boundary-audit.py READ_ONLY_REPO [EXACT_SHA]")
 if len(sys.argv)==3:
  candidate=sys.argv[2]
  if len(candidate)!=40 or any(c not in "0123456789abcdef" for c in candidate):raise SystemExit("expected exact lowercase Git SHA")
  SHA=candidate
 def git(*args):return subprocess.check_output(["git","-C",sys.argv[1],*args])
 assert git("rev-parse",SHA).decode().strip()==SHA
 files=[git("show",f"{SHA}:{p}") for p in PATHS];registry,explorer,ipc,cap,raw=[x.decode()for x in files];prod=raw.split("#[cfg(test)]",1)[0]
 c={"fileforge_and_trash_off":bool(re.search(r"fileforge:\s*false\b",registry)) and bool(re.search(r"native_trash:\s*false\b",registry)),"fixture_mount_gated":"FEATURE_FLAGS.fileforge && MODULES.fileforge.available" in explorer,"no_fileforge_ipc_registered":"fileforge" not in ipc.lower(),"no_capability_permissions":json.loads(cap).get("permissions")==[],"read_only_module_no_obvious_mutator":not any(t in prod for t in (".remove_file(", ".remove_dir(", ".rename(", ".write_all(", "std::fs::remove", "std::fs::rename", "std::process::Command", "ShellExecute", "IFileOperation")),"nofollow_local_policy_visible":all(t in prod for t in ("open_dir_nofollow","open_selected_root","validate_local_folder","conservative_subfolder_syntax","require_ntfs"))}
 print(json.dumps({"source_sha":SHA,"scope":"limited static historical/preparatory commit","checks":c,"files_sha256":{p:hashlib.sha256(v).hexdigest()for p,v in zip(PATHS,files)},"security_approval":False,"limitation":"Not exhaustive exploit analysis, OS/ACL/TOCTOU test or validation of future S13/S14."},indent=2))
 if not all(c.values()):raise SystemExit(1)
