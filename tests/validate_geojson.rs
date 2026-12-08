//! End-to-end tests for `mapbox datasources validate-geojson`.
//!
//! The verdicts themselves are unit-tested in `src/validate_geojson.rs`
//! against the cases in `tests/fixtures/validate_geojson/corpus.json`. What
//! only a child process shows is which stream each answer lands on, in each
//! output mode, the exit code, that stdin and files are read, gzip included,
//! and that the command works with no token, makes no request, and does not
//! wait for telemetry.

use std::io::Write;
use std::net::{TcpListener, TcpStream};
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

const THIRD_INVALID_MESSAGE: &str = "Feature 2 (line 3) is invalid: Polygon: a linear ring does \
                                     not end where it starts (RFC 7946 §3.1.6).";

/// A directory of this test's own, for its input and its config.
fn sandbox(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("validate-geojson-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create sandbox");
    dir
}

fn write(dir: &Path, bytes: impl AsRef<[u8]>) -> PathBuf {
    let path = dir.join("input.geojson");
    std::fs::write(&path, bytes).expect("write input");
    path
}

fn gzip(text: &str) -> Vec<u8> {
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gzip.write_all(text.as_bytes()).expect("compress");
    gzip.finish().expect("compress")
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

/// `input` on stdin.
fn validate_stdin(cmd: &mut Command, args: &[&str], input: &[u8]) -> Output {
    let mut child = cmd
        .args(["datasources", "validate-geojson"])
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .expect("run mapbox");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input)
        .expect("write stdin");
    child.wait_with_output().expect("mapbox exits")
}

fn json(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes).unwrap_or_else(|e| {
        panic!(
            "expected JSON, got {:?} ({e})",
            String::from_utf8_lossy(bytes)
        )
    })
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn a_valid_file_is_the_result_on_stdout() {
    let dir = sandbox("valid");
    let input = write(&dir, VALID);
    let out = validate(&mut mapbox(&dir), &["-o", "json", input.to_str().unwrap()]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        json(&out.stdout),
        serde_json::json!({ "valid": true, "feature_count": 2 })
    );
    assert!(out.stderr.is_empty(), "{}", stderr(&out));

    let text = validate(&mut mapbox(&dir), &["-o", "text", input.to_str().unwrap()]);
    assert!(text.status.success());
    assert_eq!(
        String::from_utf8_lossy(&text.stdout),
        "Valid: 2 features.\n"
    );

    // With no `-o`, output that is not a terminal gets JSON.
    let piped = validate(&mut mapbox(&dir), &[input.to_str().unwrap()]);
    assert!(piped.status.success(), "{}", stderr(&piped));
    assert_eq!(json(&piped.stdout)["feature_count"], 2);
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
    assert_eq!(error["message"], THIRD_INVALID_MESSAGE);

    let text = validate(&mut mapbox(&dir), &["-o", "text", input.to_str().unwrap()]);
    assert_eq!(text.status.code(), Some(1));
    assert!(text.stdout.is_empty());
    assert_eq!(stderr(&text), format!("Error: {THIRD_INVALID_MESSAGE}\n"));
}

#[test]
fn stdin_is_read_when_no_file_is_named() {
    let dir = sandbox("stdin");
    for args in [&["-o", "json"][..], &["-o", "json", "-"][..]] {
        let out = validate_stdin(&mut mapbox(&dir), args, VALID.as_bytes());
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
        assert_eq!(json(&out.stdout)["feature_count"], 2, "{args:?}");
    }

    let feature =
        r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"properties":{}}"#;
    let text = validate_stdin(&mut mapbox(&dir), &["-o", "text"], feature.as_bytes());
    assert!(text.status.success(), "{}", stderr(&text));
    assert_eq!(String::from_utf8_lossy(&text.stdout), "Valid: 1 feature.\n");
}

