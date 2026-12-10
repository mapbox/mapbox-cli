//! End-to-end tests for what is left of `mapbox tilesets-cli`: an old
//! command line fails with the command that replaces it, and runs nothing.
//!
//! The unit tests in `src/tilesets_cli.rs` cover the advice for each Python
//! command. These cover the parts only a real process shows: which stream
//! the error lands on, the exit code, and that a `tilesets` on `PATH` is
//! never started.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const TOKEN: &str = "sk.eyJ1IjoiZmFrZSIsImEiOiJmYWtlIn0.AAAAAAAAAAAAAAAAAAAAAA";

/// A home of this test binary's own, so a stored login on the developer's
/// machine cannot change what these runs do.
fn sandbox_home() -> PathBuf {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("tilesets-cli-removed-home");
    std::fs::create_dir_all(&home).expect("create sandbox home");
    home
}

fn mapbox(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mapbox"));
    command
        .env("MAPBOX_CLI_NO_TELEMETRY", "1")
        .env_remove("MAPBOX_CLI_TOKEN")
        .env("MAPBOX_INTERNAL_CLI_TOKEN_URL", "http://127.0.0.1:9/")
        .env("MAPBOX_INTERNAL_TOKENS_URL", "http://127.0.0.1:9/")
        .env_remove("MAPBOX_ACCESS_TOKEN")
        .env_remove("MAPBOX_OUTPUT")
        .env("HOME", sandbox_home())
        .args(args);
    command
}

fn run(args: &[&str]) -> Output {
    mapbox(args).output().expect("run the mapbox binary")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn an_old_command_line_names_its_replacement_and_fails() {
    let output = run(&[
        "-o",
        "text",
        "tilesets-cli",
        "upload-source",
        "someone",
        "a-source",
        "data.geojson.ld",
    ]);

    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(output.stdout.is_empty(), "stdout is for results only");
    let err = stderr(&output);
    assert!(
        err.contains("`mapbox tilesets-cli` has been removed."),
        "{err}"
    );
    assert!(
        err.contains("Use `mapbox datasources upload` instead."),
        "{err}"
    );
}

#[test]
fn the_json_error_carries_the_replacement_as_a_next_action() {
    let output = run(&[
        "-o",
        "json",
        "tilesets-cli",
        "view-recipe",
        "someone.tileset",
    ]);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let error: serde_json::Value =
        serde_json::from_str(&stderr(&output)).expect("one JSON error on stderr");
    assert_eq!(error["code"], "usage");
    assert_eq!(
        error["next_actions"],
        serde_json::json!(["mapbox tilesets get-recipe --help"])
    );
}

/// Flags that used to be forwarded still parse, and a token among them is
/// never repeated back.
#[test]
fn a_forwarded_flag_still_parses_and_a_token_is_not_echoed() {
    let output = run(&["tilesets-cli", "--token", TOKEN, "list", "someone"]);

    assert_eq!(output.status.code(), Some(2));
    let err = stderr(&output);
    assert!(
        err.contains("`mapbox tilesets-cli` has been removed."),
        "{err}"
    );
    assert!(!err.contains(TOKEN), "{err}");
}

/// There is nothing to describe, so `--schema` gets the same answer rather
/// than an empty description that exits 0.
#[test]
fn the_schema_of_the_removed_command_is_the_removal_error() {
    for args in [
        &["--schema", "tilesets-cli"][..],
        &["tilesets-cli", "--schema"][..],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(
            stderr(&output).contains("`mapbox tilesets-cli` has been removed."),
            "{args:?}: {}",
            stderr(&output)
        );
    }
}

/// The old proxy ran whatever `tilesets` was on `PATH`; nothing does now.
/// Unix-only: the stand-in is a shell script.
#[cfg(unix)]
#[test]
fn a_tilesets_on_path_is_never_started() {
    use std::os::unix::fs::PermissionsExt;

    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("tilesets-cli-removed-path");
    std::fs::create_dir_all(&dir).expect("create stub dir");
    let marker = dir.join("ran");
    let _ = std::fs::remove_file(&marker);
    let stub = dir.join("tilesets");
    std::fs::write(&stub, format!("#!/bin/sh\ntouch '{}'\n", marker.display()))
        .expect("write stub");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).expect("chmod stub");

    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = mapbox(&["tilesets-cli", "list", "someone"])
        .env("PATH", path)
        .output()
        .expect("run the mapbox binary");

    assert_eq!(output.status.code(), Some(2));
    assert!(!marker.exists(), "`tilesets` was started");
}
