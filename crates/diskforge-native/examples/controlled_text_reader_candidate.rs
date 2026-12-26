//! P11-013: dormant reader candidate. Only the fixture harness calls its
//! byte-slice parser. The ordinary executable refuses, with no input channel.
//! No process launch, file/path access, GUI, renderer, IPC or signing.
use diskforge_native::path_policy::unsafe_confirmation_char;
use sha2::{Digest, Sha256};

pub const MAX_TEXT_BYTES: usize = 256 * 1024;
pub const FRAME_MAGIC: &[u8; 8] = b"DFTXT001";
pub const HEADER_BYTES: usize = 8 + 16 + 4 + 32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    InvalidExpectation,
    Spent,
    Frame,
    Nonce,
    Size,
    Digest,
    Text,
}

// Expected data must eventually come from an independently consented source
// snapshot, never the received frame. This candidate has no authority itself.
#[derive(Clone, Copy)]
pub struct Expectation {
    pub nonce: [u8; 16],
    pub length: usize,
    pub digest: [u8; 32],
}

// Deliberately no Clone/Copy/Debug and no serializer. A failed parse consumes
// a session too. Global uniqueness across sessions requires the future host.
pub struct ReaderSession {
    expectation: Option<Expectation>,
}

pub struct InertDocument {
    text: Box<str>,
}

// Plain text data only. Do not assign to innerHTML, a URI, commands, scripts,
// browser markup, or a terminal. No display implementation is implied.
impl InertDocument {
    pub fn plain_text(&self) -> &str {
        &self.text
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotAck {
    pub nonce: [u8; 16],
    pub length: usize,
    pub digest: [u8; 32],
}

impl ReaderSession {
    pub fn new(expected: Expectation) -> Result<Self, Refusal> {
        if expected.nonce == [0; 16]
            || expected.length > MAX_TEXT_BYTES
            || expected.digest == [0; 32]
        {
            return Err(Refusal::InvalidExpectation);
        }
        Ok(Self {
            expectation: Some(expected),
        })
    }

    /// Consumes exactly one already bounded byte slice from the fixture.
    /// A valid ACK means bytes accepted and copied, not displayed or launched.
    pub fn accept(
        &mut self,
        frame: &[u8],
    ) -> Result<(InertDocument, SnapshotAck), Refusal> {
        let expected = self.expectation.take().ok_or(Refusal::Spent)?;
        if frame.len() < HEADER_BYTES || frame.len() > HEADER_BYTES + MAX_TEXT_BYTES {
            return Err(Refusal::Size);
        }
        if &frame[..8] != FRAME_MAGIC {
            return Err(Refusal::Frame);
        }
        let nonce: [u8; 16] = frame[8..24].try_into().map_err(|_| Refusal::Frame)?;
        if nonce != expected.nonce {
            return Err(Refusal::Nonce);
        }
        let declared = u32::from_be_bytes(frame[24..28].try_into().map_err(|_| Refusal::Frame)?)
            as usize;
        let payload = &frame[HEADER_BYTES..];
        if declared != expected.length || declared != payload.len() || declared > MAX_TEXT_BYTES {
            return Err(Refusal::Size);
        }
        let claimed: [u8; 32] = frame[28..60].try_into().map_err(|_| Refusal::Frame)?;
        let observed: [u8; 32] = Sha256::digest(payload).into();
        // Self-consistent attacker-provided hash is insufficient. Neither
        // hash authentication nor consent verification is established here.
        if claimed != expected.digest || observed != expected.digest {
            return Err(Refusal::Digest);
        }
        let text = std::str::from_utf8(payload).map_err(|_| Refusal::Text)?;
        if !text.chars().all(|c| {
            matches!(c, '\t' | '\r' | '\n')
                || (!unsafe_confirmation_char(c)
                    && !matches!(c, '\u{feff}' | '\u{200b}'..='\u{200d}' | '\u{2060}'))
        }) {
            return Err(Refusal::Text);
        }
        let document = InertDocument { text: text.into() };
        Ok((
            document,
            SnapshotAck {
                nonce,
                length: declared,
                digest: observed,
            },
        ))
    }
}

#[cfg(not(test))]
fn main() -> std::process::ExitCode {
    // Refuse even a valid-looking command line, pipe or current directory:
    // no input is inspected and no content is emitted. Never ship this
    // example as an installed/registered OS reader.
    std::process::ExitCode::FAILURE
}
