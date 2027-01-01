//! Tests of the commands that `op_read` and `op_inject` start, and of the
//! runs of `op inject` against fake programs. The tests in
//! `tests/one_password.rs` run `op read` against fake `op` programs through
//! the public resolver.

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

    use super::super::{ERROR_LIMIT, OpAuth, OpRun, op_inject};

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
        let run = op_inject(
            &program,
            template.clone(),
            1,
            &OpAuth::default(),
            Instant::now() + PATIENT,
        )
        .unwrap();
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
        let run = op_inject(
            &program,
            template,
            1,
            &OpAuth::default(),
            Instant::now() + PATIENT,
        )
        .unwrap();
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
        let run = op_inject(
            &program,
            String::new(),
            1,
            &OpAuth::default(),
            Instant::now() + PATIENT,
        )
        .unwrap();
        assert!(matches!(run, OpRun::NotStarted(_)));
    }

    #[test]
    fn a_program_that_exists_is_started() {
        let directory = tempfile::tempdir().unwrap();
        let program = fake(directory.path(), "op", "cat > /dev/null; printf 'ran'");
        let run = op_inject(
            &program,
            String::new(),
            1,
            &OpAuth::default(),
            Instant::now() + PATIENT,
        )
        .unwrap();
        assert!(matches!(run, OpRun::Printed(_)));
    }
}
