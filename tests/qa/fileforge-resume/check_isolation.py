"""Fail-closed structural checks for the disposable FileForge QA binary."""
from pathlib import Path
import json
import re
import tomllib

ROOT = Path(__file__).resolve().parents[3]
QA = ROOT / "tests/qa/fileforge-resume"
TAURI = ROOT / "src-tauri"
APP_ID = "com.diskforge.qa.fileforge.resume"


def source(path):
    return path.read_text(encoding="utf-8")


def require(ok, label):
    if not ok:
        raise AssertionError(label)


prod = json.loads(source(TAURI / "tauri.conf.json"))
conf = json.loads(source(TAURI / "qa-fileforge-resume/tauri.conf.json"))
require(prod["identifier"] == "com.diskforge.app", "production identifier changed")
require(conf["identifier"] == APP_ID and conf["bundle"]["active"] is False,
        "QA identifier/bundle incorrect")
require(conf["app"]["windows"] == [], "QA must validate profile before creating WebView")
require(conf["app"]["security"]["csp"] == prod["app"]["security"]["csp"],
        "QA CSP must match the product's local-only CSP")
require(conf["build"] == {"frontendDist": "../../dist-fileforge-resume-qa"},
        "QA assets must be separate, no dev server")
require("appDirectoriesOverride" not in conf["app"], "QA must verify normal app directory resolution")
manifest = tomllib.loads(source(TAURI / "Cargo.toml"))
require(manifest["package"]["default-run"] == "diskforge", "product binary default changed")
require(manifest["features"]["default"] == [], "QA must not be a default feature")
require(manifest["features"]["fileforge-resume-qa"] == ["tauri/custom-protocol"],
        "QA feature must embed assets without new dependencies")
require({"name": "fileforge-resume-qa",
         "path": "../tests/qa/fileforge-resume/native.rs",
         "required-features": ["fileforge-resume-qa"]} in manifest["bin"],
        "QA target must be separate and opt-in")
product = source(TAURI / "src/lib.rs")
require("qa_resume_" not in product and "fileforge-resume-qa" not in product,
        "QA executable must not be registered by product")
bridge = source(TAURI / "src/commands/fileforge_resume.rs")
require("const RESUME_RUNTIME_ALLOWED: bool = false;" in bridge,
        "prod native gate must remain false")
for cmd in ("fileforge_resume_save", "fileforge_resume_choose"):
    require(re.search(r"pub async fn " + cmd + r"\(.*?\)\s*->.*?\{\s*require_runtime\(\)\?;",
                      bridge, re.S), "prod gate must precede all work")
require("NATIVE_RESUME_CANDIDATE=false" in source(ROOT / "src/stitch/fileForgeResumeApi.ts"),
        "prod renderer gate must remain false")
native = source(QA / "native.rs").split("#[cfg(test)]", 1)[0]
require(APP_ID in native and 'app.config().identifier != QA_ID' in native
        and native.index('context.config().identifier != QA_ID') < native.index('tauri::Builder::default()')
        and 'context.config().build.dev_url.is_some()' in native and 'context.config().bundle.active' in native,
        "native scope must verify application identity before builder startup")
require('actual.as_os_str() != base.join(QA_ID).as_os_str()' in native,
        "native scope must match Tauri LocalAppData exactly")
require('.data_directory(webview)' in native and 'actual.join("webview")' in native
        and 'actual.join("database")' in native, "WebView and SQLite directories must be distinct")
require('actual.join("fixtures")' in native and 'ordinary_directory(directory)?' in native,
        "fixture and profile directories must be pre-existing regular directories")
require('info.file_attributes() & REPARSE != 0' in native, "native reparse rejection absent")
require(re.search(r"fn selection\([^)]*\).*?\{\s*if !self\.allowed_name\(&selected\)\s*\{.*?\}\s*ordinary_directory\(&selected\)\?;", native, re.S),
        "native lexical allowlist must precede filesystem observation")
require('self.fixtures.join("selected").as_os_str()' in native
        and 'self.fixtures.join("wrong").as_os_str()' in native,
        "only two declared fixtures are allowed")
require('--qa-fixture-v1' in native and 'args.next().is_some()' in native,
        "native launcher must have exactly the explicit QA flag")
require('shared_resume::save_selected_session(' in native
        and 'shared_resume::resume_selected_session(' in native
        and 'shared_resume::pick_resume_folder(' in native,
        "QA must use shared dialog/owner pipeline")
require(not re.search(r"::(?:Command|OpenOptions|TcpStream|TcpListener)\b|fs::(?:write|read_dir|read|remove|create_dir)|\.canonicalize\(", native),
        "QA host must not spawn commands/network or directly read/write fixtures")
handlers = re.search(r"tauri::generate_handler!\[(.*?)\]", native, re.S)
require(handlers is not None, "QA handler missing")
names = {name.strip() for name in handlers.group(1).split(",") if name.strip()}
expected = {
    "qa_choose", "qa_resume_save", "qa_resume_choose", "qa_list",
    "qa_inspect", "qa_breadcrumb", "qa_close", "qa_evidence",
}
require(names == expected and native.count("#[tauri::command]") == 8,
        "QA IPC exact allowlist")
for cmd, params in re.findall(r"#\[tauri::command\]\s*(?:async\s+)?fn\s+(\w+)\((.*?)\)\s*->", native, re.S):
    require(cmd in expected and not re.search(r"\b(?:path|source|destination|command|shell|url|origin|approved)\s*:", params),
            "QA IPC must not accept user-supplied path, origin or consent")
capabilities = list((TAURI / "capabilities").glob("*.json"))
require(all(not json.loads(source(path)).get("permissions") for path in capabilities),
        "QA must not add dialog plugin or filesystem permissions")
renderer = source(QA / "web/qaApi.ts")
require(set(re.findall(r'(?:call|invoke<unknown>)\("(qa_\w+)"', renderer)) == expected,
        "QA renderer exact transport")
require("bindFileForgeResumeApi" in renderer and "if(origin!==null)throw" in renderer,
        "QA must use typed parser and refuse analysis origins")
main = source(QA / "web/main.tsx")
require("NativeFileForge" in main and "useFileForge(qaApi)" in main and "useEffect" not in main,
        "QA renderer must use real component and explicit-only calls")
print("FileForge QA isolation: structural checks passed; no GUI was launched.")
