//! Tests that a run of `op` which the deadline, the output limit or its own
//! exit ends leaves no process that `op` started still running. Each fake
//! `op` starts `sleep 300` in the background, which inherits its standard
//! output, and writes that process's id to the file `pid`.

#![expect(
    clippy::unwrap_used,
    reason = "a helper that meets a broken fixture fails the test"
)]

use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use starmap_resolve::SecretError;

use super::{PATIENT, fake_op, read, text};

/// The script line that starts the descendant and records its id.
const DESCENDANT: &str = "sleep 300 & echo $! > '{dir}/pid'";

/// How long a test waits for a stopped process to disappear.
const SETTLE: Duration = Duration::from_secs(5);

/// Returns true once no process has the id that the fake `program` wrote,
/// and false when one still runs after [`SETTLE`]. A killed process can
/// stay a zombie until its new parent reaps it, so the check repeats.
#[expect(
    clippy::disallowed_methods,
    reason = "the test asks kill(1) whether a process still exists, and waits between checks"
)]
fn descendant_gone(program: &Path) -> bool {
    let pid = fs::read_to_string(program.with_file_name("pid")).unwrap();
    let pid = pid.trim();
    let until = Instant::now() + SETTLE;
    loop {
        let alive = Command::new("kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        if !alive {
            return true;
        }
        if Instant::now() > until {
            // Leave no process behind the failed test.
            let _ = Command::new("kill").args(["-9", pid]).status();
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn op_read_past_the_deadline_stops_the_process_that_op_started() {
    let program = fake_op("deadline-descendant", &format!("{DESCENDANT}; sleep 300"));
    let error = read(program.clone(), Instant::now() + Duration::from_secs(1)).unwrap_err();
    assert!(matches!(error, SecretError::Deadline), "{error:?}");
    assert!(descendant_gone(&program));
}

#[test]
fn op_read_that_prints_a_value_and_exits_before_the_deadline_returns_the_value() {
    let program = fake_op("deadline-twin", "printf 'value'");
    let secret = read(program, Instant::now() + PATIENT).unwrap();
    assert_eq!(text(&secret), "value");
}

#[test]
fn output_one_byte_over_the_limit_stops_the_process_that_op_started() {
    let program = fake_op(
        "limit-descendant",
        &format!("{DESCENDANT}; head -c 65537 /dev/zero; sleep 300"),
    );
    let error = read(program.clone(), Instant::now() + PATIENT).unwrap_err();
    let SecretError::Program(error) = error else {
        panic!("{error:?}");
    };
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(descendant_gone(&program));
}

#[test]
fn output_of_exactly_the_limit_is_returned_whole() {
    let program = fake_op("limit-twin", "head -c 65536 /dev/zero");
    let secret = read(program, Instant::now() + PATIENT).unwrap();
    assert_eq!(text(&secret).len(), 65_536);
}

#[test]
fn op_that_exits_while_its_descendant_holds_the_output_returns_long_before_the_deadline() {
    let program = fake_op("exit-descendant", &format!("{DESCENDANT}; printf 'value'"));
    let started = Instant::now();
    let secret = read(program.clone(), Instant::now() + Duration::from_secs(30)).unwrap();
    // The run waits about two seconds after op exits; 10 s leaves room for
    // a loaded machine and stays far under the 30 s deadline.
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(text(&secret), "value");
    assert!(descendant_gone(&program));
}

#[test]
fn op_read_gives_op_an_empty_standard_input() {
    let program = fake_op(
        "empty-input",
        "if read line; then printf 'read a line'; else printf 'empty'; fi",
    );
    let secret = read(program, Instant::now() + PATIENT).unwrap();
    assert_eq!(text(&secret), "empty");
}
