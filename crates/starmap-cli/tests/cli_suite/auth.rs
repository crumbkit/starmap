//! End-to-end tests of `starmap auth setup`, `starmap auth status`, `starmap
//! auth remove`, and `starmap run` reading the `0600` token file.

#![cfg(test)]

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use serde_json::Value;
use snapbox::cmd::Command;
use tempfile::TempDir;

fn starmap(home: &Path) -> Command {
    Command::new(env!("CARGO_BIN_EXE_starmap"))
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env_remove("OP_SERVICE_ACCOUNT_TOKEN")
        .env_remove("OP_ACCOUNT")
}

#[test]
fn auth_status_and_remove_handle_missing_token_file() {
    let home = TempDir::new().unwrap();
    let out = starmap(home.path())
        .args(["auth", "status", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["data"]["file_exists"], false);
    assert_eq!(doc["data"]["active_source"], "interactive");

    let out = starmap(home.path())
        .args(["auth", "remove", "--yes", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["data"]["removed"], false);
}

#[test]
fn auth_setup_token_stdin_writes_0600_file_and_status_reports_token_file() {
    let home = TempDir::new().unwrap();
    let out = starmap(home.path())
        .args(["auth", "setup", "--token-stdin", "--skip-verify", "--json"])
        .stdin("ops_test_service_token_42\n")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["data"]["dry_run"], false);
    assert_eq!(doc["data"]["verified"], false);
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains("ops_test_service_token_42"),
        "token must never appear in stdout"
    );

    let token_path = home.path().join("config/starmap/op-service-account-token");
    assert!(token_path.is_file());
    #[cfg(unix)]
    {
        let mode = fs::metadata(&token_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    let status_out = starmap(home.path())
        .args(["auth", "status", "--json"])
        .output()
        .unwrap();
    assert!(status_out.status.success());
    let status_doc: Value = serde_json::from_slice(&status_out.stdout).unwrap();
    assert_eq!(status_doc["data"]["file_exists"], true);
    assert_eq!(status_doc["data"]["permissions_ok"], true);
    assert_eq!(status_doc["data"]["active_source"], "token_file");

    let rm_out = starmap(home.path())
        .args(["auth", "remove", "--yes", "--json"])
        .output()
        .unwrap();
    assert!(rm_out.status.success());
    let rm_doc: Value = serde_json::from_slice(&rm_out.stdout).unwrap();
    assert_eq!(rm_doc["data"]["removed"], true);
    assert!(!token_path.exists());
}

#[cfg(unix)]
#[test]
fn auth_setup_guided_creates_vault_and_service_account_and_verifies() {
    let home = TempDir::new().unwrap();
    let bin = home.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let op = bin.join("op");
    fs::write(
        &op,
        r#"#!/bin/sh
case "$1 $2" in
  "whoami ") echo "signed in"; exit 0 ;;
  "vault get") exit 1 ;;
  "vault create") echo "created"; exit 0 ;;
  "service-account create") echo "ops_created_token_99"; exit 0 ;;
  "vault list")
    if [ "$OP_SERVICE_ACCOUNT_TOKEN" = "ops_created_token_99" ] && [ -z "$OP_ACCOUNT" ]; then
      echo "[]"
      exit 0
    fi
    echo "bad auth" >&2
    exit 1
    ;;
esac
exit 1
"#,
    )
    .unwrap();
    fs::set_permissions(&op, fs::Permissions::from_mode(0o755)).unwrap();

    let path_env = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = starmap(home.path())
        .env("PATH", path_env)
        .env("OP_ACCOUNT", "my.1password.com")
        .args([
            "auth",
            "setup",
            "--vault",
            "dev-vault",
            "--name",
            "dev-sa",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["data"]["vault"], "dev-vault");
    assert_eq!(doc["data"]["service_account"], "dev-sa");
    assert_eq!(doc["data"]["created_vault"], true);
    assert_eq!(doc["data"]["verified"], true);

    let token_path = home.path().join("config/starmap/op-service-account-token");
    assert_eq!(
        fs::read_to_string(&token_path).unwrap().trim(),
        "ops_created_token_99"
    );
}
