//! An end-to-end test that SIGINT sent to `starmap run` while it reads a
//! secret stops the fake `op` and every process that `op` started. The fake
//! `op` is first on `PATH`, and the run has fresh `HOME`, `TMPDIR` and state
//! directories. No test runs the real 1Password CLI.

#![cfg(unix)]
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::unwrap_used,
    reason = "BASE-5: these tests use the file system, the clock or sockets themselves, as the rule lets a test do; the test starts starmap, signals it with kill(1) and waits for files and processes, and a broken fixture fails it"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tempfile::TempDir;

/// The spec of the test: one secret, which `op read` reads.
const SPEC: &str = r#"
[variables.SHELF_MIRROR_TOKEN]
purpose = "The token shelf sends to the catalogue mirror."
type = "string"
unset = "required"
show = "withheld"
source = "secret"
bind = { one-password = "op://Personal/shelf-mirror/token" }
"#;

/// How long the test waits for a file to appear or a process to end.
const SETTLE: Duration = Duration::from_secs(10);

/// The directories of one run: the fake `op`, the checkout, and the run's
/// home, temporary and state directories.
struct Places {
    fake: TempDir,
    checkout: TempDir,
    home: TempDir,
    tmp: TempDir,
    state: TempDir,
}

impl Places {
    /// Writes a fake `op` whose body is `script`, with `{dir}` replaced by
    /// its directory, and a checkout that declares [`SPEC`].
    fn new(script: &str) -> Self {
        let places = Self {
            fake: tempfile::tempdir().unwrap(),
            checkout: tempfile::tempdir().unwrap(),
            home: tempfile::tempdir().unwrap(),
            tmp: tempfile::tempdir().unwrap(),
            state: tempfile::tempdir().unwrap(),
        };
        let dir = places.fake.path().display().to_string();
        let program = places.fake.path().join("op");
        fs::write(
            &program,
            format!("#!/bin/sh\n{}\n", script.replace("{dir}", &dir)),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(places.checkout.path().join("starmap.toml"), SPEC).unwrap();
        places
    }

    /// Starts `starmap run` with `program` as the program to run.
    fn start(&self, program: &str) -> Child {
        Command::new(env!("CARGO_BIN_EXE_starmap"))
            .args(["run", "--no-input", "--", "sh", "-c", program])
            .current_dir(self.checkout.path())
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.fake.path().display()),
            )
            .env("HOME", self.home.path())
            .env("TMPDIR", self.tmp.path())
            .env("XDG_STATE_HOME", self.state.path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// Returns the process id that the fake wrote to the file `name`, once
    /// the file holds a line.
    fn pid(&self, name: &str) -> String {
        let path = self.fake.path().join(name);
        let until = Instant::now() + SETTLE;
        loop {
            if let Ok(text) = fs::read_to_string(&path)
                && text.ends_with('\n')
            {
                return text.trim().to_owned();
            }
            assert!(Instant::now() < until, "the fake wrote no {name}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Returns true when `kill -0` finds a process with id `pid`.
fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

/// Returns true once no process has the id `pid`, and false when one still
/// runs after [`SETTLE`], which it then kills.
fn gone(pid: &str) -> bool {
    let until = Instant::now() + SETTLE;
    while alive(pid) {
        if Instant::now() > until {
            let _ = Command::new("kill").args(["-9", pid]).status();
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

/// Waits for `child` to exit within [`SETTLE`], and kills it otherwise.
fn ended(child: &mut Child) -> bool {
    let until = Instant::now() + SETTLE;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > until {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

#[test]
fn sigint_to_starmap_run_during_a_lookup_stops_op_and_the_process_it_started() {
    let places =
        Places::new("echo $$ > '{dir}/op-pid'\nsleep 300 &\necho $! > '{dir}/pid'\nsleep 300");
    let mut starmap = places.start("true");
    let op = places.pid("op-pid");
    let descendant = places.pid("pid");
    let sent = Command::new("kill")
        .args(["-INT", &starmap.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    assert!(ended(&mut starmap), "starmap did not end on SIGINT");
    assert!(gone(&op), "op still runs");
    assert!(gone(&descendant), "the process op started still runs");
}

#[test]
fn starmap_run_without_a_signal_reads_the_secret_and_runs_the_program() {
    let places = Places::new("printf 'token'");
    let starmap = places.start(r#"printf '%s' "${#SHELF_MIRROR_TOKEN}""#);
    let output = starmap.wait_with_output().unwrap();
    assert!(output.status.success(), "{:?}", output.status);
    assert_eq!(output.stdout, b"5");
}
