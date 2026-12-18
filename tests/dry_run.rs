//! End-to-end tests for `--dry-run`.
//!
//! The flag's promise is a narrow one and worth pinning as a whole: on a
//! command that changes something, it prints what would be sent and changes
//! nothing. Both halves need a real process to check. The unit tests in
//! `src/executor.rs` cover the rendering as pure functions, and the ones in
//! `src/main.rs` pin which commands carry the flag; what only a child process
//! shows is which stream the plan lands on, what the exit code is, and that
//! the credential store on disk is the same afterwards.
//!
//! Nothing here reaches the network — that is most of the point — and nothing
//! touches the developer's own credentials: every test gets its own
//! `MAPBOX_CONFIG_DIR`, so the stores these write and read are their own.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use base64::{engine::general_purpose::STANDARD_NO_PAD, Engine as _};

/// A credential store of this test's own.
///
/// `MAPBOX_CONFIG_DIR` rather than a redirected `HOME`: it names the store
/// directly, so a test that asserts a file was left alone is pointing at the
/// same path the CLI resolved. One directory per test keeps the suite
/// parallel — `cargo test` runs these concurrently, and a shared store would
/// make "the file is still there" depend on test order.
fn config_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("dry-run-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create config dir");
    dir
}

/// Runs the real binary with the developer's own environment cleared.
///
/// A `MAPBOX_ACCESS_TOKEN` in the running shell would silently supply the
/// token these tests are asserting about, and `MAPBOX_OUTPUT` would change
/// the shape of every assertion.
fn command(config: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mapbox"));
    // Telemetry is not under test here, and would post to Mapbox.
    cmd.env("MAPBOX_CLI_NO_TELEMETRY", "1")
        .env_remove("MAPBOX_CLI_TOKEN")
        .env("MAPBOX_INTERNAL_CLI_TOKEN_URL", "http://127.0.0.1:9/")
        .env("MAPBOX_INTERNAL_TOKENS_URL", "http://127.0.0.1:9/");
    cmd.env_remove("MAPBOX_ACCESS_TOKEN")
        .env_remove("MAPBOX_USERNAME")
        .env_remove("MAPBOX_OUTPUT")
        .env_remove("MAPBOX_DEBUG")
        .env("MAPBOX_CONFIG_DIR", config);
    cmd
}

fn run(config: &Path, args: &[&str]) -> Output {
    command(config).args(args).output().expect("run mapbox")
}

/// A request that goes nowhere: the proxy is a dead port, so `--debug`
/// shows what was about to be sent without anything reaching Mapbox.
fn sent_nowhere(config: &Path, args: &[&str]) -> Command {
    let mut cmd = command(config);
    cmd.env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env_remove("https_proxy")
        .env_remove("ALL_PROXY")
        .env_remove("all_proxy")
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .args(args);
    cmd
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text.trim())
        .unwrap_or_else(|e| panic!("expected JSON, got {text:?} ({e})"))
}

/// A token shaped like a real one, carrying whatever claims are asked for.
///
/// `exp` is the one that matters here: a token without it is never considered
/// stale, so nothing tries to refresh it and nothing reaches the network.
fn fake_token(claims: &str) -> String {
    let payload = STANDARD_NO_PAD
        .encode(claims)
        .replace('+', "-")
        .replace('/', "_");
    format!("tk.{payload}.signature")
}

/// Puts a stored login in the config dir, as `mapbox auth login` would have.
fn write_login(config: &Path, access_token: &str) -> PathBuf {
    let path = config.join("credentials.json");
    let credentials = format!(
        r#"{{"access_token":"{access_token}","refresh_token":"a-refresh-token",
            "username":"zz-clitest","client_id":"a-client-id"}}"#
    );
    std::fs::write(&path, credentials).expect("write credentials");
    path
}

/// The whole contract in one command: the request is described, the exit code
/// is a success, and nothing about it says a call was made.
#[test]
fn a_mutating_command_describes_the_request_it_would_send() {
    let config = config_dir("describes");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "styles",
            "delete",
            "zz-clitest-style",
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let plan = json(&stdout(&out));
    assert_eq!(plan["dry_run"], true);
    assert_eq!(plan["command"], "styles delete");
    assert_eq!(plan["method"], "DELETE");
    assert_eq!(
        plan["url"],
        "https://api.mapbox.com/styles/v1/zz-clitest/zz-clitest-style"
    );
    // No body was given and none is invented.
    assert_eq!(plan["body"], serde_json::Value::Null);
}

