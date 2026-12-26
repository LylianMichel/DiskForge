//! Test-only executable. Not a product route, bundle or installer.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(windows))]
compile_error!("FileForge resume graphical QA is Windows-only.");

#[path = "../../../src-tauri/src/commands/fileforge_resume.rs"]
mod shared_resume;

use diskforge_native::{
    NativeScanState,
    fileforge_live::{
        Breadcrumb, CataloguePage, EntryMetadata, EntryReference, LiveResumedSession,
        LiveSelection, NativeFileForgeState, PageRequest,
    },
};
use serde::Serialize;
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

const QA_ID: &str = "com.diskforge.qa.fileforge.resume";
const REFUSED: &str = "Périmètre FileForge QA refusé. Utilisez uniquement la fixture préparée.";
const REPARSE: u32 = 0x400;

// No canonicalization or metadata calls until the selection has matched an
// exact, native-owned lexical allowlist. Reject aliases, NTFS junctions and
// every reparse point in the accepted fixture's ancestors before the owner
// performs its own handle/identity revalidation.
fn ordinary_directory(directory: &Path) -> Result<(), String> {
    if !directory.is_absolute() {
        return Err(REFUSED.into());
    }
    for ancestor in directory.ancestors() {
        let info = fs::symlink_metadata(ancestor).map_err(|_| REFUSED.to_owned())?;
        if !info.is_dir() || info.file_type().is_symlink() || info.file_attributes() & REPARSE != 0
        {
            return Err(REFUSED.into());
        }
    }
    Ok(())
}

#[derive(Clone)]
struct Profile {
    app: PathBuf,
    database: PathBuf,
    webview: PathBuf,
    fixtures: PathBuf,
}

impl Profile {
    fn new(base: &Path, actual: &Path, identifier: &str) -> Result<Self, String> {
        if identifier != QA_ID
            || !base.is_absolute()
            || actual.as_os_str() != base.join(QA_ID).as_os_str()
        {
            return Err(REFUSED.into());
        }
        let profile = Self {
            app: actual.to_owned(),
            database: actual.join("database"),
            webview: actual.join("webview"),
            fixtures: actual.join("fixtures"),
        };
        // All directories must be pre-provisioned. Startup never reads the
        // catalogue, session SQLite, or the selected fixture (which may be
        // absent during the refusal scenario).
        for directory in [
            &profile.app,
            &profile.app.join("qa-profile-v1"),
            &profile.database,
            &profile.webview,
            &profile.fixtures,
        ] {
            ordinary_directory(directory)?;
        }
        Ok(profile)
    }

    fn from_app(app: &AppHandle) -> Result<Self, String> {
        if !app.config().app.windows.is_empty() || app.config().identifier != QA_ID {
            return Err(REFUSED.into());
        }
        let base = app
            .path()
            .local_data_dir()
            .map_err(|_| REFUSED.to_owned())?;
        let actual = app
            .path()
            .app_local_data_dir()
            .map_err(|_| REFUSED.to_owned())?;
        Self::new(&base, &actual, &app.config().identifier)
    }

    fn allowed_name(&self, selected: &Path) -> bool {
        selected.as_os_str() == self.fixtures.join("selected").as_os_str()
            || selected.as_os_str() == self.fixtures.join("wrong").as_os_str()
    }

    fn selection(&self, selected: PathBuf) -> Result<PathBuf, String> {
        if !self.allowed_name(&selected) {
            return Err(REFUSED.into());
        }
        ordinary_directory(&selected)?;
        Ok(selected)
    }

    fn database(&self) -> Result<&Path, String> {
        ordinary_directory(&self.app.join("qa-profile-v1"))?;
        ordinary_directory(&self.database)?;
        Ok(&self.database)
    }

    fn picker(&self) -> Result<&Path, String> {
        ordinary_directory(&self.app.join("qa-profile-v1"))?;
        ordinary_directory(&self.fixtures)?;
        Ok(&self.fixtures)
    }
}

#[derive(Default)]
struct Metrics {
    choose: AtomicUsize,
    preview: AtomicUsize,
    summary: AtomicUsize,
    picker: AtomicUsize,
    refused_selection: AtomicUsize,
    save: AtomicUsize,
    save_confirmed: AtomicUsize,
    list: AtomicUsize,
    inspect: AtomicUsize,
    breadcrumb: AtomicUsize,
    close: AtomicUsize,
    committed: AtomicUsize,
    active_generation: Mutex<Option<String>>,
}

fn count(value: &AtomicUsize) {
    value.fetch_add(1, Ordering::SeqCst);
}

#[derive(Serialize)]
struct Evidence {
    process_id: u32,
    app_id: &'static str,
    scope_configured: bool,
    choose: usize,
    preview: usize,
    summary: usize,
    picker: usize,
    refused_selection: usize,
    save: usize,
    save_confirmed: usize,
    list: usize,
    inspect: usize,
    breadcrumb: usize,
    close: usize,
    committed: usize,
    active_generation: Option<String>,
}

