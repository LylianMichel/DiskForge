//! P11-013: dormant structural Authenticode certificate-table preflight.
//! A successful parse is only a single embedded PKCS#7-shaped container,
//! never a verified signature, a known publisher or launch authority.
//! No path, filesystem, Windows provider, certificate, or process calls.

const MAX_PE: usize = 32 * 1024 * 1024;
const MAX_EMBEDDED: usize = 1024 * 1024;
const MAX_SECTIONS: usize = 96;
const SIGNED_DATA_OID: &[u8] = &[6, 9, 42, 134, 72, 134, 247, 13, 1, 7, 2];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Refusal {
    Pe,
    Bounds,
    Table,
    Unsigned,
    Multiplicity,
    Entry,
    Shape,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

// Minimal outer DER length framing only; does not parse SignedData, validate
// its internal ASN.1, verify CMS or interpret certificate attributes.
fn tlv(bytes: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
    if *bytes.first()? != tag {
        return None;
    }
    let first = *bytes.get(1)?;
    let (header, length) = if first < 128 {
        (2, usize::from(first))
    } else {
        let n = usize::from(first & 0x7f);
        if !(1..=4).contains(&n) || *bytes.get(2)? == 0 {
            return None;
        }
        let mut length = 0usize;
        for v in bytes.get(2..2 + n)? {
            length = length.checked_mul(256)?.checked_add(usize::from(*v))?;
        }
        if length < 128 {
            return None;
        }
        (2 + n, length)
    };
    let end = header.checked_add(length)?;
    Some((bytes.get(header..end)?, bytes.get(end..)?))
}

fn one_embedded_container(bytes: &[u8]) -> Result<&[u8], Refusal> {
    if bytes.len() > MAX_PE || bytes.get(..2) != Some(b"MZ") {
        return Err(Refusal::Pe);
    }
    let pe = u32_at(bytes, 60).ok_or(Refusal::Pe)? as usize;
    if !(64..=MAX_EMBEDDED).contains(&pe)
        || bytes.get(pe..pe + 4) != Some(b"PE\0\0")
        || !matches!(u16_at(bytes, pe + 4), Some(0x8664 | 0xaa64))
    {
        return Err(Refusal::Pe);
    }
    let sections = u16_at(bytes, pe + 6).ok_or(Refusal::Pe)? as usize;
    if !(1..=MAX_SECTIONS).contains(&sections) {
        return Err(Refusal::Pe);
    }
    let optional_len = u16_at(bytes, pe + 20).ok_or(Refusal::Pe)? as usize;
    let optional_at = pe + 24;
    let optional_end = optional_at
        .checked_add(optional_len)
        .ok_or(Refusal::Bounds)?;
    let optional = bytes
        .get(optional_at..optional_end)
        .ok_or(Refusal::Bounds)?;
    // PE32+ optional header: directory count at 108, data directories
    // at 112; certificate-table entry index 4 is a file offset, not RVA.
    if u16_at(optional, 0) != Some(0x20b) {
        return Err(Refusal::Pe);
    }
    let n_dirs = u32_at(optional, 108).ok_or(Refusal::Pe)? as usize;
    if !(5..=16).contains(&n_dirs) || 112 + n_dirs * 8 > optional.len() {
        return Err(Refusal::Table);
    }
    let table_at = u32_at(optional, 144).ok_or(Refusal::Table)? as usize;
    let table_len = u32_at(optional, 148).ok_or(Refusal::Table)? as usize;
    if table_at == 0 && table_len == 0 {
        return Err(Refusal::Unsigned);
    }
    let table_end = table_at.checked_add(table_len).ok_or(Refusal::Bounds)?;
    let header_end = optional_end
        .checked_add(sections.checked_mul(40).ok_or(Refusal::Bounds)?)
        .ok_or(Refusal::Bounds)?;
    let size_headers = u32_at(optional, 60).ok_or(Refusal::Pe)? as usize;
    if size_headers < header_end
        || size_headers > bytes.len()
        || table_at < size_headers
        || table_at % 8 != 0
        || table_len % 8 != 0
        || !(16..=MAX_EMBEDDED).contains(&table_len)
        || table_end != bytes.len()
    {
        return Err(Refusal::Table);
    }
    // Strict QA subset: no overlap with section raw data and no ambiguous
    // overlapping raw sections. A safe refusal is preferred to compatibility.
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for index in 0..sections {
        let section = optional_end + index * 40;
        let size = u32_at(bytes, section + 16).ok_or(Refusal::Bounds)? as usize;
        let at = u32_at(bytes, section + 20).ok_or(Refusal::Bounds)? as usize;
        if size == 0 {
            continue;
        }
        let end = at.checked_add(size).ok_or(Refusal::Bounds)?;
        if at < size_headers || end > table_at {
            return Err(Refusal::Table);
        }
        if ranges.iter().any(|&(a, b)| at < b && a < end) {
            return Err(Refusal::Table);
        }
        ranges.push((at, end));
    }

    let table = bytes.get(table_at..table_end).ok_or(Refusal::Bounds)?;
    let entry_len = u32_at(table, 0).ok_or(Refusal::Entry)? as usize;
    let rounded = entry_len.checked_add(7).ok_or(Refusal::Bounds)? & !7;
    // Exactly one WIN_CERTIFICATE at revision 2, PKCS_SIGNED_DATA.
    if entry_len <= 8
        || rounded > table.len()
        || u16_at(table, 4) != Some(0x0200)
        || u16_at(table, 6) != Some(0x0002)
    {
        return Err(Refusal::Entry);
    }
    // Any further table entry or trailing table bytes are outside this
    // single-container policy. We do not classify the second entry's format.
    if rounded < table.len() {
        return Err(Refusal::Multiplicity);
    }
    let payload = table.get(8..entry_len).ok_or(Refusal::Entry)?;
    let outside = table.get(entry_len..).ok_or(Refusal::Entry)?;
    if outside.iter().any(|&v| v != 0) {
        return Err(Refusal::Entry);
    }
    let (outer, padding) = tlv(payload, 0x30).ok_or(Refusal::Shape)?;
    if padding.len() + outside.len() > 7 || padding.iter().any(|&v| v != 0) {
        return Err(Refusal::Shape);
    }
    let signed = outer.strip_prefix(SIGNED_DATA_OID).ok_or(Refusal::Shape)?;
    let (explicit, end) = tlv(signed, 0xa0).ok_or(Refusal::Shape)?;
    let (content, inner_end) = tlv(explicit, 0x30).ok_or(Refusal::Shape)?;
    if !end.is_empty() || !inner_end.is_empty() || content.is_empty() {
        return Err(Refusal::Shape);
    }
    // Return only exact framed outer bytes; no claim of valid CMS.
    payload
        .get(..payload.len() - padding.len())
        .ok_or(Refusal::Shape)
}

#[cfg(test)]
mod tests {
    use super::*;
    const PE: usize = 0x80;
    const OPT: usize = PE + 24;
    const SEC: usize = OPT + 240;
    const TABLE: usize = 0x400;
    // Non-runnable PE-shaped fixture, deliberately not a signed message.
    const SKELETON: &[u8] = &[
        0x30, 0x10, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02, 0xa0, 0x03,
        0x30, 0x01, 0x00,
    ];

    fn put16(bytes: &mut [u8], at: usize, value: u16) {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn put32(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn fixture() -> Vec<u8> {
        let mut b = vec![0u8; TABLE + 32];
        b[..2].copy_from_slice(b"MZ");
        put32(&mut b, 60, PE as u32);
        b[PE..PE + 4].copy_from_slice(b"PE\0\0");
        put16(&mut b, PE + 4, 0xaa64);
        put16(&mut b, PE + 6, 1);
        put16(&mut b, PE + 20, 240);
        put16(&mut b, OPT, 0x20b);
        put32(&mut b, OPT + 60, 0x200);
        put32(&mut b, OPT + 108, 16);
        put32(&mut b, OPT + 144, TABLE as u32);
        put32(&mut b, OPT + 148, 32);
        put32(&mut b, SEC + 16, 0x200);
        put32(&mut b, SEC + 20, 0x200);
        put32(&mut b, TABLE, (8 + SKELETON.len()) as u32);
        put16(&mut b, TABLE + 4, 0x0200);
        put16(&mut b, TABLE + 6, 0x0002);
        b[TABLE + 8..TABLE + 8 + SKELETON.len()].copy_from_slice(SKELETON);
        b
    }

    // Generate only definite, minimally encoded outer lengths. The arbitrary
    // inner bytes intentionally do not constitute a real CMS SignedData.
    fn wrap_der(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut bytes = vec![tag];
        if content.len() < 128 {
            bytes.push(content.len() as u8);
        } else {
            let encoded = content.len().to_be_bytes();
            let first = encoded.iter().position(|&n| n != 0).unwrap();
            let count = encoded.len() - first;
            bytes.push(0x80 | count as u8);
            bytes.extend_from_slice(&encoded[first..]);
        }
        bytes.extend_from_slice(content);
        bytes
    }

    fn long_container(content_len: usize) -> Vec<u8> {
        let inner = wrap_der(0x30, &vec![0; content_len]);
        let explicit = wrap_der(0xa0, &inner);
        let mut content = SIGNED_DATA_OID.to_vec();
        content.extend_from_slice(&explicit);
        wrap_der(0x30, &content)
    }

    // Only the fixture's own bytes and directory are changed.
    fn fixture_container(at: usize, container: &[u8]) -> Vec<u8> {
        let entry_length = 8 + container.len();
        let table_length = (entry_length + 7) & !7;
        let mut b = Vec::with_capacity(at + table_length + 1);
        b.extend_from_slice(&fixture());
        b.resize(at + table_length, 0);
        b[at..].fill(0);
        put32(&mut b, OPT + 144, at as u32);
        put32(&mut b, OPT + 148, table_length as u32);
        put32(&mut b, at, entry_length as u32);
        put16(&mut b, at + 4, 0x0200);
        put16(&mut b, at + 6, 0x0002);
        b[at + 8..at + 8 + container.len()].copy_from_slice(container);
        b
    }

    #[test]
    fn p11_013_embedded_shape_single_container_not_signature() {
        let mut bytes = fixture();
        assert_eq!(one_embedded_container(&bytes), Ok(SKELETON));
        put16(&mut bytes, PE + 4, 0x8664);
        assert_eq!(one_embedded_container(&bytes), Ok(SKELETON));

        let canonical = long_container(130);
        assert_eq!(canonical[0], 0x30);
        assert_eq!(canonical[1], 0x81);
        let bytes = fixture_container(TABLE, &canonical);
        assert_eq!(one_embedded_container(&bytes), Ok(canonical.as_slice()));
    }

    #[test]
    fn p11_013_embedded_shape_rejects_bad_bounds_and_absent_table() {
        let mut unsigned = fixture();
        unsigned.truncate(TABLE);
        put32(&mut unsigned, OPT + 144, 0);
        put32(&mut unsigned, OPT + 148, 0);
        assert_eq!(one_embedded_container(&unsigned), Err(Refusal::Unsigned));

        for (at, value, reason) in [
            (60, u32::MAX, Refusal::Pe),
            (OPT + 108, 4, Refusal::Table),
            (OPT + 144, 0, Refusal::Table),
            (OPT + 144, TABLE as u32 + 1, Refusal::Table),
            (OPT + 144, u32::MAX, Refusal::Table),
            (OPT + 148, 0, Refusal::Table),
            (OPT + 148, 31, Refusal::Table),
            (OPT + 148, u32::MAX, Refusal::Table),
            (SEC + 16, 0x201, Refusal::Table),
            (SEC + 20, 0x100, Refusal::Table),
        ] {
            let mut bytes = fixture();
            put32(&mut bytes, at, value);
            assert_eq!(one_embedded_container(&bytes), Err(reason));
        }
        for (at, value) in [(PE + 4, 0x14c), (PE + 4, 0xffff), (OPT, 0x10b)] {
            let mut bytes = fixture();
            put16(&mut bytes, at, value);
            assert_eq!(one_embedded_container(&bytes), Err(Refusal::Pe));
        }

        let bytes = fixture();
        for (end, reason) in [
            (0, Refusal::Pe),
            (63, Refusal::Pe),
            (PE + 20, Refusal::Pe),
            (OPT + 151, Refusal::Bounds),
            (TABLE + 7, Refusal::Table),
            (bytes.len() - 1, Refusal::Table),
        ] {
            assert_eq!(one_embedded_container(&bytes[..end]), Err(reason));
        }
    }

    #[test]
    fn p11_013_embedded_shape_rejects_multiple_entries_and_invalid_padding() {
        let mut bytes = fixture();
        // Two complete structurally shaped containers; no signature claims.
        let second = bytes[TABLE..].to_vec();
        bytes.extend_from_slice(&second);
        put32(&mut bytes, OPT + 148, 64);
        assert_eq!(one_embedded_container(&bytes), Err(Refusal::Multiplicity));

        let mut bytes = fixture();
        bytes[TABLE + 31] = 1;
        assert_eq!(one_embedded_container(&bytes), Err(Refusal::Entry));

        for value in [0, 7, 8, 33, u32::MAX] {
            let mut bytes = fixture();
            put32(&mut bytes, TABLE, value);
            assert_eq!(one_embedded_container(&bytes), Err(Refusal::Entry));
        }
        for (at, value) in [(TABLE + 4, 0x0100), (TABLE + 6, 1)] {
            let mut bytes = fixture();
            put16(&mut bytes, at, value);
            assert_eq!(one_embedded_container(&bytes), Err(Refusal::Entry));
        }

        // If dwLength includes its zero alignment bytes, a total of six
        // internal zeros is permitted by this structural subset.
        let mut bytes = fixture();
        put32(&mut bytes, TABLE, 32);
        assert_eq!(one_embedded_container(&bytes), Ok(SKELETON));
        bytes[TABLE + 26] = 1;
        assert_eq!(one_embedded_container(&bytes), Err(Refusal::Shape));

        let mut bytes = fixture();
        bytes.resize(TABLE + 40, 0);
        put32(&mut bytes, OPT + 148, 40);
        put32(&mut bytes, TABLE, 40);
        assert_eq!(one_embedded_container(&bytes), Err(Refusal::Shape));
    }

    #[test]
    fn p11_013_embedded_shape_rejects_outer_der_ambiguity() {
        for (at, value) in [
            (TABLE + 8, 0x31),
            (TABLE + 9, 0x80),  // indefinite length
            (TABLE + 9, 0x81),  // noncanonical/truncated long form
            (TABLE + 9, 0x7f),  // out of bounds
            (TABLE + 20, 0x03), // different OID
            (TABLE + 21, 0xa1), // different explicit wrapper
        ] {
            let mut bytes = fixture();
            bytes[at] = value;
            assert_eq!(one_embedded_container(&bytes), Err(Refusal::Shape));
        }
    }

    #[test]
    fn p11_013_embedded_shape_section_ranges_are_disjoint() {
        let mut bytes = fixture();
        put16(&mut bytes, PE + 6, 2);
        put32(&mut bytes, SEC + 40 + 16, 0x100);
        put32(&mut bytes, SEC + 40 + 20, 0x300);
        // Both raw sections are within bounds and before the table, but overlap.
        assert_eq!(one_embedded_container(&bytes), Err(Refusal::Table));
        put32(&mut bytes, SEC + 16, 0x100);
        // Adjacent, nonoverlapping ranges are admitted structurally.
        assert_eq!(one_embedded_container(&bytes), Ok(SKELETON));
    }

    #[test]
    fn p11_013_embedded_shape_exact_caps_and_one_over() {
        {
            // One controlled 32 MiB+1 allocation (no clone).
            let mut bytes = fixture_container(MAX_PE - 32, SKELETON);
            assert_eq!(bytes.len(), MAX_PE);
            assert_eq!(one_embedded_container(&bytes), Ok(SKELETON));
            bytes.push(0);
            assert_eq!(one_embedded_container(&bytes), Err(Refusal::Pe));
        }

        // For this fixture the outer, normalized long-length headers and
        // WIN_CERTIFICATE contribute 34 bytes; the table reaches 1 MiB.
        let canonical = long_container(MAX_EMBEDDED - 34);
        let mut bytes = fixture_container(TABLE, &canonical);
        assert_eq!(bytes.len() - TABLE, MAX_EMBEDDED);
        assert_eq!(one_embedded_container(&bytes), Ok(canonical.as_slice()));
        bytes.resize(bytes.len() + 8, 0);
        put32(&mut bytes, OPT + 148, (MAX_EMBEDDED + 8) as u32);
        assert_eq!(one_embedded_container(&bytes), Err(Refusal::Table));
    }
}
