//! Classify an approved directory using corroborated native evidence.
//! The result is a label, never permission to copy, rename or delete anything.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceState {
    Present,
    /// Absence was corroborated; merely not finding a marker is not enough.
    AbsentCorroborated,
    Unknown,
}

/// Produced by native checks for a user-selected ordinary local directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryCheck {
    LocalOrdinarySelected,
    ProtectedSystem,
    LinkOrRemote,
    PermissionDenied,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectoryEvidence {
    pub directory: DirectoryCheck,
    pub managed_by_client: EvidenceState,
    pub registered_application: EvidenceState,
    pub protection: EvidenceState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryClassification {
    /// An ordinary-folder candidate only; the copy verifier still must run.
    OrdinaryFolderCandidate,
    /// Evidence of a client or registered installation. Native-client policy
    /// applies; never treat it as an ordinary movable directory.
    InstalledApplication,
    Protected,
    InaccessibleOrUnsupported,
    Unknown,
}

impl DirectoryClassification {
    pub fn code(self) -> &'static str {
        match self {
            Self::OrdinaryFolderCandidate => "ordinary_folder_candidate",
            Self::InstalledApplication => "installed_application",
            Self::Protected => "protected",
            Self::InaccessibleOrUnsupported => "inaccessible_or_unsupported",
            Self::Unknown => "unknown",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::OrdinaryFolderCandidate =>
                "Dossier ordinaire candidat à une copie vérifiée ; aucune migration ou suppression n'est autorisée par ce classement.",
            Self::InstalledApplication =>
                "Application installée ou gérée par un client. Déplacement arbitraire refusé ; suivre le client officiel.",
            Self::Protected =>
                "Emplacement système, protégé ou soumis à des restrictions. Déplacement refusé.",
            Self::InaccessibleOrUnsupported =>
                "Dossier inaccessible, lien ou emplacement non local. Déplacement refusé.",
            Self::Unknown =>
                "Données insuffisantes pour distinguer un dossier ordinaire d'une application. Déplacement refusé.",
        }
    }
}

pub fn classify_directory(input: DirectoryEvidence) -> DirectoryClassification {
    // Positive protection or a failed access/scope guard always takes priority.
    if input.protection == EvidenceState::Present
        || input.directory == DirectoryCheck::ProtectedSystem
    {
        return DirectoryClassification::Protected;
    }
    if matches!(
        input.directory,
        DirectoryCheck::LinkOrRemote | DirectoryCheck::PermissionDenied
    ) {
        return DirectoryClassification::InaccessibleOrUnsupported;
    }
    // Positive evidence is sufficient to block ordinary-folder treatment even
    // if other assessments are incomplete. Negative evidence must corroborate
    // all guards jointly to label an ordinary-folder candidate.
    if input.managed_by_client == EvidenceState::Present
        || input.registered_application == EvidenceState::Present
    {
        return DirectoryClassification::InstalledApplication;
    }
    if input.directory == DirectoryCheck::LocalOrdinarySelected
        && input.managed_by_client == EvidenceState::AbsentCorroborated
        && input.registered_application == EvidenceState::AbsentCorroborated
        && input.protection == EvidenceState::AbsentCorroborated
    {
        return DirectoryClassification::OrdinaryFolderCandidate;
    }
    DirectoryClassification::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDINARY: DirectoryEvidence = DirectoryEvidence {
        directory: DirectoryCheck::LocalOrdinarySelected,
        managed_by_client: EvidenceState::AbsentCorroborated,
        registered_application: EvidenceState::AbsentCorroborated,
        protection: EvidenceState::AbsentCorroborated,
    };

    #[test]
    fn ordinary_folder_requires_all_checks() {
        let class = classify_directory(ORDINARY);
        assert_eq!(class, DirectoryClassification::OrdinaryFolderCandidate);
        assert!(class.explanation().contains("aucune migration"));
    }

    #[test]
    fn detected_client_or_installed_app_is_never_an_ordinary_folder() {
        assert_eq!(
            classify_directory(DirectoryEvidence {
                managed_by_client: EvidenceState::Present,
                ..ORDINARY
            }),
            DirectoryClassification::InstalledApplication
        );
        assert_eq!(
            classify_directory(DirectoryEvidence {
                registered_application: EvidenceState::Present,
                directory: DirectoryCheck::Unknown,
                ..ORDINARY
            }),
            DirectoryClassification::InstalledApplication
        );
    }

    #[test]
    fn unknown_and_partial_evidence_is_not_a_candidate() {
        for input in [
            DirectoryEvidence {
                directory: DirectoryCheck::Unknown,
                ..ORDINARY
            },
            DirectoryEvidence {
                registered_application: EvidenceState::Unknown,
                ..ORDINARY
            },
            DirectoryEvidence {
                managed_by_client: EvidenceState::Unknown,
                ..ORDINARY
            },
            DirectoryEvidence {
                protection: EvidenceState::Unknown,
                ..ORDINARY
            },
        ] {
            assert_eq!(classify_directory(input), DirectoryClassification::Unknown);
        }
    }

    #[test]
    fn protected_and_inaccessible_locations_override_client_evidence() {
        let managed = DirectoryEvidence {
            managed_by_client: EvidenceState::Present,
            ..ORDINARY
        };
        for directory in [
            DirectoryCheck::PermissionDenied,
            DirectoryCheck::LinkOrRemote,
        ] {
            assert_eq!(
                classify_directory(DirectoryEvidence {
                    directory,
                    ..managed
                }),
                DirectoryClassification::InaccessibleOrUnsupported
            );
        }
        assert_eq!(
            classify_directory(DirectoryEvidence {
                directory: DirectoryCheck::ProtectedSystem,
                ..managed
            }),
            DirectoryClassification::Protected
        );
        assert_eq!(
            classify_directory(DirectoryEvidence {
                protection: EvidenceState::Present,
                ..managed
            }),
            DirectoryClassification::Protected
        );
    }

    #[test]
    fn exhaustive_fixtures_never_promote_missing_or_conflicting_evidence() {
        let states = [
            EvidenceState::Present,
            EvidenceState::AbsentCorroborated,
            EvidenceState::Unknown,
        ];
        for directory in [
            DirectoryCheck::LocalOrdinarySelected,
            DirectoryCheck::ProtectedSystem,
            DirectoryCheck::LinkOrRemote,
            DirectoryCheck::PermissionDenied,
            DirectoryCheck::Unknown,
        ] {
            for managed_by_client in states {
                for registered_application in states {
                    for protection in states {
                        let input = DirectoryEvidence {
                            directory,
                            managed_by_client,
                            registered_application,
                            protection,
                        };
                        assert_eq!(
                            classify_directory(input)
                                == DirectoryClassification::OrdinaryFolderCandidate,
                            input == ORDINARY
                        );
                    }
                }
            }
        }
    }
}
