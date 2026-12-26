//! Separate fixture-controls-only executable. It never uses or registers
//! the dormant product resume IPC or any OS folder/dialog selector.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(windows))]
compile_error!("FileForge fixed-controls QA is Windows-only.");

use diskforge_native::{
    NativeScanState,
    fileforge_live::{
        Breadcrumb, CataloguePage, EntryMetadata, EntryReference, LiveResumedSession,
        LiveSelection, NativeFileForgeState, NativeResumePreview, PageRequest,
    },
    fileforge_session::{
        SessionLayout,
        resume::{PaneSession, ResumeStore},
    },
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

const QA_ID: &str = "com.diskforge.qa.fileforge.resume.controls";
const REFUSED: &str = "Commande ou fixture QA refusée.";
const REPARSE: u32 = 0x400;
const STAGE_TTL: Duration = Duration::from_secs(120);

// A renderer can choose an enum variant only, never a path, root authority,
// arbitrary directory, digest, persisted reference or approval boolean.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FixedRoot {
    Selected,
    Wrong,
}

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

    // No OS picker and no caller path. A closed two-variant enum is the
    // entire selection space of this isolated QA executable.
    fn selection(&self, fixture: FixedRoot) -> Result<PathBuf, String> {
        ordinary_directory(&self.app.join("qa-profile-v1"))?;
        let selected = self.fixtures.join(match fixture {
            FixedRoot::Selected => "selected",
            FixedRoot::Wrong => "wrong",
        });
        ordinary_directory(&selected)?;
        Ok(selected)
    }

    fn database(&self) -> Result<&Path, String> {
        ordinary_directory(&self.app.join("qa-profile-v1"))?;
        ordinary_directory(&self.database)?;
        Ok(&self.database)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveRequest {
    root_id: String,
    layout: SessionLayout,
    tabs: Vec<PaneSession<EntryReference>>,
    #[serde(deserialize_with = "required_right")]
    right: Option<PaneSession<EntryReference>>,
}

fn required_right<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<PaneSession<EntryReference>>, D::Error> {
    Option::<PaneSession<EntryReference>>::deserialize(deserializer)
}
fn opaque_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
impl SaveRequest {
    fn summary(&self, current: Option<&str>) -> Result<Counts, String> {
        if current != Some(self.root_id.as_str())
            || self.layout.version != 1
            || self.layout.tabs.is_empty()
            || self.layout.tabs.len() > 8
            || self.layout.active >= self.layout.tabs.len()
            || self.tabs.len() != self.layout.tabs.len()
            || self.right.is_some() != self.layout.right_mode.is_some()
        {
            return Err(REFUSED.into());
        }
        let mut history = 0;
        let mut favorites = 0;
        for pane in self.tabs.iter().chain(self.right.iter()) {
            if pane.history.is_empty()
                || pane.history.len() > 64
                || pane.cursor >= pane.history.len()
                || pane.favorites.len() > 64
            {
                return Err(REFUSED.into());
            }
            for reference in pane.history.iter().flatten().chain(pane.favorites.iter()) {
                if reference.root_id != self.root_id || !opaque_id(&reference.id) {
                    return Err(REFUSED.into());
                }
            }
            history += pane.history.len();
            favorites += pane.favorites.len();
        }
        Ok(Counts {
            tabs: self.tabs.len(),
            history,
            favorites,
            right: self.right.is_some(),
        })
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Choose,
    Save,
    Resume,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
struct Counts {
    tabs: usize,
    history: usize,
    favorites: usize,
    right: bool,
}
#[derive(Clone, Serialize)]
struct StageView {
    id: String,
    action: Action,
    counts: Counts,
}
enum Operation {
    Choose,
    Save(SaveRequest),
    Resume(NativeResumePreview),
}
impl Operation {
    fn action(&self) -> Action {
        match self {
            Self::Choose => Action::Choose,
            Self::Save(_) => Action::Save,
            Self::Resume(_) => Action::Resume,
        }
    }
    fn discard(self, owner: &NativeFileForgeState) {
        if let Self::Resume(preview) = self {
            // Consume the one-use owner witness; dropping its permit cannot
            // open a catalogue or mutate the saved session.
            drop(owner.begin_resume_selection(&preview));
        }
    }
}
struct Pending {
    id: String,
    since: Instant,
    op: Operation,
}
#[derive(Clone, Default, Serialize)]
struct Counters {
    choose_stage: u32,
    choose_confirm: u32,
    save_stage: u32,
    save_confirm: u32,
    resume_stage: u32,
    resume_confirm: u32,
    cancelled: u32,
    rejected: u32,
    committed: u32,
    list: u32,
    inspect: u32,
    breadcrumb: u32,
    close: u32,
    active_generation: Option<String>,
    last_stage: Option<StageView>,
}
fn bump(value: &mut u32) {
    *value = value.saturating_add(1);
}
#[derive(Serialize)]
struct Evidence {
    process_id: u32,
    app_id: &'static str,
    scope_configured: bool,
    #[serde(flatten)]
    counters: Counters,
}
struct Core {
    epoch: String,
    seq: u32,
    pending: Option<Pending>,
    counters: Counters,
}
impl Core {
    fn new() -> Result<Self, String> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| REFUSED.to_owned())?
            .as_nanos();
        Ok(Self {
            epoch: format!("qa-{}-{stamp}", std::process::id()),
            seq: 0,
            pending: None,
            counters: Counters::default(),
        })
    }
    fn expire(&mut self, now: Instant, owner: &NativeFileForgeState) {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| now.duration_since(p.since) >= STAGE_TTL)
        {
            if let Some(pending) = self.pending.take() {
                pending.op.discard(owner);
                bump(&mut self.counters.cancelled);
            }
        }
    }
    fn require_idle(&mut self, owner: &NativeFileForgeState) -> Result<(), String> {
        self.expire(Instant::now(), owner);
        if self.pending.is_some() {
            return Err(REFUSED.into());
        }
        Ok(())
    }
    fn stage(
        &mut self,
        owner: &NativeFileForgeState,
        op: Operation,
        counts: Counts,
    ) -> Result<StageView, String> {
        self.require_idle(owner)?;
        self.seq = self.seq.checked_add(1).ok_or(REFUSED)?;
        let view = StageView {
            id: format!("{}-{}", self.epoch, self.seq),
            action: op.action(),
            counts,
        };
        self.pending = Some(Pending {
            id: view.id.clone(),
            since: Instant::now(),
            op,
        });
        self.counters.last_stage = Some(view.clone());
        Ok(view)
    }
    fn take(
        &mut self,
        owner: &NativeFileForgeState,
        id: &str,
        action: Option<Action>,
    ) -> Result<Operation, String> {
        self.expire(Instant::now(), owner);
        if !self
            .pending
            .as_ref()
            .is_some_and(|p| p.id == id && action.is_none_or(|a| p.op.action() == a))
        {
            return Err(REFUSED.into());
        }
        Ok(self.pending.take().ok_or(REFUSED)?.op)
    }
    fn publish(&mut self, root: &str) {
        self.counters.active_generation = Some(root.to_owned());
        bump(&mut self.counters.committed);
    }
}
#[derive(Clone)]
struct QaState {
    profile: Profile,
    owner: NativeFileForgeState,
    core: Arc<Mutex<Core>>,
}

