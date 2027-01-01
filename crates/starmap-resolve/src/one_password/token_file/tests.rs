//! Unit tests for `token_file::read_token` and service-account auth env injection.

use std::fs;
use std::time::{Duration, Instant};

use super::read_token;
use crate::process::{OpAuth, OpRun, op_read};

#[test]
fn missing_token_file_returns_none() {
    let dir = tempfile::tempdir().unwrap();
    let result = read_token(&dir.path().join("missing")).unwrap();
    assert!(result.is_none());
}

#[cfg(unix)]
#[test]
fn private_token_file_reads_trimmed_token_and_rejects_loose_mode_or_symlink() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("op-service-account-token");
    fs::write(&file, "  ops_example_token_123\n").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();

    let token = read_token(&file).unwrap().unwrap();
    assert_eq!(token.as_str(), "ops_example_token_123");

    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    let err = read_token(&file).unwrap_err();
    assert!(err.to_string().contains("chmod 600"), "{err}");

    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    let link = dir.path().join("token-link");
    symlink(&file, &link).unwrap();
    let link_err = read_token(&link).unwrap_err();
    assert!(link_err.to_string().contains("regular file"), "{link_err}");
}

#[cfg(unix)]
#[test]
fn op_auth_injects_token_and_strips_account_and_session_vars_only_for_child_op() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = tempfile::tempdir().unwrap();
    let op = dir.path().join("op");
    fs::write(
        &op,
        "#!/bin/sh\nprintf 'tok=%s acct=%s sess=%s' \"$OP_SERVICE_ACCOUNT_TOKEN\" \"$OP_ACCOUNT\" \"$OP_SESSION_my\"\n",
    )
    .unwrap();
    fs::set_permissions(&op, fs::Permissions::from_mode(0o755)).unwrap();

    let strip = vec!["OP_SESSION_my".to_owned()];
    let auth = OpAuth {
        token: Some("ops_secret_xyz"),
        strip_vars: &strip,
    };
    let run = op_read(
        &op,
        "op://dev/item/field",
        &auth,
        Instant::now() + Duration::from_secs(10),
    )
    .unwrap();
    let OpRun::Printed(out) = run else {
        panic!("expected Printed");
    };
    assert_eq!(
        String::from_utf8(out.to_vec()).unwrap(),
        "tok=ops_secret_xyz acct= sess="
    );
}
