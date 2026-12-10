//! `mapbox datasources upload` run as a real process, against a loopback
//! server.
//!
//! The unit tests in `src/datasources_upload.rs` call its `run` with a token
//! and flags they build themselves. What they cannot reach is the dispatch
//! arm in `main.rs` that builds those: which token is used and whether it is
//! refreshed, and what the error and exit code look like by the time they
//! leave the process. `MAPBOX_INTERNAL_DATASOURCES_URL` points the upload at
//! the server here; a production build ignores it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread::JoinHandle;
use std::time::Duration;

const UPLOAD_ID: &str = "3fa85f64-5717-4562-b3fc-2c963f66afa6";

/// Per process as well as per test, so two runs of this file at once can't
/// remove each other's directory.
fn config_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("datasources-upload-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create config dir");
    dir
}

/// The binary with the developer's own token, account and output mode
/// cleared, and nothing it can reach but loopback.
fn command(config: &Path, base_url: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mapbox"));
    cmd.env("MAPBOX_CLI_NO_TELEMETRY", "1")
        .env("MAPBOX_INTERNAL_CLI_TOKEN_URL", "http://127.0.0.1:9/")
        .env("MAPBOX_INTERNAL_TOKENS_URL", "http://127.0.0.1:9/")
        .env("MAPBOX_INTERNAL_DATASOURCES_URL", base_url)
        .env("MAPBOX_CONFIG_DIR", config)
        .env_remove("MAPBOX_CLI_TOKEN")
        .env_remove("MAPBOX_ACCESS_TOKEN")
        .env_remove("MapboxAccessToken")
        .env_remove("MAPBOX_USERNAME")
        .env_remove("MAPBOX_OUTPUT")
        .env_remove("MAPBOX_DEBUG")
        .env_remove("MAPBOX_TIMEOUT");
    cmd
}

/// `flags` go before the command, except the wait flags, which are its own.
fn upload(config: &Path, base_url: &str, flags: &[&str]) -> Output {
    let file = config.join("earthquakes.geojson");
    std::fs::write(&file, r#"{"type":"FeatureCollection","features":[]}"#).expect("write");
    let (own, global): (Vec<&str>, Vec<&str>) = flags
        .iter()
        .partition(|flag| flag.starts_with("--wait") || **flag == "--no-wait");
    command(config, base_url)
        .args(["-o", "json", "--username", "user"])
        .args(global)
        .args(["datasources", "upload", "earthquakes"])
        .args(own)
        .arg(&file)
        .output()
        .expect("run mapbox")
}

/// The error document, which follows the progress lines on stderr.
fn error_of(out: &Output) -> serde_json::Value {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    serde_json::from_str(last).unwrap_or_else(|e| panic!("expected JSON, got {stderr:?} ({e})"))
}

/// Answers one request per connection with each response in turn, and
/// returns each request line it was sent.
fn serve(responses: Vec<(&'static str, String)>) -> (JoinHandle<Vec<String>>, String) {
    serve_after(responses, Duration::ZERO)
}

/// [`serve`], waiting `delay` before each answer.
fn serve_after(
    responses: Vec<(&'static str, String)>,
    delay: Duration,
) -> (JoinHandle<Vec<String>>, String) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let addr = listener.local_addr().expect("the bound address");
    let server = std::thread::spawn(move || {
        let mut seen = vec![];
        for (status, body) in responses {
            let (stream, _) = listener.accept().expect("the client's connection");
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            reader.read_line(&mut line).expect("the request line");
            let mut length = 0usize;
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).expect("a header line");
                if header == "\r\n" || header.is_empty() {
                    break;
                }
                if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().expect("a numeric Content-Length");
                }
            }
            let mut request_body = vec![0u8; length];
            reader
                .read_exact(&mut request_body)
                .expect("the request body");
            std::thread::sleep(delay);
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = reader.into_inner().write_all(response.as_bytes());
            seen.push(line.trim_end().to_string());
        }
        seen
    });
    (server, format!("http://{addr}"))
}

