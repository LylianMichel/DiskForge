//! Additive file-operation coordinator. Native-only orchestration, not IPC.
//! Existing transfer worker, journal and selection permit are the sole authority.
use super::{session::SelectionPermit, NativeTransferState, PreparedTransfer, TransferRecord};
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileAction {
    Copy,
    Move,
    Rename,
    Delete,
    Trash,
    Restore,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionPolicy {
    VerifiedCopyOnly,
    RefusedSourceMutation,
    ExistingRestoreWorkflowOnly,
}

pub fn policy(action: FileAction) -> ActionPolicy {
    match action {
        FileAction::Copy => ActionPolicy::VerifiedCopyOnly,
        FileAction::Move | FileAction::Rename | FileAction::Delete | FileAction::Trash => {
            ActionPolicy::RefusedSourceMutation
        }
        // P07-037 already has a distinct backup-verification workflow.
        // Never reinterpret a requested restore as an ordinary unverified copy.
        FileAction::Restore => ActionPolicy::ExistingRestoreWorkflowOnly,
    }
}

/// A native selector holds the same exclusive permit as the old transfer and
/// report workflows. No renderer-supplied path, ID or boolean grants access.
pub struct FileOperationSelection {
    permit: SelectionPermit,
}
impl FileOperationSelection {
    pub fn begin(state: &NativeTransferState, action: FileAction) -> Result<Self, String> {
        match policy(action) {
            ActionPolicy::VerifiedCopyOnly => Ok(Self {
                permit: state.begin_selection()?,
            }),
            ActionPolicy::RefusedSourceMutation => Err(
                "Opération indisponible : aucune mutation ni suppression de la source autorisée."
                    .into(),
            ),
            ActionPolicy::ExistingRestoreWorkflowOnly => {
                Err("Utiliser la procédure native de restauration vérifiée existante.".into())
            }
        }
    }

    /// The caller must obtain this opaque plan from the existing trusted
    /// native picker + prepare_transfer validation while holding this permit.
    /// No new raw-path constructor is introduced.
    pub fn prepare(self, plan: PreparedTransfer) -> FileOperationPlan {
        FileOperationPlan {
            permit: self.permit,
            plan,
        }
    }
}

/// Single-use plan owns the existing open handles and selection permit.
/// Dropping the plan or selection (decline/cancel) releases the permit.
pub struct FileOperationPlan {
    permit: SelectionPermit,
    plan: PreparedTransfer,
}
impl FileOperationPlan {
    pub fn preview(&self) -> String {
        self.plan.preview()
    }

    /// Trusted native caller invokes ONLY after the actual native confirmation.
    /// Never expose directly to IPC. journal_path is the existing fixed
    /// app-owned path, not a user/renderer-supplied destination.
    pub fn start_after_native_confirmation(
        self,
        journal_path: &Path,
    ) -> Result<OperationSnapshot, String> {
        // This is the existing locked-worker path: it revalidates source,
        // space and collision, journals before writing, hashes source and
        // part, then publishes exclusively by handle. It never removes source.
        let record = self.permit.start(self.plan, journal_path)?;
        snapshot_from_record(&record, Observation::Live)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Observation {
    Live,
    Journal,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationStatus {
    Running,
    CopyPublished,
    Interrupted,
    Failed,
    VerifiedUnpublished,
    NeedsReview,
}

/// Privacy-minimized projection: no path, name, hash or raw error is exported.
/// A historical publication is not proof of current filesystem contents.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct OperationSnapshot {
    pub journal_id: u64,
    pub observation: Observation,
    pub status: OperationStatus,
    pub total_bytes: u64,
    pub observed_copied_bytes: u64,
    /// The journal records an intended/remaining partial, not its existence.
    pub partial_recorded: bool,
    pub manual_review_required: bool,
}

fn valid_digest(value: Option<&str>) -> bool {
    value.is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Converts an observation conservatively. Never restarts, cleans, deletes,
/// repeats a publication or even opens a referenced source/destination.
fn snapshot_from_record(
    record: &TransferRecord,
    observation: Observation,
) -> Result<OperationSnapshot, String> {
    if record.id == 0
        || record.id > crate::JS_MAX
        || record.total_bytes > crate::JS_MAX
        || record.copied_bytes > record.total_bytes
    {
        return Err("Mesure du journal invalide ; inspection manuelle nécessaire.".into());
    }
    let complete = record.total_bytes == record.copied_bytes;
    let verified = complete && valid_digest(record.sha256.as_deref());
    let partial = record.partial_name.is_some();
    let status = match record.status.as_str() {
        "planned" | "copying" if observation == Observation::Live && record.error.is_none() => {
            OperationStatus::Running
        }
        "published" if verified && !partial && record.error.is_none() => {
            OperationStatus::CopyPublished
        }
        "verified_unpublished" if verified && partial => OperationStatus::VerifiedUnpublished,
        "interrupted" => OperationStatus::Interrupted,
        "failed" => OperationStatus::Failed,
        // A crash can happen before OR after native publication but before
        // the final journal write. "verified" never means "published".
        // A reopened planned/copying row is never assumed to be running.
        _ => OperationStatus::NeedsReview,
    };
    Ok(OperationSnapshot {
        journal_id: record.id,
        observation,
        status,
        total_bytes: record.total_bytes,
        observed_copied_bytes: record.copied_bytes,
        partial_recorded: partial,
        manual_review_required: match status {
            OperationStatus::Running | OperationStatus::CopyPublished => false,
            OperationStatus::Failed | OperationStatus::Interrupted => partial,
            OperationStatus::VerifiedUnpublished | OperationStatus::NeedsReview => true,
        },
    })
}

pub fn active_operation(state: &NativeTransferState) -> Result<Option<OperationSnapshot>, String> {
    state
        .snapshot()?
        .as_ref()
        .map(|record| snapshot_from_record(record, Observation::Live))
        .transpose()
}
pub fn cancel_operation(state: &NativeTransferState, journal_id: u64) -> Result<(), String> {
    if journal_id == 0 || journal_id > crate::JS_MAX {
        return Err("Identifiant de transfert invalide.".into());
    }
    // Existing service checks the active id, token and lock. Cancellation is
    // cooperative; a completed publish is never undone.
    state.cancel(journal_id)
}

/// Same app-owned journal and bounded page as existing history. This does
/// not query user file paths or use older rows as authorization. The old
/// schema does not distinguish an ordinary copy from a restored copy.
pub fn recent_operation_observations(
    journal_path: &Path,
) -> Result<Vec<OperationSnapshot>, String> {
    super::recent_transfers(journal_path)?
        .iter()
        .map(|record| snapshot_from_record(record, Observation::Journal))
        .collect()
}

#[cfg(test)]
mod tests;
