//! `mapbox tilesets add-layer` run as a real process, against a loopback
//! server.
//!
//! The unit tests in `src/tilesets_add_layer.rs` call its `run` directly.
//! What they cannot reach is the dispatch arm in `main.rs`, and which stream
//! the result and the progress land on. `MAPBOX_INTERNAL_TILESETS_URL` and
//! `MAPBOX_INTERNAL_DATASOURCES_URL` point the requests at the server here;
//! a production build ignores both.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread::JoinHandle;
use std::time::Duration;

/// Per process as well as per test, so two runs of this file at once can't
/// remove each other's directory.
fn config_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tilesets-add-layer-{test}-{}", std::process::id()));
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
        .env("MAPBOX_INTERNAL_TILESETS_URL", base_url)
        .env("MAPBOX_INTERNAL_DATASOURCES_URL", base_url)
        .env("MAPBOX_CONFIG_DIR", config)
        .env_remove("MAPBOX_CLI_TOKEN")
        .env_remove("MAPBOX_ACCESS_TOKEN")
        .env_remove("MAPBOX_USERNAME")
        .env_remove("MAPBOX_OUTPUT")
        .env_remove("MAPBOX_DEBUG")
        .env_remove("MAPBOX_TIMEOUT");
    cmd
}

/// Answers one request per connection with each response in turn, and
/// returns each request line and body it was sent.
fn serve(responses: Vec<(&'static str, String)>) -> (JoinHandle<Vec<(String, String)>>, String) {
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
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = reader.into_inner().write_all(response.as_bytes());
            seen.push((
                line.trim_end().to_string(),
                String::from_utf8_lossy(&request_body).into_owned(),
            ));
        }
        seen
    });
    (server, format!("http://{addr}"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn the_result_is_the_only_thing_on_stdout() {
    let config = config_dir("result");
    let roads = serde_json::json!({ "source": "mapbox://datasource/user/roads", "minzoom": 0, "maxzoom": 12 });
    let (server, base_url) = serve(vec![
        (
            "200 OK",
            serde_json::json!({ "recipe": { "version": 1, "layers": { "roads": roads } }, "version": "1" })
                .to_string(),
        ),
        ("200 OK", r#"{"id":"cafes"}"#.to_string()),
        (
            "200 OK",
            serde_json::json!({ "recipe": { "version": 1, "layers": {} }, "version": "2" })
                .to_string(),
        ),
    ]);
    let out = command(&config, &base_url)
        .args(["-o", "json", "--username", "user", "--token", "pk.test"])
        .args(["tilesets", "add-layer", "project", "--datasource", "cafes"])
        .output()
        .expect("run mapbox");

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = stdout(&out);
    assert_eq!(text.lines().count(), 1, "{text}");
    let result: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(result["tileset"], "user.project");
    assert_eq!(result["layer"], "cafes");
    assert_eq!(result["datasource"], "cafes");
    assert_eq!(result["created_datasource"], false);
    assert_eq!(result["version"], "2");

    let progress = stderr(&out);
    assert!(
        progress.contains("Checking tileset `user.project`."),
        "{progress}"
    );
    assert!(
        progress.contains("Adding layer `cafes` to tileset `user.project`."),
        "{progress}"
    );
    assert!(!progress.contains("Created datasource"), "{progress}");

    let seen = server.join().expect("the server thread");
    let methods: Vec<&str> = seen
        .iter()
        .map(|(line, _)| line.split(' ').next().expect("a method"))
        .collect();
    assert_eq!(methods, ["GET", "GET", "PUT"]);
    let written: serde_json::Value = serde_json::from_str(&seen[2].1).expect("the recipe");
    assert_eq!(written["layers"]["roads"], roads);
    assert_eq!(
        written["layers"]["cafes"]["source"],
        "mapbox://datasource/user/cafes"
    );
}

#[test]
fn each_step_of_an_upload_is_reported_on_stderr() {
    let config = config_dir("upload");
    let file = config.join("cafes.geojson");
    std::fs::write(&file, r#"{"type":"FeatureCollection","features":[]}"#).expect("write");
    let empty =
        serde_json::json!({ "recipe": { "version": 1, "layers": {} }, "version": "1" }).to_string();
    let (server, base_url) = serve(vec![
        ("200 OK", empty.clone()),
        ("200 OK", r#"{"id":"cafes-data"}"#.to_string()),
        (
            "202 Accepted",
            r#"{"upload_id":"u1","upload_type":"singlepart","status":"completed"}"#.to_string(),
        ),
        ("200 OK", empty),
        (
            "200 OK",
            serde_json::json!({ "recipe": {}, "version": "2" }).to_string(),
        ),
    ]);
    let out = command(&config, &base_url)
        .args(["-o", "json", "--username", "user", "--token", "pk.test"])
        .args([
            "tilesets",
            "add-layer",
            "project",
            "--datasource",
            "cafes-data",
        ])
        .arg("--file")
        .arg(&file)
        .output()
        .expect("run mapbox");

    let progress = stderr(&out);
    assert!(out.status.success(), "{progress}");
    let steps = [
        "Checking tileset `user.project`.",
        "Created datasource `cafes-data` (cafes).",
        "If this is stopped, `mapbox tilesets add-layer project --datasource cafes-data \
         --username user` adds the datasource once it has data.",
        "Uploading ",
        "Adding layer `cafes-data` to tileset `user.project`.",
    ];
    let mut from = 0;
    for step in steps {
        let at = progress[from..]
            .find(step)
            .unwrap_or_else(|| panic!("{step:?} after byte {from} in {progress}"));
        from += at + step.len();
    }
    let text = stdout(&out);
    assert!(steps.iter().all(|step| !text.contains(step)), "{text}");
    assert_eq!(server.join().expect("the server thread").len(), 5);
}
