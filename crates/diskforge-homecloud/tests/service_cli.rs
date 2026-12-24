#![cfg(target_os = "linux")]
use diskforge_domain::homecloud::contract::AccountId;
use diskforge_homecloud::durable::DurableService;
use std::{
    fs,
    io::Write,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "df-homecloud-cli-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
    fn cli(&self, command: &str, tail: &[&str], secret: Option<&[u8]>) -> std::process::Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_homecloud-service"));
        c.arg(command)
            .arg(&self.0)
            .args(tail)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(bytes) = secret {
            let mut child = c.stdin(Stdio::piped()).spawn().unwrap();
            child.stdin.take().unwrap().write_all(bytes).unwrap();
            child.wait_with_output().unwrap()
        } else {
            c.stdin(Stdio::null()).output().unwrap()
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const PASSWORD: &[u8] = b"fixture-only-cli-A-password";
const PASSWORD_B: &[u8] = b"fixture-only-cli-B-password";

#[test]
fn actual_binary_provisions_separate_accounts_without_logging_secrets() {
    let root = Fixture::new();
    assert!(root.cli("init", &[], None).status.success());
    assert!(!root.cli("init", &[], None).status.success());
    for (name, secret) in [("fixture-a", PASSWORD), ("fixture-b", PASSWORD_B)] {
        let out = root.cli("provision", &[name, name, "64"], Some(secret));
        assert!(out.status.success());
        for actual in [out.stdout, out.stderr] {
            assert!(!actual.windows(secret.len()).any(|x| x == secret));
            assert!(!actual.windows(name.len()).any(|x| x == name.as_bytes()));
        }
    }
    assert!(root.cli("check", &[], None).status.success());
    assert!(!root
        .cli(
            "provision",
            &["fixture-a", "duplicate", "64"],
            Some(PASSWORD_B)
        )
        .status
        .success());
    let mut store = DurableService::reopen(&root.0).unwrap();
    let a = AccountId::new("fixture-a").unwrap();
    let b = AccountId::new("fixture-b").unwrap();
    let ta = store.service().login(&a, PASSWORD).unwrap();
    let tb = store.service().login(&b, PASSWORD_B).unwrap();
    let folder_a = store.service().roots(ta.bearer()).unwrap()[0].id.clone();
    assert!(store.service().files(tb.bearer(), &folder_a).is_err());
    assert!(store.service().login(&a, PASSWORD_B).is_err());
}

#[test]
fn refuses_missing_password_extra_argument_and_unknown_network_command() {
    let root = Fixture::new();
    assert!(root.cli("init", &[], None).status.success());
    assert!(!root
        .cli("provision", &["fixture-a", "root", "64"], None)
        .status
        .success());
    assert!(!root
        .cli(
            "provision",
            &["fixture-a", "root", "64", "not-an-accepted-argument"],
            None
        )
        .status
        .success());
    assert!(!root.cli("serve", &["0.0.0.0"], None).status.success());
    let mut store = DurableService::reopen(&root.0).unwrap();
    assert!(store
        .service()
        .login(&AccountId::new("fixture-a").unwrap(), PASSWORD)
        .is_err());
}