impl QaState {
    fn new(profile: Profile) -> Result<Self, String> {
        Ok(Self {
            profile,
            owner: NativeFileForgeState::default(),
            core: Arc::new(Mutex::new(Core::new()?)),
        })
    }
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Core>, String> {
        self.core.lock().map_err(|_| REFUSED.into())
    }
    fn choose_stage(&self) -> Result<StageView, String> {
        let mut core = self.lock()?;
        if core.counters.active_generation.is_some() {
            return Err(REFUSED.into());
        }
        let stage = core.stage(&self.owner, Operation::Choose, Counts::default())?;
        bump(&mut core.counters.choose_stage);
        Ok(stage)
    }
    fn choose_confirm(&self, id: &str, fixture: FixedRoot) -> Result<LiveSelection, String> {
        let mut core = self.lock()?;
        let Operation::Choose = core.take(&self.owner, id, Some(Action::Choose))? else {
            return Err(REFUSED.into());
        };
        bump(&mut core.counters.choose_confirm);
        let result = (|| {
            let selected = self.profile.selection(fixture)?;
            let permit = self.owner.begin_selection()?;
            permit.finish(&selected, None, &NativeScanState::default())
        })();
        match result {
            Ok(selection) => {
                core.publish(&selection.root_id);
                Ok(selection)
            }
            Err(error) => {
                bump(&mut core.counters.rejected);
                Err(error)
            }
        }
    }
    fn save_stage(&self, request: SaveRequest) -> Result<StageView, String> {
        let mut core = self.lock()?;
        let counts = request.summary(core.counters.active_generation.as_deref())?;
        let stage = core.stage(&self.owner, Operation::Save(request), counts)?;
        bump(&mut core.counters.save_stage);
        Ok(stage)
    }
    fn save_confirm(&self, id: &str) -> Result<bool, String> {
        let mut core = self.lock()?;
        let Operation::Save(request) = core.take(&self.owner, id, Some(Action::Save))? else {
            return Err(REFUSED.into());
        };
        bump(&mut core.counters.save_confirm);
        request.summary(core.counters.active_generation.as_deref())?;
        let result = self.owner.save_workspace_session(
            &ResumeStore::default(),
            self.profile.database()?,
            &request.root_id,
            request.layout,
            &request.tabs,
            request.right,
        );
        match result {
            Ok(()) => Ok(true),
            Err(error) => {
                bump(&mut core.counters.rejected);
                Err(error)
            }
        }
    }
    fn resume_stage(&self) -> Result<Option<StageView>, String> {
        let mut core = self.lock()?;
        core.require_idle(&self.owner)?;
        if core.counters.active_generation.is_some() {
            return Err(REFUSED.into());
        }
        bump(&mut core.counters.resume_stage);
        let Some(preview) = self
            .owner
            .preview_workspace_session(&ResumeStore::default(), self.profile.database()?)?
        else {
            return Ok(None);
        };
        let summary = preview.summary();
        let counts = Counts {
            tabs: summary.layout.tabs.len(),
            history: summary.history_entries.iter().sum(),
            favorites: summary.favorite_entries.iter().sum(),
            right: summary.layout.right_mode.is_some(),
        };
        core.stage(&self.owner, Operation::Resume(preview), counts)
            .map(Some)
    }
    fn resume_confirm(&self, id: &str, fixture: FixedRoot) -> Result<LiveResumedSession, String> {
        let mut core = self.lock()?;
        let Operation::Resume(preview) = core.take(&self.owner, id, Some(Action::Resume))? else {
            return Err(REFUSED.into());
        };
        bump(&mut core.counters.resume_confirm);
        let result = (|| {
            // Consume the backend witness before validating a freshly chosen
            // *fixed* fixture. Any error drops the permit, never publishes.
            let permit = self.owner.begin_resume_selection(&preview)?;
            let selected = self.profile.selection(fixture)?;
            permit.finish_resume(&selected)
        })();
        match result {
            Ok(session) => {
                core.publish(&session.root_id);
                Ok(session)
            }
            Err(error) => {
                bump(&mut core.counters.rejected);
                Err(error)
            }
        }
    }
    fn cancel(&self, id: &str) -> Result<(), String> {
        let mut core = self.lock()?;
        core.take(&self.owner, id, None)?.discard(&self.owner);
        bump(&mut core.counters.cancelled);
        Ok(())
    }
    fn close(&self, root_id: &str) -> Result<(), String> {
        let mut core = self.lock()?;
        core.require_idle(&self.owner)?;
        self.owner.close(root_id.to_owned())?;
        if core.counters.active_generation.as_deref() == Some(root_id) {
            core.counters.active_generation = None;
        }
        bump(&mut core.counters.close);
        Ok(())
    }
    fn evidence(&self) -> Result<Evidence, String> {
        Ok(Evidence {
            process_id: std::process::id(),
            app_id: QA_ID,
            scope_configured: true,
            counters: self.lock()?.counters.clone(),
        })
    }
}

