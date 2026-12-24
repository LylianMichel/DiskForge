//! #172: versioned private-minimized CSV fixture in memory. No real journal,
//! path, secrets, content, identifiers from devices, DB, export file or IPC.
const MAX_SAFE: u64 = 9_007_199_254_740_991;
const MAX_ROWS: usize = 1000;
const MAX_BYTES: usize = 128 * 1024;
const HEADER: &str =
    "syncforge_fixture_journal_v1\nordinal,status,total_bytes,observed_bytes,review_required\n";
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Planned,
    Paused,
    Interrupted,
    Failed,
    VerifiedUnpublished,
    PublishedObserved,
    Uncertain,
}
impl Status {
    fn text(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Paused => "paused",
            Self::Interrupted => "interrupted",
            Self::Failed => "failed",
            Self::VerifiedUnpublished => "verified_unpublished",
            Self::PublishedObserved => "published_observed",
            Self::Uncertain => "uncertain",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "planned" => Self::Planned,
            "paused" => Self::Paused,
            "interrupted" => Self::Interrupted,
            "failed" => Self::Failed,
            "verified_unpublished" => Self::VerifiedUnpublished,
            "published_observed" => Self::PublishedObserved,
            "uncertain" => Self::Uncertain,
            _ => return None,
        })
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Row {
    pub status: Status,
    pub total_bytes: Option<u64>,
    pub observed_bytes: Option<u64>,
    pub review_required: bool,
}
impl Row {
    fn valid(&self) -> bool {
        if self.total_bytes.is_some_and(|n| n > MAX_SAFE)
            || self.observed_bytes.is_some_and(|n| n > MAX_SAFE)
            || matches!((self.total_bytes,self.observed_bytes),(Some(t),Some(o)) if o>t)
        {
            return false;
        }
        match self.status {
            Status::PublishedObserved => {
                self.total_bytes.is_some()
                    && self.total_bytes == self.observed_bytes
                    && !self.review_required
            }
            Status::VerifiedUnpublished => {
                self.total_bytes.is_some()
                    && self.total_bytes == self.observed_bytes
                    && self.review_required
            }
            Status::Uncertain => self.review_required,
            _ => true,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    UnsupportedSchema,
    Limit,
    Malformed,
    InvalidRow,
}
fn number(x: Option<u64>) -> String {
    x.map_or_else(|| "unknown".into(), |n| n.to_string())
}
fn parse_number(s: &str) -> Result<Option<u64>, Error> {
    if s == "unknown" {
        return Ok(None);
    }
    if s.is_empty()
        || !s.bytes().all(|b| b.is_ascii_digit())
        || s.len() > 16
        || (s.len() > 1 && s.starts_with('0'))
    {
        return Err(Error::Malformed);
    }
    let n = s.parse::<u64>().map_err(|_| Error::InvalidRow)?;
    if n > MAX_SAFE {
        return Err(Error::InvalidRow);
    }
    Ok(Some(n))
}
/// Exact allowlist CSV, values all enum/numbers/boolean. Ordinal only indexes
/// rows in this report and cannot correlate a native job or any authority.
pub fn export_fixture(rows: &[Row]) -> Result<String, Error> {
    if rows.len() > MAX_ROWS {
        return Err(Error::Limit);
    }
    let mut output = HEADER.to_owned();
    for (i, r) in rows.iter().enumerate() {
        if !r.valid() {
            return Err(Error::InvalidRow);
        }
        output.push_str(&format!(
            "{},{},{},{},{}\n",
            i + 1,
            r.status.text(),
            number(r.total_bytes),
            number(r.observed_bytes),
            r.review_required
        ));
    }
    if output.len() > MAX_BYTES {
        return Err(Error::Limit);
    }
    Ok(output)
}
/// Read back report semantics only, never restore a job or authorize a resume.
pub fn reimport_fixture(text: &str) -> Result<Vec<Row>, Error> {
    if text.len() > MAX_BYTES {
        return Err(Error::Limit);
    }
    if text.contains('\r') {
        return Err(Error::Malformed);
    }
    let payload = text.strip_prefix(HEADER).ok_or(Error::UnsupportedSchema)?;
    if !payload.is_empty() && !payload.ends_with('\n') {
        return Err(Error::Malformed);
    }
    let mut rows = Vec::new();
    for (index, line) in payload.lines().enumerate() {
        if index >= MAX_ROWS {
            return Err(Error::Limit);
        }
        let fields: Vec<_> = line.split(',').collect();
        if fields.len() != 5 || fields[0] != (index + 1).to_string() {
            return Err(Error::Malformed);
        }
        let r = Row {
            status: Status::parse(fields[1]).ok_or(Error::Malformed)?,
            total_bytes: parse_number(fields[2])?,
            observed_bytes: parse_number(fields[3])?,
            review_required: match fields[4] {
                "true" => true,
                "false" => false,
                _ => return Err(Error::Malformed),
            },
        };
        if !r.valid() {
            return Err(Error::InvalidRow);
        }
        rows.push(r);
    }
    Ok(rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_reports_not_live_state() {
        let rows = [
            Row {
                status: Status::Paused,
                total_bytes: None,
                observed_bytes: Some(0),
                review_required: false,
            },
            Row {
                status: Status::PublishedObserved,
                total_bytes: Some(0),
                observed_bytes: Some(0),
                review_required: false,
            },
            Row {
                status: Status::VerifiedUnpublished,
                total_bytes: Some(9),
                observed_bytes: Some(9),
                review_required: true,
            },
        ];
        let export = export_fixture(&rows).unwrap();
        assert_eq!(reimport_fixture(&export).unwrap(), rows);
        assert!(!export.contains("path"));
        assert!(!export.contains("hash"));
        assert!(!export.contains("key"));
    }
    #[test]
    fn malformed_injection_version_and_order_rejected() {
        for row in [
            "1,=FORMULA,0,0,false\n",
            "1,paused,0,0,false,extra\n",
            "2,paused,0,0,false\n",
            "1,paused,01,0,false\n",
            "1,paused,-1,0,false\n",
            "1,paused,0,0,false",
            "1,paused,0,0,false\r\n",
            "1,uncertain,0,0,false\n",
            "1,published_observed,1,0,false\n",
            "1,verified_unpublished,1,1,false\n",
            "1,paused,9007199254740992,0,false\n",
        ] {
            assert!(reimport_fixture(&format!("{HEADER}{row}")).is_err());
        }
        assert_eq!(reimport_fixture("v2\n"), Err(Error::UnsupportedSchema));
    }
    #[test]
    fn limits_and_invalid_export() {
        let r = Row {
            status: Status::Paused,
            total_bytes: Some(0),
            observed_bytes: Some(0),
            review_required: false,
        };
        assert_eq!(export_fixture(&vec![r; MAX_ROWS + 1]), Err(Error::Limit));
        let bad = Row {
            status: Status::PublishedObserved,
            total_bytes: None,
            observed_bytes: None,
            review_required: false,
        };
        assert_eq!(export_fixture(&[bad]), Err(Error::InvalidRow));
        assert_eq!(
            reimport_fixture(&"x".repeat(MAX_BYTES + 1)),
            Err(Error::Limit)
        );
    }
}
