//! Test-only contract for the next private #106 inherited parent transport.
//! This is NOT a hosted provider or authentication protocol by itself.
//! It has no real hosted-provider or production launcher, no environment/path
//! authority, no VHD, no volume opens, and no renderer routing. The separate
//! Windows launch module exercises only the exact synthetic witness child.
//! The sealed admission has no constructor; real launch supervision must be
//! independently reviewed before activation.

use std::io::{self, Read};

const VERSION: u8 = 2;
const FIXTURE_PARENT_ROLE: u8 = 1;
const GUID_BYTES: usize = 36;
const FRAME_BYTES: usize = 1 + 1 + 4 + 16 + GUID_BYTES + 16 + 16;
#[cfg(windows)]
const FIXED_PARENT: &str = "df106-attested-parent";
type DirectoryIdentity = (u64, u64);

#[derive(Clone, Debug, PartialEq, Eq)]
struct CanonicalGuid([u8; GUID_BYTES]);

impl CanonicalGuid {
    fn new(bytes: [u8; GUID_BYTES]) -> Option<Self> {
        let valid = bytes.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')
            }
        });
        (valid && bytes.iter().any(|b| matches!(b, b'1'..=b'9' | b'a'..=b'f')))
            .then_some(Self(bytes))
    }

    #[cfg(windows)]
    fn expected_parent_path(&self) -> String {
        // Canonical GUID is a label for comparison only, never opened.
        let guid = std::str::from_utf8(&self.0).expect("validated ASCII");
        format!(r"\\?\Volume{{{guid}}}\{FIXED_PARENT}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ExpectedFacts {
    pid: u32,
    nonce: [u8; 16],
    guid: CanonicalGuid,
    root_identity: DirectoryIdentity,
    parent_identity: DirectoryIdentity,
}

impl ExpectedFacts {
    fn valid(&self) -> bool {
        self.pid != 0
            && self.nonce.iter().any(|byte| *byte != 0)
            && self.root_identity.0 != 0
            && self.root_identity.0 == self.parent_identity.0
            && self.root_identity.1 != 0
            && self.parent_identity.1 != 0
            && self.root_identity != self.parent_identity
    }

    fn envelope(&self) -> [u8; FRAME_BYTES] {
        let mut frame = [0; FRAME_BYTES];
        frame[0] = VERSION;
        frame[1] = FIXTURE_PARENT_ROLE;
        frame[2..6].copy_from_slice(&self.pid.to_le_bytes());
        frame[6..22].copy_from_slice(&self.nonce);
        frame[22..58].copy_from_slice(&self.guid.0);
        frame[58..66].copy_from_slice(&self.root_identity.0.to_le_bytes());
        frame[66..74].copy_from_slice(&self.root_identity.1.to_le_bytes());
        frame[74..82].copy_from_slice(&self.parent_identity.0.to_le_bytes());
        frame[82..90].copy_from_slice(&self.parent_identity.1.to_le_bytes());
        frame
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    InvalidExpectedFacts,
    Consumed,
    MissingPipe,
    ReadFailed,
    PrematureEof,
    Oversize,
    WrongEnvelope,
    #[cfg(windows)]
    WrongChildPid,
    #[cfg(windows)]
    WrongHandle,
    #[cfg(windows)]
    NotListable,
}

/// A matching envelope is comparison evidence, not authority to touch a
/// filesystem. No input bytes are used to construct the expected facts.
#[derive(Debug, PartialEq, Eq)]
struct MatchedEnvelope(ExpectedFacts);

struct PendingFrame(Option<ExpectedFacts>);

impl PendingFrame {
    fn new(expected: ExpectedFacts) -> Result<Self, Refusal> {
        if !expected.valid() {
            return Err(Refusal::InvalidExpectedFacts);
        }
        Ok(Self(Some(expected)))
    }

    fn consume(&mut self, reader: Option<&mut dyn Read>) -> Result<MatchedEnvelope, Refusal> {
        // Spend before every validation and read. An invalid or unavailable
        // response must never be able to mint another pending frame.
        let expected = self.0.take().ok_or(Refusal::Consumed)?;
        let reader = reader.ok_or(Refusal::MissingPipe)?;
        let mut bytes = Vec::with_capacity(FRAME_BYTES + 1);
        // With the extra byte, exact size is possible only after actual EOF.
        // This is a byte bound, not an I/O deadline: a future controller must
        // close its writer and supervise the exact child process on timeout.
        reader
            .take((FRAME_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| Refusal::ReadFailed)?;
        if bytes.len() < FRAME_BYTES {
            return Err(Refusal::PrematureEof);
        }
        if bytes.len() > FRAME_BYTES {
            return Err(Refusal::Oversize);
        }
        if bytes.as_slice() != expected.envelope() {
            return Err(Refusal::WrongEnvelope);
        }
        Ok(MatchedEnvelope(expected))
    }
}

/// No constructor, no deserialization, no env/path/renderer input. Only a
/// future reviewed controller may define a concrete admission. In this patch
/// it is impossible to activate the native handoff or create a trusted root.
#[cfg(windows)]
enum HostedControllerAdmission {}

#[cfg(windows)]
mod native {
    use super::super::TrustedFixtureParent;
    use super::*;
    use cap_std::fs::Dir;
    use std::{os::windows::io::AsRawHandle, ptr::null_mut};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileType, GetFinalPathNameByHandleW, GetVolumeInformationByHandleW, FILE_TYPE_DISK,
        VOLUME_NAME_GUID,
    };

    // The future controller must obtain a fresh handle from its independently
    // attested GUID root and lock/measure all ancestors through selection.
    // The child checks the *inherited live parent handle* only. No path is
    // opened, and no drive-letter mapping is consulted. Root identity in the
    // envelope is controller evidence, not independently remeasured here.
    pub(super) fn validate_parent_handle(
        parent: &Dir,
        expected: &ExpectedFacts,
    ) -> Result<(), Refusal> {
        let raw = parent.as_raw_handle();
        // SAFETY: held Dir owns a live native handle for the duration.
        if unsafe { GetFileType(raw) } != FILE_TYPE_DISK
            || super::super::identity(parent).ok() != Some(expected.parent_identity)
        {
            return Err(Refusal::WrongHandle);
        }
        let mut path = [0u16; 128];
        let mut filesystem = [0u16; 64];
        // SAFETY: live handle and fixed initialized UTF-16 output buffers.
        let n = unsafe {
            GetFinalPathNameByHandleW(raw, path.as_mut_ptr(), path.len() as u32, VOLUME_NAME_GUID)
        };
        let observed = match usize::try_from(n) {
            Ok(size) if size != 0 && size < path.len() => {
                String::from_utf16(&path[..size]).map_err(|_| Refusal::WrongHandle)?
            }
            _ => return Err(Refusal::WrongHandle),
        };
        let expected_path = expected.guid.expected_parent_path();
        if !observed.eq_ignore_ascii_case(&expected_path) {
            return Err(Refusal::WrongHandle);
        }
        // SAFETY: live handle; optional outputs null, writable UTF-16 buffer.
        if unsafe {
            GetVolumeInformationByHandleW(
                raw,
                null_mut(),
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                filesystem.as_mut_ptr(),
                filesystem.len() as u32,
            )
        } == 0
        {
            return Err(Refusal::WrongHandle);
        }
        let end = filesystem
            .iter()
            .position(|value| *value == 0)
            .ok_or(Refusal::WrongHandle)?;
        if String::from_utf16(&filesystem[..end]).ok().as_deref() != Some("NTFS") {
            return Err(Refusal::WrongHandle);
        }
        Ok(())
    }

    /// The uninhabited admission makes this adapter dormant. Future actual
    /// ownership must come from the explicitly allowlisted inherited
    /// directory and reader handles, not numeric handles from an env var.
    /// Expected PID/nonce come from the controller, not the incoming bytes.
    #[allow(dead_code)]
    fn bind_inherited_parent(
        _admission: HostedControllerAdmission,
        pending: &mut PendingFrame,
        reader: Option<&mut dyn Read>,
        parent: Dir,
    ) -> Result<TrustedFixtureParent, Refusal> {
        // The entire transport is spent before handle metadata or listability.
        let MatchedEnvelope(expected) = pending.consume(reader)?;
        if expected.pid != std::process::id() {
            return Err(Refusal::WrongChildPid);
        }
        validate_parent_handle(&parent, &expected)?;
        super::super::require_listable(&parent).map_err(|_| Refusal::NotListable)?;
        validate_parent_handle(&parent, &expected)?;
        Ok(TrustedFixtureParent(parent))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn expected() -> ExpectedFacts {
        ExpectedFacts {
            pid: 321,
            nonce: [0x19; 16],
            guid: CanonicalGuid::new(*b"01234567-89ab-cdef-0123-456789abcdef").unwrap(),
            root_identity: (18, 19),
            parent_identity: (18, 20),
        }
    }

    fn input(bytes: &[u8]) -> Cursor<&[u8]> {
        Cursor::new(bytes)
    }

    #[test]
    fn exact_eof_bound_envelope_matches_once_not_authority() {
        let expected = expected();
        let bytes = expected.envelope();
        let mut pending = PendingFrame::new(expected.clone()).unwrap();
        assert_eq!(
            pending.consume(Some(&mut input(&bytes))),
            Ok(MatchedEnvelope(expected))
        );
        assert_eq!(
            pending.consume(Some(&mut input(&bytes))),
            Err(Refusal::Consumed)
        );
    }

    #[test]
    fn all_fields_are_exact_and_wrong_envelopes_spend_the_slot() {
        let expected = expected();
        let bytes = expected.envelope();
        for index in 0..FRAME_BYTES {
            let mut mutated = bytes;
            mutated[index] ^= 1;
            let mut pending = PendingFrame::new(expected.clone()).unwrap();
            assert_eq!(
                pending.consume(Some(&mut input(&mutated))),
                Err(Refusal::WrongEnvelope),
                "field byte {index}"
            );
            assert_eq!(
                pending.consume(Some(&mut input(&bytes))),
                Err(Refusal::Consumed)
            );
        }
    }

    struct Fails;
    impl Read for Fails {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("synthetic transport failure"))
        }
    }

    #[test]
    fn missing_truncated_oversized_concatenated_and_read_error_spend() {
        let expected = expected();
        let bytes = expected.envelope();
        let oversize = [bytes.as_slice(), &[1]].concat();
        let twice = [bytes.as_slice(), bytes.as_slice()].concat();
        let mut absent = PendingFrame::new(expected.clone()).unwrap();
        assert_eq!(absent.consume(None), Err(Refusal::MissingPipe));
        assert_eq!(
            absent.consume(Some(&mut input(&bytes))),
            Err(Refusal::Consumed)
        );
        for (frame, refusal) in [
            (&bytes[..0], Refusal::PrematureEof),
            (&bytes[..FRAME_BYTES - 1], Refusal::PrematureEof),
            (oversize.as_slice(), Refusal::Oversize),
            (twice.as_slice(), Refusal::Oversize),
        ] {
            let mut pending = PendingFrame::new(expected.clone()).unwrap();
            let mut cursor = input(frame);
            assert_eq!(pending.consume(Some(&mut cursor)), Err(refusal));
            assert!(cursor.position() <= (FRAME_BYTES + 1) as u64);
            assert_eq!(
                pending.consume(Some(&mut input(&bytes))),
                Err(Refusal::Consumed)
            );
        }
        let mut failed = PendingFrame::new(expected).unwrap();
        assert_eq!(failed.consume(Some(&mut Fails)), Err(Refusal::ReadFailed));
        assert_eq!(
            failed.consume(Some(&mut input(&bytes))),
            Err(Refusal::Consumed)
        );
    }

    #[test]
    fn reject_invalid_expected_controller_metadata() {
        assert!(CanonicalGuid::new(*b"00000000-0000-0000-0000-000000000000").is_none());
        assert!(CanonicalGuid::new(*b"01234567-89AB-cdef-0123-456789abcdef").is_none());
        assert!(CanonicalGuid::new(*b"01234567/89ab-cdef-0123-456789abcdef").is_none());
        let original = expected();
        for invalid in [
            ExpectedFacts {
                pid: 0,
                ..original.clone()
            },
            ExpectedFacts {
                nonce: [0; 16],
                ..original.clone()
            },
            ExpectedFacts {
                root_identity: (0, 0),
                ..original.clone()
            },
            ExpectedFacts {
                parent_identity: original.root_identity,
                ..original.clone()
            },
            ExpectedFacts {
                parent_identity: (99, 20),
                ..original.clone()
            },
            ExpectedFacts {
                parent_identity: (18, 0),
                ..original.clone()
            },
        ] {
            assert_eq!(
                PendingFrame::new(invalid).err(),
                Some(Refusal::InvalidExpectedFacts)
            );
        }
    }
}

#[cfg(windows)]
#[path = "resume_qa_two_handle_launch.rs"]
mod launch;