/// The plan is the request, and the request carries the token in its query
/// string — so the one output whose whole purpose is to be read, pasted and
/// captured is also the one most able to leak a live credential.
#[test]
fn the_plan_never_carries_the_access_token() {
    let config = config_dir("redaction");
    let secret = "sk.zz-clitest-not-a-real-token";
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--debug",
            "--username",
            "zz-clitest",
            "--token",
            secret,
            "styles",
            "create",
            "--data",
            r#"{"name":"zz-clitest"}"#,
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let out_text = stdout(&out);
    let err_text = stderr(&out);
    assert!(!out_text.contains(secret), "token on stdout: {out_text}");
    assert!(!err_text.contains(secret), "token on stderr: {err_text}");
    assert_eq!(json(&out_text)["query"]["access_token"], "<redacted>");
}

/// A body reaches the plan as the document it parses to, not as the string it
/// was typed as — the one thing worth checking before a `create` runs for
/// real is what the API will receive.
#[test]
fn the_plan_shows_the_body_that_would_be_sent() {
    let config = config_dir("body");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "styles",
            "create",
            "--data",
            r#"{"name":"zz-clitest","version":8}"#,
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let body = &json(&stdout(&out))["body"];
    assert_eq!(body["source"], "--data");
    assert_eq!(body["content_type"], "application/json");
    assert_eq!(body["json"]["name"], "zz-clitest");
    assert_eq!(body["json"]["version"], 8);
}

/// `db datasources create` has no flag per body field: `fields`, `display_name`
/// and `detail_strategy` all go through `--data`, and arrive as given.
#[test]
fn datasources_create_sends_its_body_fields_through_data() {
    let config = config_dir("datasources-create");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "db",
            "datasources",
            "create",
            "zz-clitest-datasource",
            "--data",
            r#"{"display_name":"Earthquakes","fields":[{"name":"magnitude","type":"double"}],"detail_strategy":{"rules":[]}}"#,
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let plan = json(&stdout(&out));
    assert_eq!(plan["method"], "POST");
    assert_eq!(
        plan["url"],
        "https://api.mapbox.com/db/v1/datasources/zz-clitest/zz-clitest-datasource"
    );
    assert_eq!(
        plan["body"]["json"],
        serde_json::json!({
            "display_name": "Earthquakes",
            "fields": [{"name": "magnitude", "type": "double"}],
            "detail_strategy": {"rules": []},
        })
    );
}

#[test]
fn datasources_set_branch_puts_the_version_on_the_branch() {
    let config = config_dir("datasources-set-branch");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "db",
            "datasources",
            "set-branch",
            "zz-clitest-datasource",
            "staging",
            "--data",
            r#"{"version":"6055659217625658335"}"#,
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let plan = json(&stdout(&out));
    assert_eq!(plan["method"], "PUT");
    assert_eq!(
        plan["url"],
        "https://api.mapbox.com/db/v1/datasources/zz-clitest/zz-clitest-datasource/branches/staging"
    );
    assert_eq!(
        plan["body"]["json"],
        serde_json::json!({"version": "6055659217625658335"})
    );
}

#[test]
fn datasources_delete_branch_describes_the_delete() {
    let config = config_dir("datasources-delete-branch");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "db",
            "datasources",
            "delete-branch",
            "zz-clitest-datasource",
            "staging",
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let plan = json(&stdout(&out));
    assert_eq!(plan["dry_run"], true);
    assert_eq!(plan["method"], "DELETE");
    assert_eq!(
        plan["url"],
        "https://api.mapbox.com/db/v1/datasources/zz-clitest/zz-clitest-datasource/branches/staging"
    );
}

/// `null` clears the display name, so it has to reach the body as `null`
/// rather than be dropped as a missing value.
#[test]
fn datasources_update_properties_sends_a_null_display_name() {
    let config = config_dir("datasources-update-properties");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "db",
            "datasources",
            "update-properties",
            "zz-clitest-datasource",
            "--data",
            r#"{"display_name":null}"#,
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let plan = json(&stdout(&out));
    assert_eq!(plan["method"], "PUT");
    assert_eq!(
        plan["url"],
        "https://api.mapbox.com/db/v1/datasources/zz-clitest/zz-clitest-datasource/properties"
    );
    assert_eq!(
        plan["body"]["json"],
        serde_json::json!({"display_name": null})
    );
}

#[test]
fn tilesets_delete_recipe_describes_the_delete() {
    let config = config_dir("tilesets-delete-recipe");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "tilesets",
            "delete-recipe",
            "zz-clitest-tileset",
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let plan = json(&stdout(&out));
    assert_eq!(plan["method"], "DELETE");
    assert_eq!(
        plan["url"],
        "https://api.mapbox.com/tilesets/v2/zz-clitest.zz-clitest-tileset/recipe"
    );
}