impl Metrics {
    fn snapshot(&self) -> Result<Evidence, String> {
        let get = |value: &AtomicUsize| value.load(Ordering::SeqCst);
        Ok(Evidence {
            process_id: std::process::id(),
            app_id: QA_ID,
            scope_configured: true,
            choose: get(&self.choose),
            preview: get(&self.preview),
            summary: get(&self.summary),
            picker: get(&self.picker),
            refused_selection: get(&self.refused_selection),
            save: get(&self.save),
            save_confirmed: get(&self.save_confirmed),
            list: get(&self.list),
            inspect: get(&self.inspect),
            breadcrumb: get(&self.breadcrumb),
            close: get(&self.close),
            committed: get(&self.committed),
            active_generation: self
                .active_generation
                .lock()
                .map_err(|_| REFUSED.to_owned())?
                .clone(),
        })
    }

    fn publish(&self, root: &str) -> Result<(), String> {
        let mut active = self
            .active_generation
            .lock()
            .map_err(|_| REFUSED.to_owned())?;
        *active = Some(root.to_owned());
        count(&self.committed);
        Ok(())
    }

    fn closed(&self, root: &str) -> Result<(), String> {
        let mut active = self
            .active_generation
            .lock()
            .map_err(|_| REFUSED.to_owned())?;
        if active.as_deref() == Some(root) {
            *active = None;
        }
        Ok(())
    }
}

#[derive(Clone)]
struct QaState {
    profile: Profile,
    owner: NativeFileForgeState,
    metrics: Arc<Metrics>,
}

impl QaState {
    fn pick(&self, app: &AppHandle) -> Result<Option<PathBuf>, String> {
        let initial = self.profile.picker()?;
        count(&self.metrics.picker);
        let Some(selected) = shared_resume::pick_resume_folder(app, Some(initial))? else {
            return Ok(None);
        };
        match self.profile.selection(selected) {
            Ok(allowed) => Ok(Some(allowed)),
            Err(error) => {
                count(&self.metrics.refused_selection);
                Err(error)
            }
        }
    }
}

#[tauri::command]
async fn qa_choose(
    app: AppHandle,
    state: State<'_, QaState>,
) -> Result<Option<LiveSelection>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        count(&state.metrics.choose);
        let permit = state.owner.begin_selection()?;
        let Some(selected) = state.pick(&app)? else {
            return Ok(None);
        };
        // Fresh empty scan state satisfies the owner signature; no scan
        // commands, workers, report origins or scan data are registered.
        let result = permit.finish(&selected, None, &NativeScanState::default())?;
        state.metrics.publish(&result.root_id)?;
        Ok(Some(result))
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}

#[tauri::command]
async fn qa_resume_save(
    app: AppHandle,
    state: State<'_, QaState>,
    request: shared_resume::ResumeSaveRequest,
) -> Result<bool, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        count(&state.metrics.save);
        shared_resume::save_selected_session(
            &app,
            &state.owner,
            state.profile.database()?,
            request,
            || count(&state.metrics.save_confirmed),
        )
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}

#[tauri::command]
async fn qa_resume_choose(
    app: AppHandle,
    state: State<'_, QaState>,
) -> Result<Option<LiveResumedSession>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let directory = state.profile.database()?;
        count(&state.metrics.preview);
        let answer = shared_resume::resume_selected_session(
            &app,
            &state.owner,
            directory,
            || count(&state.metrics.summary),
            || state.pick(&app),
        )?;
        if let Some(result) = &answer {
            state.metrics.publish(&result.root_id)?;
        }
        Ok(answer)
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}

#[tauri::command]
async fn qa_list(state: State<'_, QaState>, request: PageRequest) -> Result<CataloguePage, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        count(&state.metrics.list);
        state.owner.list(request)
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}

#[tauri::command]
async fn qa_inspect(
    state: State<'_, QaState>,
    entry: EntryReference,
) -> Result<EntryMetadata, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        count(&state.metrics.inspect);
        state.owner.inspect(entry)
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}

#[tauri::command]
async fn qa_breadcrumb(
    state: State<'_, QaState>,
    root_id: String,
    parent: Option<EntryReference>,
) -> Result<Vec<Breadcrumb>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        count(&state.metrics.breadcrumb);
        state.owner.breadcrumb(root_id, parent)
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}

#[tauri::command]
async fn qa_close(state: State<'_, QaState>, root_id: String) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        count(&state.metrics.close);
        state.owner.close(root_id.clone())?;
        state.metrics.closed(&root_id)
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}

#[tauri::command]
fn qa_evidence(state: State<'_, QaState>) -> Result<Evidence, String> {
    state.metrics.snapshot()
}

