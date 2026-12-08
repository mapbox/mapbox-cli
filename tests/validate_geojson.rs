//! End-to-end tests for `mapbox datasources validate-geojson`.
//!
//! The verdicts themselves are unit-tested in `src/validate_geojson.rs`
//! against the cases in `tests/fixtures/validate_geojson/corpus.json`. What
//! only a child process shows is which stream each answer lands on, the exit
//! code, that stdin is read, gzip included, and that the command works with
//! no token and makes no request.

use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const VALID: &str = r#"{"type":"FeatureCollection","features":[
  {"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"properties":{}},
  {"type":"Feature","geometry":{"type":"LineString","coordinates":[[0,0],[1,1]]},"properties":{}}
]}
"#;

const THIRD_INVALID: &str = "\
{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[0,0]},\"properties\":{}}
{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[1,1]},\"properties\":{}}
{\"type\":\"Feature\",\"geometry\":{\"type\":\"Polygon\",\"coordinates\":[[[0,0],[1,0],[1,1],[0,1]]]},\"properties\":{}}
";

/// A directory of this test's own, for its input and its config.
fn sandbox(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("validate-geojson-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create sandbox");
    dir
}

fn write(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("input.geojson");
    std::fs::write(&path, text).expect("write input");
    path
}

/// The binary with no token from anywhere: not the environment, not a
/// login, and not the CLI's own.
fn mapbox(dir: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mapbox"));
    cmd.env("MAPBOX_CLI_NO_TELEMETRY", "1")
        .env_remove("MAPBOX_CLI_TOKEN")
        .env("MAPBOX_INTERNAL_CLI_TOKEN_URL", "http://127.0.0.1:9/")
        .env("MAPBOX_INTERNAL_TOKENS_URL", "http://127.0.0.1:9/")
        .env_remove("MAPBOX_ACCESS_TOKEN")
        .env_remove("MapboxAccessToken")
        .env_remove("MAPBOX_USERNAME")
        .env_remove("MAPBOX_OUTPUT")
        .env("MAPBOX_CONFIG_DIR", dir.join("config"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

fn validate(cmd: &mut Command, args: &[&str]) -> Output {
    cmd.args(["datasources", "validate-geojson"])
        .args(args)
        .output()
        .expect("run mapbox")
}

fn json(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes).unwrap_or_else(|e| {
        panic!(
            "expected JSON, got {:?} ({e})",
            String::from_utf8_lossy(bytes)
        )
    })
}

#[test]
fn a_valid_file_is_the_result_on_stdout() {
    let dir = sandbox("valid");
    let input = write(&dir, VALID);
    let out = validate(&mut mapbox(&dir), &["-o", "json", input.to_str().unwrap()]);

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        json(&out.stdout),
        serde_json::json!({ "valid": true, "feature_count": 2 })
    );
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let text = validate(&mut mapbox(&dir), &["-o", "text", input.to_str().unwrap()]);
    assert!(text.status.success());
    assert_eq!(
        String::from_utf8_lossy(&text.stdout),
        "Valid: 2 features.\n"
    );
}

/// The first invalid feature, by its index and the reason, as an error on
/// stderr with exit code 1, and nothing on stdout.
#[test]
fn an_invalid_feature_is_reported_by_index_on_stderr() {
    let dir = sandbox("invalid");
    let input = write(&dir, THIRD_INVALID);

    let out = validate(&mut mapbox(&dir), &["-o", "json", input.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let error = json(&out.stderr);
    assert_eq!(error["code"], "invalid_geojson");
    assert_eq!(
        error["message"],
        "Feature 2 (line 3) is invalid: Polygon: a linear ring does not end where it starts (RFC 7946 §3.1.6)."
    );

    let text = validate(&mut mapbox(&dir), &["-o", "text", input.to_str().unwrap()]);
    assert_eq!(text.status.code(), Some(1));
    assert!(text.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&text.stderr),
        "Error: Feature 2 (line 3) is invalid: Polygon: a linear ring does not end where it starts (RFC 7946 §3.1.6).\n"
    );
}

#[test]
fn stdin_is_read_when_no_file_is_named() {
    let dir = sandbox("stdin");
    for args in [&[][..], &["-"][..]] {
        let mut child = mapbox(&dir)
            .args(["-o", "json", "datasources", "validate-geojson"])
            .args(args)
            .stdin(Stdio::piped())
            .spawn()
            .expect("run mapbox");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(VALID.as_bytes())
            .expect("write stdin");
        let out = child.wait_with_output().expect("mapbox exits");

        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(json(&out.stdout)["feature_count"], 2, "{args:?}");
    }
}

/// Gzip is read from the bytes, as the upload API reads it, so a pipe with no
/// file name to go by works too.
#[test]
fn gzip_on_stdin_is_read_as_what_it_holds() {
    let dir = sandbox("gzip");
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gzip.write_all(THIRD_INVALID.as_bytes()).expect("compress");
    let gzip = gzip.finish().expect("compress");

    let mut child = mapbox(&dir)
        .args(["-o", "json", "datasources", "validate-geojson"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("run mapbox");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(&gzip)
        .expect("write stdin");
    let out = child.wait_with_output().expect("mapbox exits");

    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let error = json(&out.stderr);
    assert_eq!(error["code"], "invalid_geojson");
    assert_eq!(
        error["message"],
        "Feature 2 (line 3) is invalid: Polygon: a linear ring does not end where it starts (RFC 7946 §3.1.6)."
    );
}

#[test]
fn a_file_that_cannot_be_read_is_not_a_verdict() {
    let dir = sandbox("missing");
    let missing = dir.join("nothing-here.geojson");
    let out = validate(
        &mut mapbox(&dir),
        &["-o", "json", missing.to_str().unwrap()],
    );

    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(json(&out.stderr)["code"], "invalid_file");
}

/// Every proxy variable points at a listener, so any request the command
/// made, to any host, would arrive there. Telemetry is off here, as in every
/// test in this file; with it on, the run queues an event like any other.
#[test]
fn no_request_is_made() {
    let dir = sandbox("offline");
    let input = write(&dir, VALID);
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    listener.set_nonblocking(true).expect("non-blocking");
    let proxy = format!(
        "http://127.0.0.1:{}",
        listener.local_addr().expect("address").port()
    );

    let mut cmd = mapbox(&dir);
    for variable in [
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "ALL_PROXY",
        "https_proxy",
        "http_proxy",
        "all_proxy",
    ] {
        cmd.env(variable, &proxy);
    }
    cmd.env_remove("NO_PROXY").env_remove("no_proxy");
    let out = validate(&mut cmd, &["-o", "json", input.to_str().unwrap()]);

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    match listener.accept() {
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        other => panic!("something connected to the proxy: {other:?}"),
    }
}

/// With telemetry on and its endpoint unreachable, the command still
/// answers at once: the event is sent by a detached child, and a run with no
/// token looks one up only on disk.
#[test]
fn an_unreachable_network_does_not_hold_it_up() {
    let dir = sandbox("telemetry");
    let input = write(&dir, VALID);
    let mut cmd = mapbox(&dir);
    cmd.env_remove("MAPBOX_CLI_NO_TELEMETRY")
        .env("MAPBOX_INTERNAL_TELEMETRY_URL", "http://127.0.0.1:9/");

    let started = Instant::now();
    let out = validate(&mut cmd, &["-o", "json", input.to_str().unwrap()]);

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(json(&out.stdout)["feature_count"], 2);
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "took {:?}",
        started.elapsed()
    );
}