/// `db datasources upload` plans every request it may send, and its query
/// objects are built by hand rather than by the executor, so the token's
/// redaction is checked here in both output modes.
#[test]
fn datasources_upload_plans_every_request_without_the_token() {
    let config = config_dir("datasources-upload");
    let file = config.join("earthquakes.geojson");
    std::fs::write(&file, r#"{"type":"FeatureCollection","features":[]}"#).expect("write");
    let args = |mode: &'static str| {
        vec![
            "-o".to_string(),
            mode.to_string(),
            "--username".to_string(),
            "zz-clitest".to_string(),
            "--token".to_string(),
            "sk.a-test-token".to_string(),
            "db".to_string(),
            "datasources".to_string(),
            "upload".to_string(),
            "zz-clitest-datasource".to_string(),
            file.display().to_string(),
            "--branch".to_string(),
            "staging".to_string(),
            "--dry-run".to_string(),
        ]
    };

    for mode in ["json", "text"] {
        let argv = args(mode);
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let out = run(&config, &argv);
        assert!(out.status.success(), "{}", stderr(&out));
        assert!(
            !stdout(&out).contains("sk.a-test-token"),
            "{}",
            stdout(&out)
        );
        assert!(
            !stderr(&out).contains("sk.a-test-token"),
            "{}",
            stderr(&out)
        );
    }

    let argv = args("json");
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let plan = json(&stdout(&run(&config, &argv)));
    let requests = plan["requests"].as_array().expect("a list of requests");
    let methods: Vec<&str> = requests
        .iter()
        .map(|request| request["method"].as_str().expect("a method"))
        .collect();
    // Look up, create if missing, upload.
    assert_eq!(methods, ["GET", "POST", "POST"]);
    let upload = &requests[2];
    assert_eq!(
        upload["url"],
        "https://api.mapbox.com/db/v1/datasources/zz-clitest/zz-clitest-datasource/uploads"
    );
    assert_eq!(upload["bytes"], 42);
    assert_eq!(upload["query"]["type"], "singlepart");
    assert_eq!(upload["query"]["branch"], "staging");
    assert_eq!(upload["query"]["access_token"], "<redacted>");
}

/// A file over one part goes up in parts, as many at once as the config
/// says. Where the file system supports it the file is sparse, so it costs
/// no disk.
#[test]
fn a_file_over_one_part_plans_its_parts_and_the_commit() {
    let config = config_dir("datasources-upload-parts");
    let file = config.join("large.geojsonl");
    std::fs::File::create(&file)
        .and_then(|f| f.set_len(250 * 1024 * 1024))
        .expect("a sparse test file");
    let file = file.display().to_string();
    let set = run(&config, &["config", "set", "upload-concurrency", "2"]);
    assert!(set.status.success(), "{}", stderr(&set));

    for command in [
        &[
            "db",
            "datasources",
            "upload",
            "zz-clitest-datasource",
            &file,
        ][..],
        &["tilesets", "add-layer", "project", "--file", &file][..],
    ] {
        let mut argv = vec![
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
        ];
        argv.extend_from_slice(command);
        argv.push("--dry-run");
        let out = run(&config, &argv);
        assert!(out.status.success(), "{}", stderr(&out));
        let plan = json(&stdout(&out));
        let requests = plan["requests"].as_array().expect("a list of requests");
        let start = requests
            .iter()
            .position(|request| request["query"]["type"] == "multipart")
            .expect("a multipart start");
        assert!(
            requests[start]["note"]
                .as_str()
                .is_some_and(|note| note.contains("3 parts are then sent 2 at once")),
            "{}",
            requests[start]
        );
        let parts = &requests[start + 1..start + 4];
        let bytes: Vec<u64> = parts
            .iter()
            .map(|part| part["bytes"].as_u64().expect("a part's bytes"))
            .collect();
        assert_eq!(bytes, [100 << 20, 100 << 20, 50 << 20]);
        for (number, part) in parts.iter().enumerate() {
            assert_eq!(part["query"]["part_number"], (number + 1).to_string());
            assert_eq!(part["query"]["access_token"], "<redacted>");
        }
        assert!(requests[start + 4]["url"]
            .as_str()
            .is_some_and(|url| url.ends_with("/uploads/UPLOAD_ID/commit")));
    }
}

#[test]
fn tilesets_add_layer_plans_every_request_without_the_token() {
    let config = config_dir("tilesets-add-layer");
    let file = config.join("cafes.geojson");
    std::fs::write(&file, r#"{"type":"FeatureCollection","features":[]}"#).expect("write");
    let file = file.display().to_string();
    let args = |mode: &'static str| {
        [
            "-o",
            mode,
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "tilesets",
            "add-layer",
            "project",
            "--file",
            &file,
            "--dry-run",
        ]
        .map(String::from)
    };

    for mode in ["json", "text"] {
        let argv = args(mode);
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let out = run(&config, &argv);
        assert!(out.status.success(), "{}", stderr(&out));
        assert!(!stdout(&out).is_empty());
        assert!(
            !stdout(&out).contains("sk.a-test-token"),
            "{}",
            stdout(&out)
        );
        assert!(
            !stderr(&out).contains("sk.a-test-token"),
            "{}",
            stderr(&out)
        );
    }

    let argv = args("json");
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let plan = json(&stdout(&run(&config, &argv)));
    let requests = plan["requests"].as_array().expect("a list of requests");
    let methods: Vec<&str> = requests
        .iter()
        .map(|request| request["method"].as_str().expect("a method"))
        .collect();
    // Read the recipe (and the tileset), create, upload, read again, write.
    assert_eq!(methods, ["GET", "GET", "POST", "POST", "GET", "PUT"]);
    assert!(requests
        .iter()
        .all(|request| request["query"]["access_token"] == "<redacted>"));
    assert_eq!(plan["datasource_generated"], true);
    assert_eq!(plan["display_name"], "cafes");
    let datasource = plan["datasource"].as_str().expect("a datasource id");
    assert_eq!(plan["layer"], datasource);
    assert_eq!(
        plan["layer_config"],
        serde_json::json!({
            "source": format!("mapbox://datasource/zz-clitest/{datasource}"),
            "minzoom": 0,
            "maxzoom": 12,
            "features": { "simplification": 1 }
        })
    );
}