// Verify the embedded configuration before Tauri initializes any app
// directories or windows. Never trust a renamed product executable.
fn fixture_context() -> Result<tauri::Context<tauri::Wry>, String> {
    let context = tauri::generate_context!("qa-fileforge-resume/tauri.conf.json");
    if context.config().identifier != QA_ID
        || !context.config().app.windows.is_empty()
        || context.config().build.dev_url.is_some()
        || context.config().bundle.active
    {
        return Err(REFUSED.into());
    }
    Ok(context)
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--qa-fixture-v1"))
        || args.next().is_some()
    {
        return Err(REFUSED.into());
    }
    let context = fixture_context()?;
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let profile = Profile::from_app(app.handle()).map_err(std::io::Error::other)?;
            let webview = profile.webview.clone();
            app.manage(QaState {
                profile,
                owner: NativeFileForgeState::default(),
                metrics: Arc::new(Metrics::default()),
            });
            WebviewWindowBuilder::new(app, "fileforge-qa", WebviewUrl::App("index.html".into()))
                .title("DiskForge FileForge — QA FICTIVE (pas le produit)")
                .inner_size(1150.0, 850.0)
                .data_directory(webview)
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            qa_choose,
            qa_resume_save,
            qa_resume_choose,
            qa_list,
            qa_inspect,
            qa_breadcrumb,
            qa_close,
            qa_evidence,
        ])
        .run(context)
        .map_err(|_| REFUSED.into())
}

fn main() {
    if run().is_err() {
        eprintln!("{REFUSED}");
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_context_is_qa_without_starting_window() {
        let context = fixture_context().unwrap();
        assert_eq!(context.config().identifier, QA_ID);
        assert!(context.config().app.windows.is_empty());
        assert!(context.config().build.dev_url.is_none());
        assert!(!context.config().bundle.active);
    }

    #[test]
    fn exact_fixture_allowlist_refuses_foreign_paths_before_io() {
        let app = PathBuf::from(r"C:\QA\com.diskforge.qa.fileforge.resume");
        let p = Profile {
            database: app.join("database"),
            webview: app.join("webview"),
            fixtures: app.join("fixtures"),
            app,
        };
        assert!(p.allowed_name(&p.fixtures.join("selected")));
        assert!(p.allowed_name(&p.fixtures.join("wrong")));
        for foreign in [
            p.app.join("database"),
            p.fixtures.join("selected").join("alpha"),
            p.fixtures.join("selected").join("..").join("wrong"),
            PathBuf::from(r"C:\Users\unknown\Documents"),
            PathBuf::from(r"\\server\share\selected"),
        ] {
            assert!(!p.allowed_name(&foreign));
            assert_eq!(p.selection(foreign).unwrap_err(), REFUSED);
        }
        assert!(Profile::new(&p.app, &p.app, "com.diskforge.app").is_err());
    }

    #[test]
    fn isolated_profile_requires_prepared_directories_and_does_not_read_session() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base =
            std::env::temp_dir().join(format!("df-fileforge-qa-{}-{nonce}", std::process::id()));
        fs::create_dir(&base).unwrap();
        struct Fixture(PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
        let _fixture = Fixture(base.clone());
        let app = base.join(QA_ID);
        fs::create_dir(&app).unwrap();
        // A preexisting arbitrary directory is insufficient.
        assert!(Profile::new(&base, &app, QA_ID).is_err());
        for name in ["qa-profile-v1", "database", "webview", "fixtures"] {
            fs::create_dir(app.join(name)).unwrap();
        }
        let profile = Profile::new(&base, &app, QA_ID).unwrap();
        assert_ne!(profile.database, profile.webview);
        assert!(
            fs::read_dir(profile.database().unwrap())
                .unwrap()
                .next()
                .is_none()
        );
        assert!(
            profile
                .selection(profile.fixtures.join("selected"))
                .is_err()
        );
        let selected = profile.fixtures.join("selected");
        fs::create_dir(&selected).unwrap();
        assert_eq!(profile.selection(selected.clone()).unwrap(), selected);
        assert!(
            fs::read_dir(profile.database().unwrap())
                .unwrap()
                .next()
                .is_none()
        );
    }

    #[test]
    fn new_process_state_reports_no_catalogue_or_session_activity() {
        let state = Metrics::default();
        let initial = state.snapshot().unwrap();
        assert_eq!(initial.committed, 0);
        assert_eq!(
            initial.choose + initial.preview + initial.save + initial.list,
            0
        );
        assert_eq!(
            initial.summary + initial.picker + initial.inspect + initial.breadcrumb,
            0
        );
        assert!(initial.active_generation.is_none());
        state.publish("root-1").unwrap();
        assert_eq!(
            state.snapshot().unwrap().active_generation.as_deref(),
            Some("root-1")
        );
        state.closed("root-1").unwrap();
        assert!(state.snapshot().unwrap().active_generation.is_none());
    }
}
