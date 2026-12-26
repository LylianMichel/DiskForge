"""Structural barriers for the separate hosted fixture-controls executable."""
from pathlib import Path
import json
import re
import tomllib

ROOT = Path(__file__).resolve().parents[3]
QA = ROOT / "tests/qa/fileforge-resume-controls"
TAURI = ROOT / "src-tauri"
APP_ID = "com.diskforge.qa.fileforge.resume.controls"


def source(path):
    return path.read_text(encoding="utf-8-sig")


def require(ok, label):
    if not ok:
        raise AssertionError(label)


prod = json.loads(source(TAURI / "tauri.conf.json"))
conf = json.loads(source(TAURI / "qa-fileforge-resume-controls/tauri.conf.json"))
require(prod["identifier"] == "com.diskforge.app" and conf["identifier"] == APP_ID,
        "distinct product and QA identifiers required")
require(not conf["bundle"]["active"] and conf["app"]["windows"] == []
        and conf["build"] == {"frontendDist": "../../dist-fileforge-resume-controls-qa"},
        "separate assets, no bundle/dev server/automatic window")
require(conf["app"]["security"]["csp"] == prod["app"]["security"]["csp"],
        "CSP must remain local-only")
cargo = tomllib.loads(source(TAURI / "Cargo.toml"))
require(cargo["package"]["default-run"] == "diskforge" and cargo["features"]["default"] == [],
        "product defaults remain unchanged")
require({"name": "fileforge-resume-qa-controls",
         "path": "../tests/qa/fileforge-resume-controls/native.rs",
         "required-features": ["fileforge-resume-qa-controls"]} in cargo["bin"]
        and cargo["features"]["fileforge-resume-qa-controls"] == ["tauri/custom-protocol"],
        "separate opt-in QA executable only")
require("qa_controls_" not in source(TAURI / "src/lib.rs"), "no QA handlers in product")
require("const RESUME_RUNTIME_ALLOWED: bool = false;" in source(TAURI / "src/commands/fileforge_resume.rs")
        and "NATIVE_RESUME_CANDIDATE=false" in source(ROOT / "src/stitch/fileForgeResumeApi.ts"),
        "both production gates stay false")
native = source(QA / "native.rs").split("#[cfg(test)]", 1)[0]
require(APP_ID in native and 'actual.as_os_str() != base.join(QA_ID).as_os_str()' in native
        and 'actual.join("database")' in native and 'actual.join("webview")' in native
        and '.data_directory(webview)' in native and 'info.file_attributes() & REPARSE != 0' in native,
        "separate profile + data folder and fail-closed reparse checks")
require('context.config().identifier != QA_ID' in native and 'context.config().app.windows.is_empty()' in native
        and 'context.config().build.dev_url.is_some()' in native and 'context.config().bundle.active' in native
        and native.index('let context = fixture_context()?;') < native.index("tauri::Builder::default()"),
        "verify actual context before startup")
require('hosted_scope()' in native and '--qa-controls-v1' in native
        and '("RUNNER_ENVIRONMENT", "github-hosted")' in native and '("DFU_FILEFORGE_QA_CONTROLS", "hosted-controls-v1")' in native,
        "hosted-runner-only executable")
require(re.search(r'enum FixedRoot\s*\{\s*Selected,\s*Wrong,\s*\}', native)
        and 'fn selection(&self, fixture: FixedRoot)' in native
        and 'FixedRoot::Selected => "selected"' in native and 'FixedRoot::Wrong => "wrong"' in native,
        "closed fixture enum is the entire selection space")
require("Resume(NativeResumePreview)" in native and "STAGE_TTL" in native
        and "pending.take()" in native and "p.id == id" in native
        and "begin_resume_selection(&preview)" in native and "permit.finish_resume(&selected)" in native
        and "preview_workspace_session(" in native and "save_workspace_session(" in native,
        "explicit staged one-use QA controls call real backend owner")
require(not re.search(r"tauri_plugin_dialog|DialogExt|pick_resume_folder|blocking_pick_folder|blocking_show|::(?:Command|OpenOptions|TcpStream|TcpListener)\b|fs::(?:write|read_dir|read|remove|create_dir)|\.canonicalize\(", native),
        "no OS picker, plugin, command, network or direct filesystem effect")
handler = re.search(r"tauri::generate_handler!\[(.*?)\]", native, re.S)
require(handler is not None, "QA-only handler list required")
names = {name.strip() for name in handler.group(1).split(",") if name.strip()}
expected = {
    "qa_controls_choose_stage", "qa_controls_choose_confirm", "qa_controls_save_stage",
    "qa_controls_save_confirm", "qa_controls_resume_stage", "qa_controls_resume_confirm",
    "qa_controls_cancel", "qa_controls_list", "qa_controls_inspect",
    "qa_controls_breadcrumb", "qa_controls_close", "qa_controls_evidence",
}
require(names == expected and native.count("#[tauri::command]") == len(expected), "exact QA IPC")
for cmd, params in re.findall(r"#\[tauri::command\]\s*(?:async\s+)?fn\s+(\w+)\((.*?)\)\s*->", native, re.S):
    require(cmd in expected and not re.search(r"\b(?:path|source|destination|command|shell|url|origin|approved)\s*:", params),
            "no path or free approval in QA IPC")
    if cmd in {"qa_controls_choose_confirm", "qa_controls_resume_confirm"}:
        require("fixture: FixedRoot" in params and "stage_id: String" in params, "only exact stage/enum")
require(all(not json.loads(source(path)).get("permissions") for path in (TAURI / "capabilities").glob("*.json")),
        "no additional capabilities")
renderer = source(QA / "web/controlsApi.ts")
require(set(re.findall(r'(?:call|invoke<unknown>)\("(qa_controls_\w+)"', renderer)) == expected,
        "QA renderer exact transport only")
require("bindFileForgeResumeApi" in renderer and "if(origin!==null)throw" in renderer
        and "answer===\"selected\"||answer===\"wrong\"" in renderer,
        "shared parser, fixed fixture response, no origin")
main = source(QA / "web/main.tsx")
require("NativeFileForge" in main and "useFileForge(api)" in main and "useEffect" not in main
        and "Confirmation QA explicite" in main,
        "actual UI with explicit control, no startup effect")
recipe = source(QA / "Hosted-Controls-Recipe.ps1")
require("os_picker='NOT_RUN'" in recipe and "native_confirmation_dialog='NOT_RUN'" in recipe
        and "physical_vhd_usb='NOT_RUN'" in recipe and "UIAutomation" in recipe
        and not re.search(r"SendKeys|BM_CLICK|remote-debugging|WebDriver|DevTools|\.SendMessage", recipe),
        "recipe must not claim OS picker or use injection")
print("Fixed FileForge QA controls isolation checks passed (no GUI yet).")