/// A negative `--lon` is the case a flag parser gets wrong.
#[test]
fn field_flags_build_the_body_over_data() {
    let config = config_dir("body-fields");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--token",
            "sk.a-test-token",
            "feedback",
            "create",
            "--data",
            r#"{"id":"77bf502a-026a-460b-a3d1-56a604465a7d","category":"from-data","lat":1}"#,
            "--feedback",
            "A test",
            "--lat",
            "37.77",
            "--lon",
            "-122.4",
            "--category",
            "poi",
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let body = &json(&stdout(&out))["body"]["json"];
    assert_eq!(
        body,
        &serde_json::json!({
            "id": "77bf502a-026a-460b-a3d1-56a604465a7d",
            "feedback": "A test",
            "lat": 37.77,
            "lon": -122.4,
            "category": "poi",
        })
    );
}

/// A default that won over `--data` would silently move a real place to 0,0.
#[test]
fn coordinates_default_to_zero_only_when_unset() {
    let config = config_dir("body-field-defaults");
    let body = |extra: &[&str]| {
        let mut args = vec![
            "-o",
            "json",
            "--token",
            "sk.a-test-token",
            "feedback",
            "create",
            "--feedback",
            "A test",
            "--category",
            "cli",
            "--dry-run",
        ];
        args.extend_from_slice(extra);
        let out = run(&config, &args);
        assert!(out.status.success(), "{}", stderr(&out));
        json(&stdout(&out))["body"]["json"].clone()
    };

    let unset = body(&[]);
    assert_eq!((&unset["lat"], &unset["lon"]), (&0.into(), &0.into()));

    let from_data = body(&["--data", r#"{"lat":60.17,"lon":24.94}"#]);
    assert_eq!(from_data["lat"], 60.17);
    assert_eq!(from_data["lon"], 24.94);
}

/// What the flag is for. A dry run that accepted a body the real call would
/// reject would be worse than no dry run at all — it would be a green light
/// on the mistake it was asked to look for.
#[test]
fn a_dry_run_rejects_a_body_the_real_call_would_reject() {
    let config = config_dir("invalid-body");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "styles",
            "create",
            "--data",
            "{not json",
            "--dry-run",
        ],
    );

    assert!(!out.status.success());
    // A failure is not a result: stdout stays empty in every mode.
    assert_eq!(stdout(&out), "");
    assert_eq!(json(&stderr(&out))["code"], "invalid_data");
}

/// Offered only where it means something. A `--dry-run` on a `GET` would be a
/// flag that reads as a safety net and does nothing, so it is not a flag.
#[test]
fn a_read_only_command_does_not_take_dry_run() {
    let config = config_dir("read-only");
    let out = run(
        &config,
        &[
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "styles",
            "list",
            "--dry-run",
        ],
    );

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
    assert!(
        stderr(&out).contains("--dry-run"),
        "the error should name the argument: {}",
        stderr(&out)
    );
}