fn ok() -> (&'static str, String) {
    ("200 OK", r#"{"id":"earthquakes"}"#.to_string())
}

#[test]
fn an_upload_that_ended_failed_exits_1_with_its_code() {
    let failed = (
        "202 Accepted",
        format!(r#"{{"upload_id":"{UPLOAD_ID}","status":"failed","error":"Not GeoJSON"}}"#),
    );
    let (server, base_url) = serve(vec![ok(), failed]);
    let config = config_dir("failed");
    let out = upload(&config, &base_url, &["--token", "sk.test"]);

    assert_eq!(out.status.code(), Some(1));
    assert!(
        out.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let error = error_of(&out);
    assert_eq!(error["code"], "upload_failed");
    assert_eq!(
        error["message"],
        format!("Upload {UPLOAD_ID} ended as `failed`: Not GeoJSON")
    );
    assert_eq!(server.join().expect("the server thread").len(), 2);
}

/// A stored login would answer every refresh with its own token, so a
/// `--token` that was refreshed would be replaced by it after the first
/// request.
#[test]
fn a_token_flag_is_used_for_every_request_over_a_stored_login() {
    let config = config_dir("token-flag");
    std::fs::write(
        config.join("credentials.json"),
        r#"{"access_token":"tk.stored","username":"user"}"#,
    )
    .expect("write the stored login");
    let committed = (
        "202 Accepted",
        format!(r#"{{"upload_id":"{UPLOAD_ID}","status":"committed","retry_after_ms":0}}"#),
    );
    let completed = (
        "200 OK",
        format!(r#"{{"upload_id":"{UPLOAD_ID}","id":"earthquakes","status":"completed"}}"#),
    );
    let (server, base_url) = serve(vec![ok(), committed, completed]);
    // Waits, the default: one status check, as soon as the server allows.
    let out = upload(&config, &base_url, &["--token", "sk.flag"]);

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let seen = server.join().expect("the server thread");
    assert_eq!(seen.len(), 3);
    assert!(
        seen[2].starts_with(&format!(
            "GET /db/v1/datasources/user/earthquakes/uploads/{UPLOAD_ID}?"
        )),
        "{}",
        seen[2]
    );
    for line in &seen {
        assert!(line.contains("access_token=sk.flag"), "{line}");
    }
    // One document however many checks it took: only the final state, so
    // `jq .status` never reads an earlier one first.
    let state: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("stdout is one JSON document");
    assert_eq!(state["status"], "completed");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("committed"), "{stderr}");
}

/// The progress line is redrawn with `\r` and an erase escape, which a log
/// or a script reading stderr would collect as noise. The answer is held
/// for a second so a line drawn every 250 ms would show, and an agent's
/// variables are dropped so they aren't what keeps it away.
#[test]
fn a_piped_stderr_gets_no_progress_line() {
    let config = config_dir("piped-stderr");
    let committed = (
        "202 Accepted",
        format!(r#"{{"upload_id":"{UPLOAD_ID}","status":"committed"}}"#),
    );
    let (server, base_url) = serve_after(vec![ok(), committed], Duration::from_millis(1200));
    let file = config.join("earthquakes.geojson");
    std::fs::write(&file, r#"{"type":"FeatureCollection","features":[]}"#).expect("write");
    let mut cmd = command(&config, &base_url);
    // Windows can't open a socket without `SystemRoot`.
    let kept = |name: &str| {
        name.starts_with("MAPBOX")
            || name.eq_ignore_ascii_case("SystemRoot")
            || name.eq_ignore_ascii_case("windir")
    };
    for (name, _) in std::env::vars() {
        if !kept(&name) {
            cmd.env_remove(name);
        }
    }
    let out = cmd
        .args(["-o", "json", "--username", "user", "--token", "sk.flag"])
        .args(["datasources", "upload", "earthquakes", "--no-wait"])
        .arg(&file)
        .output()
        .expect("run mapbox");

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    server.join().expect("the server thread");
    assert!(!stderr.contains('\r'), "{stderr:?}");
    assert!(!stderr.contains("\x1b[2K"), "{stderr:?}");
}

/// The upload prints its own `--debug` lines rather than the executor's.
#[test]
fn debug_lines_name_each_request_without_the_token() {
    let committed = (
        "202 Accepted",
        format!(r#"{{"upload_id":"{UPLOAD_ID}","status":"committed"}}"#),
    );
    let (server, base_url) = serve(vec![ok(), committed]);
    let config = config_dir("debug");
    let out = upload(
        &config,
        &base_url,
        &["--debug", "--token", "sk.secret", "--no-wait"],
    );

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("[debug] GET "), "{stderr}");
    assert!(stderr.contains("[debug] POST "), "{stderr}");
    assert!(!stderr.contains("sk.secret"), "{stderr}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("sk.secret"));
    server.join().expect("the server thread");
}

#[test]
fn use_login_with_no_stored_login_fails_before_any_request() {
    // Nothing listens on the discard port, so a request would fail with a
    // different error.
    let config = config_dir("no-login");
    let out = upload(&config, "http://127.0.0.1:9", &["--use-login"]);

    assert_eq!(out.status.code(), Some(1));
    let error = error_of(&out);
    assert!(
        error["message"]
            .as_str()
            .is_some_and(|message| message.contains("no credentials are stored")),
        "{error}"
    );
}

#[test]
fn an_operation_the_spec_doesnt_list_exits_2_before_any_request() {
    // Nothing listens on the discard port, so a request would fail with a
    // different error.
    let config = config_dir("bad-operation");
    let file = config.join("earthquakes.geojson");
    std::fs::write(&file, r#"{"type":"FeatureCollection","features":[]}"#).expect("write");
    let out = command(&config, "http://127.0.0.1:9")
        .args(["-o", "json", "--username", "user", "--token", "pk.test"])
        .args(["datasources", "upload", "earthquakes"])
        .arg(&file)
        .args(["--operation", "overwrit"])
        .output()
        .expect("run mapbox");

    assert_eq!(out.status.code(), Some(2));
    let error = error_of(&out);
    assert_eq!(error["code"], "usage", "{error}");
    assert!(
        error["fix"]
            .as_str()
            .is_some_and(|fix| fix.contains("'overwrite'")),
        "{error}"
    );
}