/// Gzip is read from the bytes, as the upload API reads it, so a pipe with no
/// file name to go by works too.
#[test]
fn gzip_is_read_as_what_it_holds() {
    let dir = sandbox("gzip");
    let input = write(&dir, gzip(VALID));
    let out = validate(&mut mapbox(&dir), &["-o", "json", input.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(json(&out.stdout)["feature_count"], 2);

    let out = validate_stdin(&mut mapbox(&dir), &["-o", "json"], &gzip(THIRD_INVALID));
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let error = json(&out.stderr);
    assert_eq!(error["code"], "invalid_geojson");
    assert_eq!(error["message"], THIRD_INVALID_MESSAGE);
}

#[test]
fn a_file_that_cannot_be_read_is_not_a_verdict() {
    let dir = sandbox("missing");
    let missing = dir.join("nothing-here.geojson");
    let missing = missing.to_str().unwrap();

    let out = validate(&mut mapbox(&dir), &["-o", "json", missing]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(json(&out.stderr)["code"], "invalid_file");

    let text = validate(&mut mapbox(&dir), &["-o", "text", missing]);
    assert_eq!(text.status.code(), Some(1));
    assert!(text.stdout.is_empty());
    assert!(
        stderr(&text).starts_with(&format!("Error: Cannot read `{missing}`: ")),
        "{}",
        stderr(&text)
    );
}

/// Only a regular file is read: a device such as `/dev/zero` never ends.
#[test]
fn a_path_that_is_not_a_regular_file_is_not_read() {
    let dir = sandbox("not-a-file");
    let path = dir.to_str().unwrap();
    let out = validate(&mut mapbox(&dir), &["-o", "json", path]);

    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let error = json(&out.stderr);
    assert_eq!(error["code"], "invalid_file");
    assert_eq!(
        error["message"],
        format!("Cannot read `{path}`: it is not a regular file; pipe a stream to stdin instead")
    );
}

/// A named pipe is refused before it is opened: opening one waits for a
/// writer, and nothing here writes to it.
#[cfg(unix)]
#[test]
fn a_named_pipe_is_refused_without_waiting() {
    let dir = sandbox("fifo");
    let fifo = dir.join("input.geojson");
    let made = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("run mkfifo");
    assert!(made.success(), "mkfifo failed");
    let fifo = fifo.to_str().unwrap();

    let mut child = mapbox(&dir)
        .args(["datasources", "validate-geojson", "-o", "json", fifo])
        .spawn()
        .expect("run mapbox");
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().expect("poll mapbox").is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("still waiting on the named pipe after 10 seconds");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().expect("mapbox exits");

    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let error = json(&out.stderr);
    assert_eq!(error["code"], "invalid_file");
    assert_eq!(
        error["message"],
        format!("Cannot read `{fifo}`: it is not a regular file; pipe a stream to stdin instead")
    );
}

/// Every proxy variable points at a listener, so any request the command
/// made, to any host, would arrive there. Telemetry is off here; with it on,
/// the run queues an event like any other.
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

    assert!(out.status.success(), "{}", stderr(&out));
    match listener.accept() {
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        other => panic!("something connected to the proxy: {other:?}"),
    }
}

/// The first connection to `listener` within `limit`.
fn accept_within(listener: &TcpListener, limit: Duration) -> Option<TcpStream> {
    listener.set_nonblocking(true).expect("non-blocking");
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        match listener.accept() {
            Ok((stream, _)) => return Some(stream),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => panic!("accept: {e}"),
        }
    }
    None
}

/// With telemetry on, the event goes to an endpoint that takes the
/// connection and never answers. Sent in the foreground, it would hold the
/// command for the send's 5-second timeout; a detached child sends it, so
/// the command answers well before that.
#[test]
fn telemetry_does_not_hold_it_up() {
    let dir = sandbox("telemetry");
    let input = write(&dir, VALID);
    let endpoint = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let mut cmd = mapbox(&dir);
    cmd.env_remove("MAPBOX_CLI_NO_TELEMETRY")
        // A token of the CLI's own, without which no event is sent.
        .env("MAPBOX_CLI_TOKEN", "pk.eyJ1IjoidGVzdCJ9.test")
        .env(
            "MAPBOX_INTERNAL_TELEMETRY_URL",
            format!("http://{}/events", endpoint.local_addr().expect("address")),
        );

    let started = Instant::now();
    let out = validate(&mut cmd, &["-o", "json", input.to_str().unwrap()]);
    let took = started.elapsed();

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(json(&out.stdout)["feature_count"], 2);
    let event = accept_within(&endpoint, Duration::from_secs(10));
    assert!(event.is_some(), "no event was sent, so this proves nothing");
    assert!(took < Duration::from_secs(4), "took {took:?}");
}
