//! Preparation of an official-client migration guide. Pure policy: it cannot
//! start a process, change paths, edit a game manifest or perform filesystem I/O.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MigrationClient {
    Steam,
    EpicGames,
    BattleNet,
    Xbox,
    Riot,
    Unknown,
}

/// These values are supplied by the native detector, never by renderer input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallationEvidence {
    VerifiedClientManifest,
    Absent,
    Unknown,
}

/// Only an independently checked local, ordinary, non-system installation
/// with adequate access can be considered for an official-client guide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceAssessment {
    CheckedLocal,
    PermissionDenied,
    ProtectedSystem,
    LinkOrRemote,
    Unknown,
}

/// Manifest provenance is not evidence that DRM or anti-cheat is absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionAssessment {
    NoKnownRestrictionAfterCheck,
    Restricted,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MigrationEvidence {
    pub client: MigrationClient,
    pub installation: InstallationEvidence,
    pub source: SourceAssessment,
    pub protection: ProtectionAssessment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MigrationDecision {
    /// Official client offers a documented UI; user operates it separately.
    OfficialClientGuide,
    /// Never reconstruct a native migration protocol from incomplete evidence.
    UnsupportedClient,
    UnknownClient,
    InstallationUnverified,
    InstallationAbsent,
    PermissionDenied,
    ProtectedSystem,
    LinkOrRemote,
    SourceUnverified,
    ProtectionRestricted,
    ProtectionUnverified,
}

impl MigrationDecision {
    pub fn code(self) -> &'static str {
        match self {
            Self::OfficialClientGuide => "official_client_guide",
            Self::UnsupportedClient => "unsupported_client",
            Self::UnknownClient => "unknown_client",
            Self::InstallationUnverified => "installation_unverified",
            Self::InstallationAbsent => "installation_absent",
            Self::PermissionDenied => "permission_denied",
            Self::ProtectedSystem => "protected_system",
            Self::LinkOrRemote => "link_or_remote",
            Self::SourceUnverified => "source_unverified",
            Self::ProtectionRestricted => "protection_restricted",
            Self::ProtectionUnverified => "protection_unverified",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::OfficialClientGuide => {
                "Procédure assistée uniquement dans le client officiel. DiskForge ne déplace aucun fichier."
            }
            Self::UnsupportedClient => {
                "Aucune migration native validée pour ce client. Consulter son assistance officielle."
            }
            Self::UnknownClient => "Origine du jeu inconnue : déplacement refusé.",
            Self::InstallationUnverified => {
                "Installation non corroborée par le client : déplacement refusé."
            }
            Self::InstallationAbsent => "Installation absente : déplacement refusé.",
            Self::PermissionDenied => "Accès insuffisant : aucun contournement de permissions.",
            Self::ProtectedSystem => "Emplacement système ou protégé : déplacement refusé.",
            Self::LinkOrRemote => "Lien, jonction ou emplacement réseau : déplacement refusé.",
            Self::SourceUnverified => "Le dossier local n'a pas été vérifié : déplacement refusé.",
            Self::ProtectionRestricted => {
                "DRM, anti-triche ou restriction détectée : déplacement refusé."
            }
            Self::ProtectionUnverified => {
                "Protection DRM/anti-triche inconnue : déplacement refusé."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MigrationPlan {
    pub decision: MigrationDecision,
    /// Informational, fixed vendor documentation; not a launch command or
    /// request to visit a URL automatically.
    pub support_url: Option<&'static str>,
    /// Instructions are present only for the validated Steam UI guide.
    pub steps: &'static [&'static str],
}

const STEAM_SUPPORT: &str = "https://help.steampowered.com/en/faqs/view/4BD4-4528-6B2E-8327";
const EPIC_SUPPORT: &str = "https://www.epicgames.com/help/c-32735058/c-36403860/a12469649?lang=fr";
const STEAM_STEPS: &[&str] = &[
    "Fermer le jeu et protéger les sauvegardes avant toute action.",
    "Dans Steam, ouvrir les Paramètres puis Stockage.",
    "Créer ou sélectionner une autre bibliothèque Steam sur un disque compatible.",
    "Sélectionner le jeu et utiliser uniquement la fonction Déplacer de Steam, si disponible.",
    "Laisser Steam terminer et vérifier les fichiers dans Steam. DiskForge n'annonce pas le résultat.",
];

/// Guide-only plan, independent of paths and client process state.
///
/// No plan is an authorization to act. A detected game is never a freely
/// movable directory. Where a guard cannot be corroborated, return a refusal
/// and optionally a documentation link rather than operational instructions.
pub fn propose_client_migration(input: MigrationEvidence) -> MigrationPlan {
    let decision = match input.source {
        SourceAssessment::PermissionDenied => MigrationDecision::PermissionDenied,
        SourceAssessment::ProtectedSystem => MigrationDecision::ProtectedSystem,
        SourceAssessment::LinkOrRemote => MigrationDecision::LinkOrRemote,
        SourceAssessment::Unknown => MigrationDecision::SourceUnverified,
        SourceAssessment::CheckedLocal => match input.protection {
            ProtectionAssessment::Restricted => MigrationDecision::ProtectionRestricted,
            ProtectionAssessment::Unknown => MigrationDecision::ProtectionUnverified,
            ProtectionAssessment::NoKnownRestrictionAfterCheck => match input.installation {
                InstallationEvidence::Absent => MigrationDecision::InstallationAbsent,
                InstallationEvidence::Unknown => MigrationDecision::InstallationUnverified,
                InstallationEvidence::VerifiedClientManifest => match input.client {
                    MigrationClient::Steam => MigrationDecision::OfficialClientGuide,
                    MigrationClient::Unknown => MigrationDecision::UnknownClient,
                    _ => MigrationDecision::UnsupportedClient,
                },
            },
        },
    };
    let support_url = match input.client {
        MigrationClient::Steam => Some(STEAM_SUPPORT),
        MigrationClient::EpicGames => Some(EPIC_SUPPORT),
        _ => None,
    };
    MigrationPlan {
        decision,
        support_url,
        steps: if decision == MigrationDecision::OfficialClientGuide {
            STEAM_STEPS
        } else {
            &[]
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn baseline(client: MigrationClient) -> MigrationEvidence {
        MigrationEvidence {
            client,
            installation: InstallationEvidence::VerifiedClientManifest,
            source: SourceAssessment::CheckedLocal,
            protection: ProtectionAssessment::NoKnownRestrictionAfterCheck,
        }
    }

    #[test]
    fn steam_only_provides_a_fixed_official_ui_guide() {
        let plan = propose_client_migration(baseline(MigrationClient::Steam));
        assert_eq!(plan.decision, MigrationDecision::OfficialClientGuide);
        assert_eq!(plan.support_url, Some(STEAM_SUPPORT));
        assert!(!plan.steps.is_empty());
        assert_eq!(plan.decision.code(), "official_client_guide");
        assert!(plan
            .decision
            .explanation()
            .contains("ne déplace aucun fichier"));
    }

    #[test]
    fn unsafe_or_unassessed_source_is_not_eligible_for_guide() {
        for (source, expected) in [
            (
                SourceAssessment::PermissionDenied,
                MigrationDecision::PermissionDenied,
            ),
            (
                SourceAssessment::ProtectedSystem,
                MigrationDecision::ProtectedSystem,
            ),
            (
                SourceAssessment::LinkOrRemote,
                MigrationDecision::LinkOrRemote,
            ),
            (
                SourceAssessment::Unknown,
                MigrationDecision::SourceUnverified,
            ),
        ] {
            let plan = propose_client_migration(MigrationEvidence {
                source,
                ..baseline(MigrationClient::Steam)
            });
            assert_eq!(plan.decision, expected);
            assert!(plan.steps.is_empty());
        }
    }

    #[test]
    fn drm_or_unassessed_protection_blocks_operational_steps() {
        for (protection, expected) in [
            (
                ProtectionAssessment::Restricted,
                MigrationDecision::ProtectionRestricted,
            ),
            (
                ProtectionAssessment::Unknown,
                MigrationDecision::ProtectionUnverified,
            ),
        ] {
            let plan = propose_client_migration(MigrationEvidence {
                protection,
                ..baseline(MigrationClient::Steam)
            });
            assert_eq!(plan.decision, expected);
            assert!(plan.steps.is_empty());
        }
    }

    #[test]
    fn absent_or_unverified_installations_fail_closed() {
        for (installation, expected) in [
            (
                InstallationEvidence::Absent,
                MigrationDecision::InstallationAbsent,
            ),
            (
                InstallationEvidence::Unknown,
                MigrationDecision::InstallationUnverified,
            ),
        ] {
            let plan = propose_client_migration(MigrationEvidence {
                installation,
                ..baseline(MigrationClient::Steam)
            });
            assert_eq!(plan.decision, expected);
            assert!(plan.steps.is_empty());
        }
    }

    #[test]
    fn unsupported_clients_have_no_automated_or_operational_migration() {
        for client in [
            MigrationClient::EpicGames,
            MigrationClient::BattleNet,
            MigrationClient::Xbox,
            MigrationClient::Riot,
        ] {
            let plan = propose_client_migration(baseline(client));
            assert_eq!(plan.decision, MigrationDecision::UnsupportedClient);
            assert!(plan.steps.is_empty());
        }
        let epic = propose_client_migration(baseline(MigrationClient::EpicGames));
        assert_eq!(epic.support_url, Some(EPIC_SUPPORT));
        let unknown = propose_client_migration(baseline(MigrationClient::Unknown));
        assert_eq!(unknown.decision, MigrationDecision::UnknownClient);
        assert!(unknown.steps.is_empty());
        assert_eq!(unknown.support_url, None);
    }

    #[test]
    fn every_combination_is_refused_except_documented_steam_guide() {
        for client in [
            MigrationClient::Steam,
            MigrationClient::EpicGames,
            MigrationClient::BattleNet,
            MigrationClient::Xbox,
            MigrationClient::Riot,
            MigrationClient::Unknown,
        ] {
            for installation in [
                InstallationEvidence::VerifiedClientManifest,
                InstallationEvidence::Absent,
                InstallationEvidence::Unknown,
            ] {
                for source in [
                    SourceAssessment::CheckedLocal,
                    SourceAssessment::PermissionDenied,
                    SourceAssessment::ProtectedSystem,
                    SourceAssessment::LinkOrRemote,
                    SourceAssessment::Unknown,
                ] {
                    for protection in [
                        ProtectionAssessment::NoKnownRestrictionAfterCheck,
                        ProtectionAssessment::Restricted,
                        ProtectionAssessment::Unknown,
                    ] {
                        let input = MigrationEvidence {
                            client,
                            installation,
                            source,
                            protection,
                        };
                        let plan = propose_client_migration(input);
                        assert_eq!(
                            plan.decision == MigrationDecision::OfficialClientGuide,
                            input == baseline(MigrationClient::Steam),
                        );
                        assert_eq!(
                            plan.steps.is_empty(),
                            input != baseline(MigrationClient::Steam)
                        );
                    }
                }
            }
        }
    }
}
