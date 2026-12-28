//! Classification of association observations. Every outcome is a refusal.
//! Provider strings are private and never returned to the caller.

#[derive(Eq, PartialEq)]
#[cfg_attr(not(all(windows, test)), allow(dead_code))]
pub(crate) enum ObservedString {
    Value(String),
    Absent,
    Unknown,
}

#[derive(Clone, Copy, Eq, PartialEq)]
#[cfg_attr(not(all(windows, test)), allow(dead_code))]
pub(crate) enum Presence {
    Present,
    Absent,
    Unknown,
}

#[derive(Eq, PartialEq)]
pub(crate) struct Observation {
    pub(crate) executable: ObservedString,
    pub(crate) command: ObservedString,
    pub(crate) indirect: [Presence; 7],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssociationRefusal {
    EntryUnavailable,
    UnsupportedEntry,
    UnavailableOrUncertain,
    Delegated,
    AmbiguousExecutable,
    NonCanonicalCommand,
    Changed,
    NoIndependentHandlerPin,
}

/// Lexical drive-path shape only; not a proof of local volume, ACL, signature,
/// file identity, allowed binary, command consumption or handler trust.
fn ordinary_executable_shape(path: &str) -> bool {
    let bytes = path.as_bytes();
    if bytes.len() < 7
        || bytes.len() > 260
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || bytes[2] != b'\\'
    {
        return false;
    }
    let mut parts = path[3..].split('\\').peekable();
    while let Some(part) = parts.next() {
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        if part.is_empty()
            || part.starts_with([' ', '.'])
            || part.ends_with([' ', '.'])
            || !part.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b'.' | b'-' | b'_')
            })
            || matches!(
                stem.as_str(),
                "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
            )
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.as_bytes()[3].is_ascii_digit())
        {
            return false;
        }
        if parts.peek().is_none() {
            let Some((name, ext)) = part.rsplit_once('.') else {
                return false;
            };
            // Double extensions and obvious command/activation hosts are
            // rejected. This is not an allowlist and never authorizes other EXEs.
            return !name.contains('.')
                && !name.is_empty()
                && ext.eq_ignore_ascii_case("exe")
                && !matches!(
                    name.to_ascii_lowercase().as_str(),
                    "cmd"
                        | "powershell"
                        | "pwsh"
                        | "wscript"
                        | "cscript"
                        | "rundll32"
                        | "mshta"
                        | "regsvr32"
                        | "explorer"
                        | "conhost"
                        | "wt"
                        | "bash"
                );
        }
    }
    false
}

pub(crate) fn evaluate(first: &Observation, second: &Observation) -> AssociationRefusal {
    if first != second {
        return AssociationRefusal::Changed;
    }
    if first.indirect.contains(&Presence::Present) {
        return AssociationRefusal::Delegated;
    }
    if first.indirect.contains(&Presence::Unknown) {
        return AssociationRefusal::UnavailableOrUncertain;
    }
    let (ObservedString::Value(executable), ObservedString::Value(command)) =
        (&first.executable, &first.command)
    else {
        return AssociationRefusal::UnavailableOrUncertain;
    };
    if !ordinary_executable_shape(executable) {
        return AssociationRefusal::AmbiguousExecutable;
    }
    // Exact equality only; never parse, expand or run a command from
    // registry. Even the canonical two-argument shape is not authorization.
    if command != &format!("\"{executable}\" \"%1\"") {
        return AssociationRefusal::NonCanonicalCommand;
    }
    // No independently approved handler/hash/signature, no native consent,
    // no immutable snapshot and no consumer lifetime proof. No success variant.
    AssociationRefusal::NoIndependentHandlerPin
}
