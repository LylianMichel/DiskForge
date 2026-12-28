//! Hosted-Windows test-only association observation. No execution, file open,
//! signature check, path export, registry modification or runtime authority.
//! Every outcome remains blocked; strings obtained from the OS are untrusted.

use crate::fileforge::association_policy::{
    evaluate, AssociationRefusal, Observation, ObservedString, Presence,
};
use std::{env, io::Write, ptr::null_mut};
use windows_sys::Win32::UI::Shell::{
    AssocQueryStringW, ASSOCF_IGNOREBASECLASS, ASSOCF_INIT_IGNOREUNKNOWN, ASSOCF_NOFIXUPS,
    ASSOCF_NOTRUNCATE, ASSOCSTR, ASSOCSTR_APPID, ASSOCSTR_COMMAND, ASSOCSTR_DDEAPPLICATION,
    ASSOCSTR_DDECOMMAND, ASSOCSTR_DDEIFEXEC, ASSOCSTR_DDETOPIC, ASSOCSTR_DELEGATEEXECUTE,
    ASSOCSTR_DROPTARGET, ASSOCSTR_EXECUTABLE,
};

const FLAGS: u32 =
    ASSOCF_NOFIXUPS | ASSOCF_NOTRUNCATE | ASSOCF_INIT_IGNOREUNKNOWN | ASSOCF_IGNOREBASECLASS;
const MAX_WIDE: u32 = 4096;
const TXT: [u16; 5] = [46, 116, 120, 116, 0];
const OPEN: [u16; 5] = [111, 112, 101, 110, 0];
const NO_ASSOCIATION: i32 = 0x80070483u32 as i32;

fn size_probe(kind: ASSOCSTR, calls: &mut usize) -> (i32, u32) {
    let mut size = 0;
    *calls += 1;
    // Fixed extension and verb, no VERIFY, REMAPRUNDLL, protocol, default
    // folder/star or repair flags. No registry key writes or executable open.
    let result = unsafe {
        AssocQueryStringW(
            FLAGS,
            kind,
            TXT.as_ptr(),
            OPEN.as_ptr(),
            null_mut(),
            &mut size,
        )
    };
    (result, size)
}

fn query_string(kind: ASSOCSTR, calls: &mut usize) -> ObservedString {
    let (result, size) = size_probe(kind, calls);
    if result == NO_ASSOCIATION {
        return ObservedString::Absent;
    }
    // With a null buffer, documented HRESULT is S_FALSE and exact size.
    if result != 1 || !(2..=MAX_WIDE).contains(&size) {
        return ObservedString::Unknown;
    }
    let mut output = vec![0u16; size as usize];
    let mut actual = size;
    *calls += 1;
    let result = unsafe {
        AssocQueryStringW(
            FLAGS,
            kind,
            TXT.as_ptr(),
            OPEN.as_ptr(),
            output.as_mut_ptr(),
            &mut actual,
        )
    };
    if result != 0 || actual == 0 || actual > size {
        return ObservedString::Unknown;
    }
    let Some(end) = output.iter().position(|unit| *unit == 0) else {
        return ObservedString::Unknown;
    };
    if end == 0 || output[end..].iter().any(|unit| *unit != 0) {
        return ObservedString::Unknown;
    }
    // Never use an ambiguous partial result, including one where the actual
    // length does not match the observed terminator.
    if actual as usize != end && actual as usize != end + 1 {
        return ObservedString::Unknown;
    }
    match String::from_utf16(&output[..end]) {
        Ok(value) => ObservedString::Value(value),
        Err(_) => ObservedString::Unknown,
    }
}

fn probe_indirection(kind: ASSOCSTR, calls: &mut usize) -> Presence {
    let (result, size) = size_probe(kind, calls);
    // Presence only: DDE/COM/AppID data is never retrieved or parsed.
    if result == 1 && size > 1 {
        Presence::Present
    } else if result == NO_ASSOCIATION {
        Presence::Absent
    } else {
        // Do not infer absence from generic COM errors.
        Presence::Unknown
    }
}

fn observe(calls: &mut usize) -> Observation {
    let command = query_string(ASSOCSTR_COMMAND, calls);
    let executable = query_string(ASSOCSTR_EXECUTABLE, calls);
    let indirect = [
        ASSOCSTR_DELEGATEEXECUTE,
        ASSOCSTR_DROPTARGET,
        ASSOCSTR_DDECOMMAND,
        ASSOCSTR_DDEIFEXEC,
        ASSOCSTR_DDEAPPLICATION,
        ASSOCSTR_DDETOPIC,
        ASSOCSTR_APPID,
    ]
    .map(|kind| probe_indirection(kind, calls));
    Observation {
        executable,
        command,
        indirect,
    }
}

