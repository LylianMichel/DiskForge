//! Registry reader: fixed local Uninstall roots, nofollow key handles and
//! only five allowlisted display values. No write APIs outside test module.
use super::*;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{
        ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS,
        ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, FILETIME,
    },
    System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryInfoKeyW, RegQueryValueExW, HKEY,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ENUMERATE_SUB_KEYS, KEY_QUERY_VALUE,
        KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_DWORD, REG_OPTION_OPEN_LINK, REG_SZ,
    },
};

const COMPONENTS: [&str; 5] = [
    "Software",
    "Microsoft",
    "Windows",
    "CurrentVersion",
    "Uninstall",
];
const MAX_NAME: usize = 256;
const MAX_VALUE: usize = MAX_TEXT_BYTES * 2 + 2;
const READ_ACCESS: u32 = KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum OpenFailure {
    Missing,
    Denied,
    Refused,
    Unavailable,
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        // Only handles returned by RegOpenKeyExW/fixture create; never close
        // the predefined HKCU/HKLM pseudo-handles.
        unsafe { RegCloseKey(self.0) };
    }
}

fn open_child(parent: HKEY, name: &str, view: u32) -> Result<Key, OpenFailure> {
    if !safe_subkey(name) {
        return Err(OpenFailure::Refused);
    }
    let name = wide(name);
    let mut result = null_mut();
    // SAFETY: parent is an owned or predefined local registry handle;
    // fixed UTF-16 NUL string, single child component, nofollow option,
    // initialized output; only query/enumerate rights and one view flag.
    let status = unsafe {
        RegOpenKeyExW(
            parent,
            name.as_ptr(),
            REG_OPTION_OPEN_LINK,
            READ_ACCESS | view,
            &mut result,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => return Err(OpenFailure::Missing),
        ERROR_ACCESS_DENIED => return Err(OpenFailure::Denied),
        ERROR_SUCCESS if !result.is_null() => {}
        _ => return Err(OpenFailure::Unavailable),
    }
    let owned = Key(result);
    // OPEN_LINK opens the link source, not its target. Reject any marker
    // presence or error, without reading its value or following the link.
    let marker = wide("SymbolicLinkValue");
    let mut bytes = 0;
    let status = unsafe {
        RegQueryValueExW(
            owned.0,
            marker.as_ptr(),
            null(),
            null_mut(),
            null_mut(),
            &mut bytes,
        )
    };
    if status != ERROR_FILE_NOT_FOUND {
        return Err(OpenFailure::Refused);
    }
    Ok(owned)
}

fn open_source(source: InventorySource) -> Result<(Key, u32), OpenFailure> {
    let (root, view) = match source {
        MACHINE64 => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        MACHINE32 => (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
        USER64 => (HKEY_CURRENT_USER, KEY_WOW64_64KEY),
        _ => return Err(OpenFailure::Refused),
    };
    let mut current = open_child(root, COMPONENTS[0], view)?;
    for segment in COMPONENTS.iter().skip(1) {
        current = open_child(current.0, segment, view)?;
    }
    Ok((current, view))
}

enum Enumerated {
    Name(String),
    Skip,
    End,
    Failed,
}
fn enumerate(key: &Key, index: u32) -> Enumerated {
    let mut name = [0u16; MAX_NAME];
    let mut len = name.len() as u32;
    // SAFETY: bounded UTF-16 writable buffer, length in WCHARs, null
    // optional outputs. Only child names, no recursive traversal.
    let status = unsafe {
        RegEnumKeyExW(
            key.0,
            index,
            name.as_mut_ptr(),
            &mut len,
            null(),
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    if status == ERROR_NO_MORE_ITEMS {
        return Enumerated::End;
    }
    if status == ERROR_MORE_DATA {
        return Enumerated::Skip;
    }
    if status != ERROR_SUCCESS {
        return Enumerated::Failed;
    }
    let len = len as usize;
    if len == 0 || len >= name.len() || name[len] != 0 || name[..len].contains(&0) {
        return Enumerated::Skip;
    }
    match String::from_utf16(&name[..len]) {
        Ok(value) if safe_subkey(&value) => Enumerated::Name(value),
        _ => Enumerated::Skip,
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Stamp {
    subkeys: u32,
    values: u32,
    last_write: (u32, u32),
}
fn stamp(key: &Key) -> Option<Stamp> {
    let mut subkeys = 0;
    let mut values = 0;
    let mut time = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    // SAFETY: bounded local output counters and FILETIME, all other
    // parameters null. No registry contents or security descriptor read.
    let status = unsafe {
        RegQueryInfoKeyW(
            key.0,
            null_mut(),
            null_mut(),
            null(),
            &mut subkeys,
            null_mut(),
            null_mut(),
            &mut values,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut time,
        )
    };
    (status == ERROR_SUCCESS).then_some(Stamp {
        subkeys,
        values,
        last_write: (time.dwHighDateTime, time.dwLowDateTime),
    })
}
fn value(key: &Key, field: Field) -> Result<Option<RawValue>, ()> {
    let name = wide(field.name());
    let mut raw = [0u8; MAX_VALUE];
    let mut size = raw.len() as u32;
    let mut kind = 0;
    // SAFETY: allowlisted fixed value name, bounded buffer, no expansion or
    // resource resolution. Never query installation path or command strings.
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            null(),
            &mut kind,
            raw.as_mut_ptr(),
            &mut size,
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != ERROR_SUCCESS || size as usize > raw.len() {
        return Err(());
    }
    let bytes = &raw[..size as usize];
    Ok(Some(match kind {
        REG_SZ => RawValue::Text(bytes.to_vec()),
        REG_DWORD => RawValue::Dword(bytes.to_vec()),
        _ => RawValue::Other,
    }))
}
fn observation(root: &Key, view: u32, name: String) -> (Option<AppObservation>, bool) {
    let Ok(child) = open_child(root.0, &name, view) else {
        return (None, false);
    };
    let Some(before) = stamp(&child) else {
        return (None, false);
    };
    let result = row_from_values(name, |field| value(&child, field));
    if stamp(&child) != Some(before) {
        return (None, false);
    }
    result
}

fn read_root(
    source: InventorySource,
    root: &Key,
    view: u32,
    budget: &mut Budget<'_>,
) -> (SourceBatch, usize) {
    let before = stamp(root);
    let mut batch = SourceBatch {
        source,
        status: SourceStatus::Observed,
        observations: Vec::new(),
    };
    if before.is_none() {
        batch.status = SourceStatus::Partial;
        return (batch, 0);
    }
    let mut index = 0u32;
    let mut omitted = 0usize;
    loop {
        if !budget.available() {
            batch.status = SourceStatus::Partial;
            break;
        }
        match enumerate(root, index) {
            Enumerated::End => break,
            Enumerated::Failed => {
                batch.status = SourceStatus::Partial;
                break;
            }
            Enumerated::Skip => {
                if !budget.count() {
                    batch.status = SourceStatus::Partial;
                    break;
                }
                omitted += 1;
                batch.status = SourceStatus::Partial;
            }
            Enumerated::Name(name) => {
                if !budget.count() {
                    batch.status = SourceStatus::Partial;
                    break;
                }
                let (row, valid) = observation(root, view, name);
                if let Some(row) = row {
                    batch.observations.push(row);
                }
                if !valid {
                    omitted += 1;
                    batch.status = SourceStatus::Partial;
                }
            }
        }
        index += 1;
    }
    if before != stamp(root) || before.is_some_and(|s| index != s.subkeys) {
        // Registry is not an atomic snapshot. Conflicts/changes are explicit.
        batch.status = SourceStatus::Partial;
    }
    (batch, omitted)
}

pub(super) fn observe_source(
    source: InventorySource,
    budget: &mut Budget<'_>,
) -> (SourceBatch, usize) {
    if !budget.available() {
        return (
            SourceBatch {
                source,
                status: SourceStatus::Partial,
                observations: Vec::new(),
            },
            0,
        );
    }
    match open_source(source) {
        Ok((root, view)) => read_root(source, &root, view, budget),
        Err(error) => (
            SourceBatch {
                source,
                status: match error {
                    OpenFailure::Missing => SourceStatus::NotPresent,
                    OpenFailure::Denied => SourceStatus::AccessDenied,
                    _ => SourceStatus::Partial,
                },
                observations: Vec::new(),
            },
            0,
        ),
    }
}

#[cfg(test)]
mod hosted_fixture;