/// `auth logout` deletes a file, and which file depends on `--profile` and
/// `MAPBOX_CONFIG_DIR` — exactly the sort of thing worth being shown before
/// it happens rather than after.
#[test]
fn logout_names_the_file_it_would_delete_and_leaves_it_there() {
    let config = config_dir("logout");
    let path = write_login(&config, &fake_token(r#"{"u":"zz-clitest"}"#));

    let out = run(&config, &["-o", "json", "auth", "logout", "--dry-run"]);

    assert!(out.status.success(), "{}", stderr(&out));
    let plan = json(&stdout(&out));
    assert_eq!(plan["dry_run"], true);
    assert_eq!(plan["command"], "auth logout");
    assert_eq!(plan["would_delete"], true);
    assert_eq!(plan["credentials_path"], path.display().to_string());
    assert!(path.exists(), "the dry run deleted the credentials");
}

/// Nothing stored is not a failure — `auth logout` succeeds there too — but
/// the plan has to say so, or a reader takes "would delete" as read.
#[test]
fn logout_says_when_there_is_nothing_to_delete() {
    let config = config_dir("logout-empty");
    let out = run(&config, &["-o", "json", "auth", "logout", "--dry-run"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(json(&stdout(&out))["would_delete"], false);
}

/// A precondition the real command would fail on is a failure here too.
/// Describing a refresh that cannot run would be the same false green light
/// as accepting a body that cannot be sent.
#[test]
fn refresh_fails_the_dry_run_when_there_is_nothing_to_refresh() {
    let config = config_dir("refresh-empty");
    let out = run(&config, &["-o", "json", "auth", "refresh", "--dry-run"]);

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
    assert!(
        stderr(&out).contains("Not currently logged in"),
        "{}",
        stderr(&out)
    );
}

/// The subtlest thing a dry run could get wrong.
///
/// Resolving a token normally goes through `load_fresh_credentials`, which
/// spends the stored refresh token and rewrites the credentials file when the
/// access token has expired. That is a mutation, on the one code path that
/// promised not to make any — and it happens before the command being
/// previewed is even reached.
///
/// A stored token with an `exp` in the past is what triggers it. The
/// assertion is on `--debug`'s own line, printed before the request goes out,
/// so a regression fails here rather than depending on whether the network
/// was reachable.
#[test]
fn a_dry_run_does_not_spend_the_stored_refresh_token() {
    let config = config_dir("no-refresh");
    let expired = fake_token(r#"{"u":"zz-clitest","exp":1000000000}"#);
    let path = write_login(&config, &expired);
    let before = std::fs::read_to_string(&path).expect("read credentials");

    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--debug",
            "styles",
            "delete",
            "zz-clitest-style",
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        !stderr(&out).contains("grant_type=refresh_token"),
        "the dry run tried to refresh: {}",
        stderr(&out)
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("read credentials"),
        before,
        "the dry run rewrote the credentials file",
    );
}

/// Under `text` the plan is still the result, so it is still stdout — a
/// `--dry-run > plan.txt` has to catch the request, not an empty file.
#[test]
fn the_plan_is_a_result_and_goes_to_stdout() {
    let config = config_dir("text-mode");
    let out = run(
        &config,
        &[
            "-o",
            "text",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "styles",
            "delete",
            "zz-clitest-style",
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("Dry run"), "{text}");
    assert!(
        text.contains("DELETE https://api.mapbox.com/styles/v1/zz-clitest/zz-clitest-style"),
        "{text}"
    );
}

/// `places` always sends the batch request, one id or many — the whole
/// point of merging `places get`/`places batch` into one command.
#[test]
fn places_always_batches_even_for_one_id() {
    let config = config_dir("places-one-id");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--token",
            "sk.a-test-token",
            "places",
            "zz-mapbox-id-1",
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let body = &json(&stdout(&out))["body"]["json"];
    assert_eq!(body, &serde_json::json!({ "ids": ["zz-mapbox-id-1"] }));
}

#[test]
fn places_takes_more_than_one_id() {
    let config = config_dir("places-many-ids");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--token",
            "sk.a-test-token",
            "places",
            "zz-mapbox-id-1",
            "zz-mapbox-id-2",
            "zz-mapbox-id-3",
            "--dry-run",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    let body = &json(&stdout(&out))["body"]["json"];
    assert_eq!(
        body,
        &serde_json::json!({ "ids": ["zz-mapbox-id-1", "zz-mapbox-id-2", "zz-mapbox-id-3"] })
    );
}

/// The API's own limit (100), enforced before the request goes out rather
/// than left to a 400 that says the same thing less directly.
#[test]
fn places_refuses_more_than_a_hundred_ids_before_sending() {
    let config = config_dir("places-too-many-ids");
    let ids: Vec<String> = (0..101).map(|n| format!("zz-id-{n}")).collect();
    let mut args = vec!["-o", "json", "--token", "sk.a-test-token", "places"];
    args.extend(ids.iter().map(String::as_str));
    args.push("--dry-run");

    let out = run(&config, &args);

    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("no more were expected"),
        "{}",
        stderr(&out)
    );
}

/// `report`'s message is its positional, `lat`/`lon` are sent without being
/// typed, and it goes to the CLI endpoint, not the one `feedback create`
/// files under the caller's account.
#[test]
fn report_sends_the_message_to_the_cli_endpoint() {
    let config = config_dir("report");
    let plan = |extra: &[&str]| {
        let mut args = vec![
            "-o",
            "json",
            "--token",
            "sk.a-test-token",
            "report",
            "--dry-run",
            "A test",
        ];
        args.extend_from_slice(extra);
        let out = run(&config, &args);
        assert!(out.status.success(), "{}", stderr(&out));
        json(&stdout(&out))
    };

    let defaults = plan(&[]);
    assert_eq!(
        defaults["url"],
        "https://api.mapbox.com/user-feedback/v1/cli-feedback"
    );
    let feedback = format!(
        "A test\n\n— mapbox-cli {} on {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    assert_eq!(
        defaults["body"]["json"],
        serde_json::json!({ "feedback": feedback, "lat": 0, "lon": 0, "category": "general" })
    );
    assert_eq!(defaults["body"]["source"], "arguments");
    assert_eq!(defaults["token"], "user");

    let categorized = plan(&["--category", "bug"]);
    assert_eq!(categorized["body"]["json"]["category"], "bug");
}

/// A terminal's dry run shows the message as it would be sent, and which
/// token it would go with, rather than only the body's size.
#[test]
fn report_dry_run_shows_the_body_and_token_in_text() {
    let config = config_dir("report-text");
    let out = run(
        &config,
        &[
            "-o",
            "text",
            "--token",
            "sk.a-test-token",
            "report",
            "--dry-run",
            "A test",
        ],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("Token: yours"), "{text}");
    assert!(
        text.contains(r#""feedback": "A test\n\n— mapbox-cli "#),
        "{text}"
    );
    assert!(!text.contains("--data"), "{text}");
}

/// Clap names only `-x` of `"-x is broken"` and would have it passed alone;
/// the tip quotes the whole message.
#[test]
fn report_says_how_to_send_a_message_starting_with_a_dash() {
    let config = config_dir("report-dash");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--token",
            "sk.a-test-token",
            "report",
            "--dry-run",
            "-x is broken",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    let fix = json(&stderr(&out))["fix"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        fix.contains("'-x is broken'") && fix.contains("'--'"),
        "{fix}"
    );

    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--token",
            "sk.a-test-token",
            "report",
            "--dry-run",
            "--",
            "-x is broken",
        ],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let feedback = json(&stdout(&out))["body"]["json"]["feedback"].clone();
    assert!(
        feedback
            .as_str()
            .unwrap_or_default()
            .starts_with("-x is broken\n"),
        "{feedback}"
    );
}

/// The positional is the whole body; a `--data` would be a second way to
/// say it, or a way to send a place this endpoint has no use for. An empty
/// message is refused before anything is sent.
#[test]
fn report_needs_a_message_and_takes_no_data() {
    let config = config_dir("report-usage");
    for args in [
        &["--token", "sk.a-test-token", "report", "--dry-run"][..],
        &["--token", "sk.a-test-token", "report", "--dry-run", ""][..],
        &["--token", "sk.a-test-token", "report", "--dry-run", " \n "][..],
        &[
            "--token",
            "sk.a-test-token",
            "report",
            "A test",
            "--data",
            "{}",
            "--dry-run",
        ][..],
    ] {
        let out = run(&config, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
        assert!(stdout(&out).is_empty(), "{args:?}: {}", stdout(&out));
    }
}

/// What `report` sends with, and what it says, when it cannot use the CLI's
/// token. Every case here is decided before a request: the token endpoint
/// is a dead port, and telemetry's quiet period is written to disk.
mod report_token {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a clock after 1970")
            .as_secs()
    }

    fn write_state(config: &Path, state: &str) {
        std::fs::write(config.join("cli-token.json"), state).expect("write the state");
    }

    fn error_code(out: &Output) -> String {
        json(&stderr(out))["code"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }

    /// A token endpoint on loopback that hands out `token` once.
    fn token_endpoint(token: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let addr = listener.local_addr().expect("the bound address");
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                match stream.read(&mut byte) {
                    Ok(1) => head.push(byte[0]),
                    _ => break,
                }
            }
            let body = format!(r#"{{"token":"{token}"}}"#);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        });
        format!("http://{addr}/config/token.json")
    }

    #[test]
    fn with_no_token_at_all_it_says_the_clis_is_unavailable() {
        let config = config_dir("report-no-tokens");
        let out = run(&config, &["-o", "json", "report", "A test"]);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        assert!(stdout(&out).is_empty(), "{}", stdout(&out));
        assert_eq!(error_code(&out), "cli_token_unavailable");
        let error = json(&stderr(&out));
        assert!(
            error["fix"]
                .as_str()
                .unwrap_or_default()
                .contains("--token"),
            "{error}"
        );
        assert_eq!(error["next_actions"][0], "mapbox auth login");
        assert!(
            !error["message"]
                .as_str()
                .unwrap_or_default()
                .contains("CLI's token"),
            "{error}"
        );
    }

    /// The CLI's token is restricted to its URL, so a request with it says
    /// it comes from there.
    #[test]
    fn the_clis_token_goes_with_its_referer() {
        let config = config_dir("report-referer");
        let out = sent_nowhere(&config, &["--debug", "report", "A test"])
            .env("MAPBOX_CLI_TOKEN", "pk.cli")
            .output()
            .expect("run mapbox");
        let err = stderr(&out);
        assert!(
            err.contains("[debug] Referer: https://cli.mapbox.com/"),
            "{err}"
        );
    }

    /// Telemetry's entry for three failures with `token`, quiet for an hour.
    fn telemetry_quiet(token: Option<&str>) -> String {
        let token = token.map_or(String::new(), |token| format!(r#","token":"{token}""#));
        format!(
            r#""callers":{{"telemetry":{{"count":3,"quiet_until":{}{token}}}}}"#,
            now() + 3600
        )
    }

    #[test]
    fn telemetrys_quiet_period_does_not_hold_report_back() {
        let config = config_dir("report-not-resting");
        write_state(
            &config,
            &format!(
                r#"{{"token":"pk.saved","overridden":true,{}}}"#,
                telemetry_quiet(Some("pk.saved"))
            ),
        );
        let out = sent_nowhere(&config, &["--debug", "report", "A test"])
            .output()
            .expect("run mapbox");
        let err = stderr(&out);
        assert!(
            err.contains("[debug] Referer: https://cli.mapbox.com/"),
            "{err}"
        );
        assert!(!err.contains("recently"), "{err}");
    }

    /// The new token also ends telemetry's quiet period, which was set with
    /// the dead one.
    #[test]
    fn report_fetches_while_telemetry_is_quiet() {
        let config = config_dir("report-through-backoff");
        let quiet = telemetry_quiet(Some("pk.dead"));
        write_state(
            &config,
            &format!(r#"{{"token":"pk.dead","rejected":true,"overridden":true,{quiet}}}"#),
        );
        let out = sent_nowhere(&config, &["--debug", "report", "A test"])
            .env("MAPBOX_INTERNAL_CLI_TOKEN_URL", token_endpoint("pk.fresh"))
            .output()
            .expect("run mapbox");
        let err = stderr(&out);
        assert!(
            err.contains("[debug] Referer: https://cli.mapbox.com/"),
            "{err}"
        );
        let state = std::fs::read_to_string(config.join("cli-token.json")).expect("the state");
        assert!(state.contains(r#""token":"pk.fresh""#), "{state}");
        assert!(
            !state.contains("callers"),
            "telemetry is still quiet: {state}"
        );
    }

    /// The error names what the fetch found, not telemetry's quiet period.
    #[test]
    fn an_unreachable_endpoint_is_reported_while_telemetry_is_quiet() {
        let config = config_dir("report-unreachable-backoff");
        write_state(
            &config,
            &format!(r#"{{"overridden":true,{}}}"#, telemetry_quiet(None)),
        );
        let out = run(&config, &["-o", "json", "report", "A test"]);
        assert_eq!(error_code(&out), "cli_token_unavailable");
        let err = stderr(&out);
        assert!(err.contains("could not be reached"), "{err}");
        assert!(!err.contains("trying again"), "{err}");
    }

    #[test]
    fn a_commands_miss_leaves_telemetrys_count_alone() {
        let config = config_dir("report-miss-uncounted");
        let state = r#"{"overridden":true,"callers":{"telemetry":{"count":2,"quiet_until":0}}}"#;
        write_state(&config, state);
        let out = command(&config)
            .env(
                "MAPBOX_INTERNAL_CLI_TOKEN_URL",
                token_endpoint("not-a-token"),
            )
            .args(["-o", "json", "report", "A test"])
            .output()
            .expect("run mapbox");
        assert_eq!(error_code(&out), "cli_token_unavailable");
        let after = std::fs::read_to_string(config.join("cli-token.json")).expect("the state");
        assert_eq!(after, state);
    }

    /// The user's own token is not restricted to anything of ours, and goes
    /// without the CLI token's Referer when it stands in.
    #[test]
    fn the_users_token_goes_without_a_referer() {
        let config = config_dir("report-no-referer");
        let out = sent_nowhere(&config, &["--debug", "report", "A test"])
            .env("MAPBOX_ACCESS_TOKEN", "sk.mine")
            .output()
            .expect("run mapbox");
        let err = stderr(&out);
        assert!(err.contains("Using your own token instead"), "{err}");
        assert!(err.contains("[debug] POST"), "{err}");
        assert!(!err.contains("Referer"), "{err}");
    }

    /// A typed `--token` is the user's choice for this run, so the CLI's
    /// token is not tried even when there is one.
    #[test]
    fn a_typed_token_outranks_the_clis() {
        let config = config_dir("report-typed-token");
        let out = sent_nowhere(
            &config,
            &["--debug", "--token", "sk.mine", "report", "A test"],
        )
        .env("MAPBOX_CLI_TOKEN", "pk.cli")
        .output()
        .expect("run mapbox");
        let err = stderr(&out);
        assert!(err.contains("[debug] POST"), "{err}");
        assert!(!err.contains("Referer"), "{err}");
        assert!(!err.contains("CLI's token"), "{err}");
    }

    /// A dry run fetches nothing, so with no CLI token kept the plan goes out
    /// with the user's.
    #[test]
    fn a_dry_run_with_no_kept_token_plans_with_the_users() {
        let config = config_dir("report-dry-user");
        let out = command(&config)
            .env("MAPBOX_ACCESS_TOKEN", "sk.mine")
            .args(["report", "--dry-run", "A test"])
            .output()
            .expect("run mapbox");
        assert!(out.status.success(), "{}", stderr(&out));
        let err = stderr(&out);
        assert!(!err.contains("no access token was resolved"), "{err}");
    }
}

/// `--quote` is sent as the `If-Match` header, in the double quotes HTTP
/// writes an entity tag in, whether or not they were typed. Never as a query
/// parameter.
#[test]
fn tilesets_publish_sends_the_quote_as_if_match() {
    let config = config_dir("tilesets-publish-quote");
    for typed in ["a3f5c0de", "\"a3f5c0de\""] {
        let out = run(
            &config,
            &[
                "-o",
                "json",
                "--username",
                "zz-clitest",
                "--token",
                "sk.a-test-token",
                "tilesets",
                "publish",
                "zz-clitest-tileset",
                "--quote",
                typed,
                "--dry-run",
            ],
        );

        assert!(out.status.success(), "{}", stderr(&out));
        let plan = json(&stdout(&out));
        assert_eq!(plan["method"], "POST");
        assert_eq!(
            plan["url"],
            "https://api.mapbox.com/tilesets/v2/zz-clitest.zz-clitest-tileset/publish"
        );
        assert_eq!(plan["headers"]["If-Match"], "\"a3f5c0de\"", "typed {typed}");
        let query = plan["query"].as_object().expect("a query object");
        assert_eq!(query.keys().collect::<Vec<_>>(), ["access_token"]);
    }

    let text = run(
        &config,
        &[
            "-o",
            "text",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "tilesets",
            "publish",
            "zz-clitest-tileset",
            "--quote",
            "a3f5c0de",
            "--dry-run",
        ],
    );
    assert!(text.status.success(), "{}", stderr(&text));
    assert!(
        stdout(&text).contains("\nIf-Match: \"a3f5c0de\""),
        "{}",
        stdout(&text)
    );
}

/// Without `--quote` the publish carries no header, and the plan says none.
#[test]
fn tilesets_publish_without_a_quote_sends_no_header() {
    let config = config_dir("tilesets-publish-no-quote");
    let out = run(
        &config,
        &[
            "-o",
            "json",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "tilesets",
            "publish",
            "zz-clitest-tileset",
            "--dry-run",
        ],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(json(&stdout(&out)).get("headers").is_none());
}

/// A quote read from a CRLF file keeps its `\r`, which no header can carry.
/// That is a usage error, not a plan for a request that cannot be sent.
#[test]
fn tilesets_publish_refuses_a_quote_no_header_can_carry() {
    let config = config_dir("tilesets-publish-bad-quote");
    // `-o text`: JSON escapes the `\r` on its own, so only text shows
    // whether the error does.
    let out = run(
        &config,
        &[
            "-o",
            "text",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "tilesets",
            "publish",
            "zz-clitest-tileset",
            "--quote",
            "abc\r",
            "--dry-run",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(stdout(&out).is_empty());
    // Echoed raw, the `\r` would return the cursor and hide the error.
    let err = stderr(&out);
    assert!(!err.contains('\r') && err.contains(r#""abc\r""#), "{err:?}");
}

/// An empty quote is usually an unset variable, and a non-ASCII one cannot
/// go in a header. Both are usage errors that say which.
#[test]
fn tilesets_publish_refuses_an_empty_or_non_ascii_quote() {
    let config = config_dir("tilesets-publish-empty-quote");
    for (typed, reason) in [("", "cannot be empty"), ("é", "printable ASCII")] {
        let out = run(
            &config,
            &[
                "--username",
                "zz-clitest",
                "--token",
                "sk.a-test-token",
                "tilesets",
                "publish",
                "zz-clitest-tileset",
                "--quote",
                typed,
                "--dry-run",
            ],
        );
        assert_eq!(out.status.code(), Some(2), "{typed:?}: {}", stderr(&out));
        assert!(stdout(&out).is_empty(), "{typed:?}: {}", stdout(&out));
        assert!(stderr(&out).contains(reason), "{typed:?}: {}", stderr(&out));
    }
}

#[test]
fn debug_prints_the_if_match_header_it_sends() {
    let config = config_dir("tilesets-publish-debug-quote");
    let out = sent_nowhere(
        &config,
        &[
            "--debug",
            "--username",
            "zz-clitest",
            "--token",
            "sk.a-test-token",
            "tilesets",
            "publish",
            "zz-clitest-tileset",
            "--quote",
            "a3f5c0de",
        ],
    )
    .output()
    .expect("run mapbox");
    let err = stderr(&out);
    assert!(err.contains("[debug] If-Match: \"a3f5c0de\""), "{err}");
}
