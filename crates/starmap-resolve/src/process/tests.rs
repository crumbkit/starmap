//! Tests of the commands that `op_read` and `op_inject` start, and of the
//! runs of `op inject` and `starmap agent start` against fake programs. The
//! tests in `tests/one_password.rs` run `op read` against fake `op`
//! programs through the public resolver.

#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: these tests use the file system, the clock or sockets themselves, as the rule lets a test do"
)]

use std::path::Path;

use super::{inject_command, read_command};

#[test]
fn the_command_sets_and_removes_no_variable_of_the_inherited_environment() {
    let command = read_command(Path::new("/opt/op"), "op://Personal/shelf mirror/token");
    assert_eq!(command.get_envs().count(), 0);
}

#[test]
fn the_inject_command_takes_no_reference_as_an_argument_and_sets_no_variable() {
    let command = inject_command(Path::new("/opt/op"));
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args, ["inject"]);
    assert_eq!(command.get_envs().count(), 0);
}

#[cfg(unix)]
mod runs {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use super::super::{ERROR_LIMIT, OpRun, op_inject};

    /// A deadline far enough away that only a fake that never ends reaches
    /// it.
    const PATIENT: Duration = Duration::from_secs(60);

    /// Writes a POSIX `sh` script whose body is `script` as the program
    /// `name` in `directory`, with `{dir}` replaced by the directory, and
    /// returns its path.
    pub(super) fn fake(directory: &Path, name: &str, script: &str) -> PathBuf {
        let program = directory.join(name);
        let script = script.replace("{dir}", directory.to_str().unwrap());
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    #[test]
    fn op_inject_delivers_the_template_on_standard_input() {
        let directory = tempfile::tempdir().unwrap();
        let program = fake(
            directory.path(),
            "op",
            "cat > '{dir}/template'; printf 'done'",
        );
        let template = "A={{ op://Personal/shelf/token }}\n".to_owned();
        let run = op_inject(&program, template.clone(), 1, Instant::now() + PATIENT).unwrap();
        let OpRun::Printed(output) = run else {
            panic!("op inject did not print");
        };
        assert_eq!(output.as_slice(), b"done");
        let read = fs::read_to_string(directory.path().join("template")).unwrap();
        assert_eq!(read, template);
    }

    #[test]
    fn op_inject_that_exits_without_reading_fails_with_its_status_and_a_capped_message() {
        let directory = tempfile::tempdir().unwrap();
        let program = fake(
            directory.path(),
            "op",
            "head -c 40000 /dev/zero | tr '\\000' x >&2; echo ' [ERROR] last' >&2; exit 4",
        );
        // A template larger than a pipe's buffer, so a writer that waited
        // for op to read it would hold the run.
        let template = "x".repeat(1 << 20);
        let run = op_inject(&program, template, 1, Instant::now() + PATIENT).unwrap();
        let OpRun::Failed { status, message } = run else {
            panic!("op inject did not fail");
        };
        assert_eq!(status.code(), Some(4));
        assert!(message.len() <= ERROR_LIMIT, "{}", message.len());
        assert!(message.ends_with("[ERROR] last\n"), "{message:?}");
    }

    #[test]
    fn a_program_that_does_not_exist_is_not_started() {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("no-such-op");
        let run = op_inject(&program, String::new(), 1, Instant::now() + PATIENT).unwrap();
        assert!(matches!(run, OpRun::NotStarted(_)));
    }

    #[test]
    fn a_program_that_exists_is_started() {
        let directory = tempfile::tempdir().unwrap();
        let program = fake(directory.path(), "op", "cat > /dev/null; printf 'ran'");
        let run = op_inject(&program, String::new(), 1, Instant::now() + PATIENT).unwrap();
        assert!(matches!(run, OpRun::Printed(_)));
    }
}

#[cfg(all(unix, feature = "agent"))]
mod agent {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::super::agent_start;
    use super::runs::fake;

    /// Returns true once `path` exists, and false when it does not after
    /// `wait`.
    #[expect(
        clippy::disallowed_methods,
        reason = "the test waits for the detached agent to write its file"
    )]
    fn appears(path: &Path, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while Instant::now() < until {
            if path.exists() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        path.exists()
    }

    #[test]
    fn an_agent_that_left_the_starter_s_group_survives_agent_start() {
        let directory = tempfile::tempdir().unwrap();
        // The agent's stand-in leaves the starter's group with setsid and
        // says so with the file `ready`, which the starter waits for as
        // `starmap agent start` waits for the agent to answer. It then
        // waits past the moment the starter exits and its group is
        // stopped, and writes the file `survived`.
        let program = fake(
            directory.path(),
            "starmap",
            r#"/usr/bin/perl -MPOSIX -e 'POSIX::setsid() or die; open(my $r, ">", "$ARGV[0]/ready") or die; close $r; sleep 3; open(my $s, ">", "$ARGV[0]/survived") or die' '{dir}' </dev/null >/dev/null 2>&1 &
while [ ! -e '{dir}/ready' ]; do /bin/sleep 0.05; done
exit 0"#,
        );
        agent_start(&program, &directory.path().join("socket"), &[]).unwrap();
        assert!(appears(
            &directory.path().join("survived"),
            Duration::from_secs(15)
        ));
    }

    #[test]
    fn agent_start_of_a_program_that_does_not_exist_fails() {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("no-such-starmap");
        assert!(agent_start(&program, &directory.path().join("socket"), &[]).is_err());
    }
}