#[tauri::command]
async fn qa_controls_choose_stage(state: State<'_, QaState>) -> Result<StageView, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.choose_stage())
        .await
        .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_choose_confirm(
    state: State<'_, QaState>,
    stage_id: String,
    fixture: FixedRoot,
) -> Result<LiveSelection, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.choose_confirm(&stage_id, fixture))
        .await
        .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_save_stage(
    state: State<'_, QaState>,
    request: SaveRequest,
) -> Result<StageView, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.save_stage(request))
        .await
        .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_save_confirm(
    state: State<'_, QaState>,
    stage_id: String,
) -> Result<bool, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.save_confirm(&stage_id))
        .await
        .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_resume_stage(state: State<'_, QaState>) -> Result<Option<StageView>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.resume_stage())
        .await
        .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_resume_confirm(
    state: State<'_, QaState>,
    stage_id: String,
    fixture: FixedRoot,
) -> Result<LiveResumedSession, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.resume_confirm(&stage_id, fixture))
        .await
        .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_cancel(state: State<'_, QaState>, stage_id: String) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.cancel(&stage_id))
        .await
        .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_list(
    state: State<'_, QaState>,
    request: PageRequest,
) -> Result<CataloguePage, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut core = state.lock()?;
        bump(&mut core.counters.list);
        state.owner.list(request)
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_inspect(
    state: State<'_, QaState>,
    entry: EntryReference,
) -> Result<EntryMetadata, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut core = state.lock()?;
        bump(&mut core.counters.inspect);
        state.owner.inspect(entry)
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_breadcrumb(
    state: State<'_, QaState>,
    root_id: String,
    parent: Option<EntryReference>,
) -> Result<Vec<Breadcrumb>, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut core = state.lock()?;
        bump(&mut core.counters.breadcrumb);
        state.owner.breadcrumb(root_id, parent)
    })
    .await
    .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
