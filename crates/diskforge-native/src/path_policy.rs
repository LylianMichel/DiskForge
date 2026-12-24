//! Shared predicates, NOT authorization. The current native pickers, volume
//! checks, no-follow handles and service-specific checks remain authoritative.

/// Exact mask already used by native comparison, transfer and game manifests.
/// Not the scanner's metadata-only policy: encrypted/offline content differs.
pub fn forbidden_content_attributes(attributes: u32) -> bool {
    const SYSTEM: u32 = 0x4;
    const REPARSE_POINT: u32 = 0x400;
    const OFFLINE: u32 = 0x1000;
    const ENCRYPTED: u32 = 0x4000;
    const RECALL_ON_OPEN: u32 = 0x40000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x400000;
    attributes
        & (SYSTEM | REPARSE_POINT | OFFLINE | ENCRYPTED | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS)
        != 0
}

/// Existing common subset of game title/manifest and transfer display checks.
pub fn control_or_bidi(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Transfer confirmation additionally refuses Unicode line/paragraph separators.
pub fn unsafe_confirmation_char(c: char) -> bool {
    control_or_bidi(c) || matches!(c, '\u{2028}' | '\u{2029}')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathSyntaxError {
    RelativeOrNonLocal,
    RootOnly,
    AmbiguousComponent,
    Unrepresentable,
}

/// Future *preflight only*: refuses raw dot segments before std::path::Path's
/// component normalization. This deliberately does not resolve a path, check
/// existence, parent metadata, volume class, protected roots, aliases, open a
/// handle or grant capabilities. Existing operations are not wired to this
/// stricter proposal until per-purpose parity and native fixtures are reviewed.
pub fn conservative_subfolder_syntax(path: &std::path::Path) -> Result<(), PathSyntaxError> {
    let raw = path.to_str().ok_or(PathSyntaxError::Unrepresentable)?;
    if raw.chars().any(unsafe_confirmation_char) {
        return Err(PathSyntaxError::Unrepresentable);
    }
    #[cfg(windows)]
    {
        windows_subfolder_syntax(raw)
    }
    #[cfg(not(windows))]
    {
        unix_subfolder_syntax(raw)
    }
}

#[cfg(any(windows, test))]
fn windows_subfolder_syntax(raw: &str) -> Result<(), PathSyntaxError> {
    use PathSyntaxError::*;
    if raw.chars().any(unsafe_confirmation_char) {
        return Err(Unrepresentable);
    }
    let raw = raw.strip_prefix(r"\\?\").unwrap_or(raw);
    let bytes = raw.as_bytes();
    if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || bytes[2] != b'\\' {
        return Err(RelativeOrNonLocal);
    }
    if raw.contains('/') {
        return Err(AmbiguousComponent);
    }
    raw_components(&raw[3..], '\\')
}

#[cfg(any(not(windows), test))]
fn unix_subfolder_syntax(raw: &str) -> Result<(), PathSyntaxError> {
    if raw.chars().any(unsafe_confirmation_char) {
        return Err(PathSyntaxError::Unrepresentable);
    }
    raw_components(
        raw.strip_prefix('/')
            .ok_or(PathSyntaxError::RelativeOrNonLocal)?,
        '/',
    )
}

fn raw_components(tail: &str, separator: char) -> Result<(), PathSyntaxError> {
    use PathSyntaxError::*;
    if tail.is_empty() {
        return Err(RootOnly);
    }
    if tail
        .split(separator)
        .any(|component| component.is_empty() || matches!(component, "." | ".."))
    {
        return Err(AmbiguousComponent);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetadataKind {
    File,
    Directory,
    Link,
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation {
    /// An actual no-follow lookup returned NotFound.
    Missing,
    /// Failed lookup or missing metadata, not necessarily absent.
    Unavailable,
    Present {
        kind: MetadataKind,
        windows_attributes: Option<u32>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentRefusal {
    Missing,
    Unavailable,
    LinkOrWrongKind,
    UnsupportedAttribute,
}

/// Conservative decision for future content consumers. Metadata must actually
/// come from a no-follow observation of the intended object; callers must
/// independently open and revalidate the handle. None attributes are valid
/// for non-Windows only, never a fallback for Windows lookup errors.
pub fn assess_content_observation(
    observation: Observation,
    expected: MetadataKind,
    windows: bool,
) -> Result<(), ContentRefusal> {
    use ContentRefusal::*;
    match observation {
        Observation::Missing => Err(Missing),
        Observation::Unavailable => Err(Unavailable),
        Observation::Present {
            kind,
            windows_attributes,
        } => {
            if !matches!(expected, MetadataKind::File | MetadataKind::Directory) || kind != expected
            {
                return Err(LinkOrWrongKind);
            }
            match windows_attributes {
                Some(flags) if forbidden_content_attributes(flags) => Err(UnsupportedAttribute),
                None if windows => Err(Unavailable),
                _ => Ok(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    #[test]
    fn exact_mask_parity_for_all_single_bits() {
        let legacy = 0x4 | 0x400 | 0x1000 | 0x4000 | 0x40000 | 0x400000;
        for bit in 0..32 {
            let value = 1u32 << bit;
            assert_eq!(forbidden_content_attributes(value), value & legacy != 0);
        }
        assert!(!forbidden_content_attributes(0));
        assert!(forbidden_content_attributes(u32::MAX));
    }
    #[test]
    fn display_rules_remain_distinct() {
        for c in [
            '\0', '\n', '\u{061c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202e}', '\u{2066}',
            '\u{2069}',
        ] {
            assert!(control_or_bidi(c));
            assert!(unsafe_confirmation_char(c));
        }
        for c in ['\u{2028}', '\u{2029}'] {
            assert!(!control_or_bidi(c));
            assert!(unsafe_confirmation_char(c));
        }
        for c in ['é', '漢', '😀', ' '] {
            assert!(!control_or_bidi(c));
            assert!(!unsafe_confirmation_char(c));
        }
    }
    #[test]
    fn raw_unix_syntax_never_normalizes_dot_segments() {
        for path in [
            "/",
            "/test/../other",
            "/test/./other",
            "/test//other",
            "relative",
            "C:\\test",
            "/test/\u{202e}name",
        ] {
            assert!(unix_subfolder_syntax(path).is_err(), "{path:?}");
        }
        assert!(unix_subfolder_syntax("/test/é/absent").is_ok());
        // Lexically valid does not establish existence, safe root or metadata.
    }
    #[test]
    fn raw_windows_syntax_never_normalizes_dot_segments() {
        for path in [
            r"C:\",
            r"C:\test\..\other",
            r"C:\test\.\other",
            r"C:\test\\other",
            r"C:test",
            r"\\server\share\folder",
            r"\\.\C:\test",
            r"\\?\UNC\server\share\folder",
            "C:\\test\\\u{202e}name",
        ] {
            assert!(windows_subfolder_syntax(path).is_err(), "{path:?}");
        }
        assert!(windows_subfolder_syntax(r"C:\test\é\absent").is_ok());
        assert!(windows_subfolder_syntax(r"\\?\C:\test\absent").is_ok());
    }
    #[test]
    fn native_syntax_rejects_unrepresentable_and_relative() {
        assert!(conservative_subfolder_syntax(Path::new("relative")).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            assert_eq!(
                conservative_subfolder_syntax(Path::new(std::ffi::OsStr::from_bytes(
                    b"/test/\xff"
                ))),
                Err(PathSyntaxError::Unrepresentable)
            );
        }
    }
    #[test]
    fn synthetic_metadata_link_reparse_missing_and_unknown_fail_closed() {
        let content = |kind, windows_attributes| Observation::Present {
            kind,
            windows_attributes,
        };
        use ContentRefusal::*;
        use MetadataKind::*;
        assert_eq!(
            assess_content_observation(Observation::Missing, File, true),
            Err(Missing)
        );
        assert_eq!(
            assess_content_observation(Observation::Unavailable, File, true),
            Err(Unavailable)
        );
        assert_eq!(
            assess_content_observation(content(Link, Some(0)), File, true),
            Err(LinkOrWrongKind)
        );
        assert_eq!(
            assess_content_observation(content(Other, None), File, false),
            Err(LinkOrWrongKind)
        );
        assert_eq!(
            assess_content_observation(content(Directory, Some(0)), File, true),
            Err(LinkOrWrongKind)
        );
        assert_eq!(
            assess_content_observation(content(File, None), File, true),
            Err(Unavailable)
        );
        assert_eq!(
            assess_content_observation(content(File, Some(0x400)), File, true),
            Err(UnsupportedAttribute)
        );
        assert_eq!(
            assess_content_observation(content(Directory, Some(0x400000)), Directory, true),
            Err(UnsupportedAttribute)
        );
        assert_eq!(
            assess_content_observation(content(File, Some(0x20)), File, true),
            Ok(())
        );
        assert_eq!(
            assess_content_observation(content(Directory, None), Directory, false),
            Ok(())
        );
    }
}