fn fixture(path: &str, command: &str) -> Observation {
    Observation {
        executable: ObservedString::Value(path.to_owned()),
        command: ObservedString::Value(command.to_owned()),
        indirect: [Presence::Absent; 7],
    }
}

#[test]
fn p11_013_association_canonical_shape_stays_blocked_without_pin() {
    let value = fixture(
        r"C:\Program Files\Fixture\reader.exe",
        r#""C:\Program Files\Fixture\reader.exe" "%1""#,
    );
    assert_eq!(
        evaluate(&value, &value),
        AssociationRefusal::NoIndependentHandlerPin
    );
    for command in [
        r#""C:\Program Files\Fixture\reader.exe" "%1" /extra"#,
        r#"reader.exe "%1""#,
        r#""C:\Program Files\Fixture\reader.exe" %1"#,
    ] {
        let mismatch = fixture(r"C:\Program Files\Fixture\reader.exe", command);
        assert_eq!(
            evaluate(&mismatch, &mismatch),
            AssociationRefusal::NonCanonicalCommand
        );
    }
    assert_eq!(
        evaluate(&value, &fixture(r"C:\Other\reader.exe", "different")),
        AssociationRefusal::Changed
    );
}

#[test]
fn p11_013_association_indirection_unknown_and_unsafe_shape_refused() {
    let mut value = fixture(r"C:\Fixture\reader.exe", r#""C:\Fixture\reader.exe" "%1""#);
    for index in 0..value.indirect.len() {
        value.indirect[index] = Presence::Present;
        assert_eq!(evaluate(&value, &value), AssociationRefusal::Delegated);
        value.indirect[index] = Presence::Unknown;
        assert_eq!(
            evaluate(&value, &value),
            AssociationRefusal::UnavailableOrUncertain
        );
        value.indirect[index] = Presence::Absent;
    }
    for path in [
        r"\\remote\share\reader.exe",
        r"\\?\C:\Fixture\reader.exe",
        r"C:reader.exe",
        r"C:\Fixture\..\reader.exe",
        r"C:\Fixture\reader.exe:alt",
        r"C:\Fixture\READER~1.EXE",
        r"C:\Fixture\reader.txt.exe",
        r"C:\Fixture\nul.exe",
        r"C:\Windows\System32\cmd.exe",
        r"%SystemRoot%\reader.exe",
        r"C:\Fixture\powershell.exe",
    ] {
        let unsafe_path = fixture(path, &format!("\"{path}\" \"%1\""));
        assert_eq!(
            evaluate(&unsafe_path, &unsafe_path),
            AssociationRefusal::AmbiguousExecutable
        );
    }
}

#[test]
fn p11_013_association_hosted_runner_observes_txt_without_activation() {
    // Real OS lookup only on the dedicated GitHub-hosted pull-request runner.
    // The local unit suite (including user PCs) must not query associations.
    let is = |name, expected| env::var(name).ok().as_deref() == Some(expected);
    if !is("GITHUB_ACTIONS", "true")
        || !is("RUNNER_ENVIRONMENT", "github-hosted")
        || !is("RUNNER_OS", "Windows")
        || !is("GITHUB_REPOSITORY", "LylianMichel/DiskForge")
        || !is("GITHUB_EVENT_NAME", "pull_request")
        || !is("GITHUB_HEAD_REF", "test/fileforge-open-association-100")
        || !is("GITHUB_BASE_REF", "dev")
    {
        let _ = writeln!(
            std::io::stderr().lock(),
            "P11_013_ASSOCIATION_OBSERVATION NOT_RUN_OUTSIDE_HOSTED_PR"
        );
        return;
    }
    let mut calls = 0;
    let first = observe(&mut calls);
    let second = observe(&mut calls);
    let blocked = evaluate(&first, &second);
    let executable_observed = matches!(first.executable, ObservedString::Value(_));
    let command_observed = matches!(first.command, ObservedString::Value(_));
    // Two snapshots, at least 9 size probes each and at most 4 bounded reads.
    assert!((18..=22).contains(&calls));
    // Static outcome and call count only. Unknown/missing/indirect is honest
    // blocked evidence, not proof the default handler was identified.
    writeln!(
        std::io::stderr().lock(),
        "P11_013_ASSOCIATION_OBSERVATION calls={calls} executable_observed={executable_observed} command_observed={command_observed} blocked={blocked:?}"
    )
    .unwrap();
}