async fn qa_controls_close(state: State<'_, QaState>, root_id: String) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.close(&root_id))
        .await
        .map_err(|_| REFUSED.to_owned())?
}
#[tauri::command]
fn qa_controls_evidence(state: State<'_, QaState>) -> Result<Evidence, String> {
    state.evidence()
}

fn fixture_context() -> Result<tauri::Context<tauri::Wry>, String> {
    let context = tauri::generate_context!("qa-fileforge-resume-controls/tauri.conf.json");
    if context.config().identifier != QA_ID
        || !context.config().app.windows.is_empty()
        || context.config().build.dev_url.is_some()
        || context.config().bundle.active
    {
        return Err(REFUSED.into());
    }
    Ok(context)
}
fn hosted_scope() -> bool {
    [
        ("GITHUB_ACTIONS", "true"),
        ("RUNNER_ENVIRONMENT", "github-hosted"),
        ("RUNNER_OS", "Windows"),
        ("GITHUB_REPOSITORY", "LylianMichel/DiskForge"),
        ("GITHUB_REF", "refs/heads/test/P11-019-fileforge-resume-qa"),
        ("GITHUB_EVENT_NAME", "push"),
        ("DFU_FILEFORGE_QA_CONTROLS", "hosted-controls-v1"),
    ]
    .iter()
    .all(|(key, expected)| std::env::var(key).is_ok_and(|value| value == *expected))
}
fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--qa-controls-v1"))
        || args.next().is_some()
        || !hosted_scope()
    {
        return Err(REFUSED.into());
    }
    let context = fixture_context()?;
    tauri::Builder::default()
        .setup(|app| {
            let profile = Profile::from_app(app.handle()).map_err(std::io::Error::other)?;
            let webview = profile.webview.clone();
            app.manage(QaState::new(profile).map_err(std::io::Error::other)?);
            WebviewWindowBuilder::new(
                app,
                "fileforge-qa-controls",
                WebviewUrl::App("index.html".into()),
            )
            .title("DiskForge FileForge — QA CONTROLS (fixtures uniquement)")
            .inner_size(1150.0, 850.0)
            .data_directory(webview)
            .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            qa_controls_choose_stage,
            qa_controls_choose_confirm,
            qa_controls_save_stage,
            qa_controls_save_confirm,
            qa_controls_resume_stage,
            qa_controls_resume_confirm,
            qa_controls_cancel,
            qa_controls_list,
            qa_controls_inspect,
            qa_controls_breadcrumb,
            qa_controls_close,
            qa_controls_evidence,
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

// All tests use an exclusive synthetic temp directory. The GUI workflow
// separately exercises real WebView controls in the hosted QA profile.
#[cfg(test)]
mod tests {
    use super::*;
    use diskforge_native::fileforge_session::LayoutMode;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let base =
                std::env::temp_dir().join(format!("df-controls-{}-{stamp}", std::process::id()));
            fs::create_dir(&base).unwrap();
            let app = base.join(QA_ID);
            fs::create_dir(&app).unwrap();
            for name in [
                "qa-profile-v1",
                "database",
                "webview",
                "fixtures",
                "fixtures/selected",
                "fixtures/selected/alpha",
                "fixtures/wrong",
                "fixtures/wrong/alpha",
            ] {
                fs::create_dir(app.join(name)).unwrap();
            }
            for name in [
                "fixtures/selected/alpha/fixture.txt",
                "fixtures/wrong/alpha/fixture.txt",
            ] {
                fs::write(app.join(name), b"synthetic fixture").unwrap();
            }
            Self(base)
        }
        fn profile(&self) -> Profile {
            Profile::new(&self.0, &self.0.join(QA_ID), QA_ID).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn exact_embedded_identity_and_no_system_ui_launch() {
        let context = fixture_context().unwrap();
        assert_eq!(context.config().identifier, QA_ID);
        assert!(context.config().app.windows.is_empty());
        assert!(!context.config().bundle.active);
        assert!(context.config().build.dev_url.is_none());
    }

    #[test]
    fn fixed_root_enum_rejects_all_renderer_paths_and_objects() {
        for value in [
            serde_json::json!("C:/outside"),
            serde_json::json!("../selected"),
            serde_json::json!("third"),
            serde_json::json!({"selected":"C:/synthetic"}),
            serde_json::json!(true),
        ] {
            assert!(serde_json::from_value::<FixedRoot>(value).is_err());
        }
        let f = Fixture::new();
        let profile = f.profile();
        assert_eq!(
            profile.selection(FixedRoot::Selected).unwrap(),
            profile.fixtures.join("selected")
        );
        assert_eq!(
            profile.selection(FixedRoot::Wrong).unwrap(),
            profile.fixtures.join("wrong")
        );
        assert!(Profile::new(&f.0, &f.0.join(QA_ID), "com.diskforge.app").is_err());
    }

    #[test]
    fn stage_tokens_are_exact_one_use_and_expire_without_publication() {
        let f = Fixture::new();
        let state = QaState::new(f.profile()).unwrap();
        let staged = state.choose_stage().unwrap();
        assert!(state.choose_stage().is_err());
        assert!(
            state
                .choose_confirm("qa-other", FixedRoot::Selected)
                .is_err()
        );
        assert!(state.save_confirm(&staged.id).is_err());
        {
            let mut core = state.lock().unwrap();
            let expiry = core.pending.as_ref().unwrap().since + STAGE_TTL;
            core.expire(expiry, &state.owner);
        }
        assert!(
            state
                .choose_confirm(&staged.id, FixedRoot::Selected)
                .is_err()
        );
        assert!(
            state
                .evidence()
                .unwrap()
                .counters
                .active_generation
                .is_none()
        );
        let next = state.choose_stage().unwrap();
        assert_ne!(staged.id, next.id);
        state.cancel(&next.id).unwrap();
        assert!(state.cancel(&next.id).is_err());
        assert_eq!(state.evidence().unwrap().counters.committed, 0);
    }

    fn populated_request(state: &QaState, selected: &LiveSelection) -> SaveRequest {
        let page = state
            .owner
            .list(PageRequest {
                root_id: selected.root_id.clone(),
                parent: None,
                offset: 0,
                limit: 64,
            })
            .unwrap();
        let alpha = page
            .items
            .into_iter()
            .find(|item| item.display_path.ends_with("alpha"))
            .unwrap()
            .entry_ref;
        let pane = PaneSession {
            history: vec![None, Some(alpha.clone())],
            cursor: 1,
            favorites: vec![alpha],
        };
        let empty = PaneSession {
            history: vec![None],
            cursor: 0,
            favorites: vec![],
        };
        SaveRequest {
            root_id: selected.root_id.clone(),
            layout: SessionLayout {
                version: 1,
                tabs: vec![LayoutMode::List, LayoutMode::Grid],
                active: 0,
                right_mode: Some(LayoutMode::List),
            },
            tabs: vec![pane, empty.clone()],
            right: Some(empty),
        }
    }

    #[test]
    fn fixed_controls_owner_save_cancel_refuse_missing_wrong_and_restore_fresh() {
        let f = Fixture::new();
        let profile = f.profile();
        let db = profile.database.join("fileforge-session.sqlite3");
        let state = QaState::new(profile.clone()).unwrap();
        let choose = state.choose_stage().unwrap();
        let selected = state
            .choose_confirm(&choose.id, FixedRoot::Selected)
            .unwrap();
        assert!(
            state
                .choose_confirm(&choose.id, FixedRoot::Selected)
                .is_err()
        );
        let cancel = state
            .save_stage(populated_request(&state, &selected))
            .unwrap();
        state.cancel(&cancel.id).unwrap();
        assert!(!db.exists());
        let save = state
            .save_stage(populated_request(&state, &selected))
            .unwrap();
        assert_eq!(
            save.counts,
            Counts {
                tabs: 2,
                history: 4,
                favorites: 1,
                right: true
            }
        );
        assert!(state.save_confirm(&save.id).unwrap());
        assert!(state.save_confirm(&save.id).is_err());
        state.close(&selected.root_id).unwrap();
        let baseline = fs::read(&db).unwrap();
        // New owner, not a process restart: actual PID proof is separate GUI.
        let next = QaState::new(profile.clone()).unwrap();
        assert_eq!(next.evidence().unwrap().counters.resume_stage, 0);
        let cancel = next.resume_stage().unwrap().unwrap();
        next.cancel(&cancel.id).unwrap();
        assert!(
            next.resume_confirm(&cancel.id, FixedRoot::Selected)
                .is_err()
        );
        let wrong = next.resume_stage().unwrap().unwrap();
        assert!(next.resume_confirm(&wrong.id, FixedRoot::Wrong).is_err());
        assert_eq!(fs::read(&db).unwrap(), baseline);
        let held = profile.fixtures.join("selected-held");
        let root = profile.fixtures.join("selected");
        fs::rename(&root, &held).unwrap();
        let missing = next.resume_stage().unwrap().unwrap();
        assert!(
            next.resume_confirm(&missing.id, FixedRoot::Selected)
                .is_err()
        );
        assert!(
            next.evidence()
                .unwrap()
                .counters
                .active_generation
                .is_none()
        );
        assert_eq!(fs::read(&db).unwrap(), baseline);
        fs::rename(&held, &root).unwrap();
        let stage = next.resume_stage().unwrap().unwrap();
        let restored = next.resume_confirm(&stage.id, FixedRoot::Selected).unwrap();
        assert_ne!(restored.root_id, selected.root_id);
        assert_eq!(restored.tab_sessions[0].cursor, 1);
        assert_eq!(
            restored.tab_sessions[0].favorites[0].root_id,
            restored.root_id
        );
        assert!(restored.right_session.is_some());
        assert_eq!(fs::read(&db).unwrap(), baseline);
        next.close(&restored.root_id).unwrap();
    }
}
