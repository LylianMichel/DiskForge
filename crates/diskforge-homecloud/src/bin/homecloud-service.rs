//! Explicit administrative entry point for the optional Linux service.
//! No listener, desktop startup hook or implicit credentials in this tranche.
#[cfg(target_os = "linux")]
mod local {
    use diskforge_domain::homecloud::contract::{AccountId, DisplayName};
    use diskforge_homecloud::durable::{DurableError, DurableService};
    use std::{
        ffi::OsString,
        io::{IsTerminal, Read},
        path::Path,
    };
    use zeroize::Zeroizing;

    fn next_text(value: &OsString) -> Result<&str, ()> {
        value.to_str().ok_or(())
    }
    fn password_from_pipe() -> Result<Zeroizing<Vec<u8>>, ()> {
        // No password argument, environment variable, terminal echo, or prompt.
        // Operator supplies it through a private anonymous pipe and closes stdin.
        let stdin = std::io::stdin();
        if stdin.is_terminal() {
            return Err(());
        }
        let mut bytes = Zeroizing::new(Vec::new());
        stdin
            .lock()
            .take(130)
            .read_to_end(&mut bytes)
            .map_err(|_| ())?;
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
        }
        if !(12..=128).contains(&bytes.len()) || std::str::from_utf8(&bytes).is_err() {
            return Err(());
        }
        Ok(bytes)
    }
    fn refuse(_error: DurableError) -> () {}
    pub fn run(args: Vec<OsString>) -> Result<&'static str, ()> {
        let kind = next_text(args.first().ok_or(())?)?;
        match (kind, args.len()) {
            ("init", 2) => {
                DurableService::initialize(Path::new(&args[1])).map_err(refuse)?;
                Ok("HomeCloud private store initialized.")
            }
            ("provision", 5) => {
                let root = Path::new(&args[1]);
                let account = AccountId::new(next_text(&args[2])?).map_err(|_| ())?;
                let label = DisplayName::new(next_text(&args[3])?).map_err(|_| ())?;
                let quota = next_text(&args[4])?.parse::<u64>().map_err(|_| ())?;
                // Read before opening the root to avoid holding the lock
                // while the external operator is preparing the secret.
                let password = password_from_pipe()?;
                let mut store = DurableService::reopen(root).map_err(refuse)?;
                store
                    .provision_account(&account, &password, &label, quota)
                    .map_err(refuse)?;
                Ok("HomeCloud account explicitly provisioned.")
            }
            #[cfg(feature = "loopback-server")]
            ("serve", 4) => {
                let store = DurableService::reopen(Path::new(&args[1])).map_err(refuse)?;
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .map_err(|_| ())?;
                runtime.block_on(async {
                    let server = diskforge_homecloud::loopback::LoopbackServer::bind(
                        store,
                        Path::new(&args[2]),
                        Path::new(&args[3]),
                    )
                    .await
                    .map_err(|_| ())?;
                    // Only the ephemeral loopback socket address is printed.
                    println!("HomeCloud HTTPS loopback: https://{}", server.address());
                    let (tx, rx) = tokio::sync::oneshot::channel();
                    let signal = tokio::spawn(async move {
                        let _ = tokio::signal::ctrl_c().await;
                        let _ = tx.send(());
                    });
                    let result = server.serve(rx).await.map_err(|_| ());
                    signal.abort();
                    result
                })?;
                Ok("HomeCloud HTTPS loopback stopped.")
            }
            ("check", 2) => {
                DurableService::reopen(Path::new(&args[1])).map_err(refuse)?;
                Ok("HomeCloud private store reopened and verified.")
            }
            _ => Err(()),
        }
    }
}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    // Diagnostic output is static. No user arguments, path, credential, token,
    // underlying SQLite exception, or key bytes are printed.
    match local::run(std::env::args_os().skip(1).collect()) {
        Ok(message) => {
            println!("{message}");
            std::process::ExitCode::SUCCESS
        }
        Err(()) => {
            eprintln!("HomeCloud command refused or unavailable. Commands: init ROOT | provision ROOT ACCOUNT LABEL QUOTA_BYTES (password via private stdin pipe) | check ROOT");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() -> std::process::ExitCode {
    eprintln!("HomeCloud server administration is not supported on this platform.");
    std::process::ExitCode::FAILURE
}
