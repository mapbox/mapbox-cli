//! Rules about the source itself, checked by reading it.
//!
//! `src/http.rs`'s `no_module_builds_its_own_client` established the shape:
//! when an invariant cannot be expressed in the type system and a lint does
//! not exist for it, scan the source and fail on the pattern. This file is
//! the home for the ones that are about the crate rather than about one
//! module.
//!
//! A grep is a blunt instrument and these are deliberately blunt. They do not
//! prove a call is correct; they make a call *conspicuous*, so that adding one
//! is a decision somebody made rather than a line in a diff nobody looked at
//! twice.

use std::collections::BTreeSet;
use std::path::PathBuf;

/// Every `.rs` under `src/`, as (path relative to `src/`, contents) — so
/// `output/mod.rs` for a module in a directory.
///
/// Recursive on purpose: a guard that read only the top level would stop
/// checking a module the moment it moved into a directory, and pass without
/// saying so.
fn sources() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out: Vec<(String, String)> = files_under(&dir, &["rs"])
        .into_iter()
        .map(|(name, path)| (name, std::fs::read_to_string(&path).expect("read a source")))
        .collect();
    out.sort();
    assert!(out.len() > 10, "src/ looks empty: {out:?}");
    out
}

/// The modules allowed to delete things from the filesystem.
///
/// Deleting is the operation in this crate with no undo, and the one where a
/// path assembled from somewhere else does the most damage. The list is short
/// on purpose, and every entry deletes something it is *named* for:
///
/// - `agent_skills` — the staging directory it renames skills out of, and the
///   skill directory `install --force` replaces.
/// - `auth` — `logout`, and the scratch file `write_private` renames from.
/// - `datasources_upload` — in its tests only, the file each test writes
///   under the system temp directory with a random name.
/// - `dated_jsonl` — its own dated files past the retention window or the
///   size limit, matched by exact `YYYY-MM-DD.jsonl` names inside the
///   directory it writes to, and the scratch file a trim leaves when its
///   rename fails.
/// - `telemetry_sink` — a state file in `~/.mapbox/.telemetry` it replaces.
/// - `executor` — nothing durable; the temp file a `--file` upload streams.
/// - `generate_skills` — the staged skill directory it renames into place.
/// - `skill_dest` — a test scratch directory.
/// - `uninstall` — the binary itself, which is the whole command.
/// - `workflow/store.rs` — its staging directory, the installed workflow
///   `install --force` replaces, and `workflow uninstall`. The name is
///   checked to be one plain directory name first, and only a directory
///   holding its `.install.json` marker is removed.
/// - `workflow/workdir.rs` — the directory one workflow run keeps its files
///   in, which it created itself under the system temp directory with a
///   random name. No caller names it.
const MAY_DELETE: &[&str] = &[
    "agent_skills.rs",
    "auth.rs",
    "datasources_upload.rs",
    "dated_jsonl.rs",
    "executor.rs",
    "generate_skills.rs",
    "skill_dest.rs",
    "telemetry_sink.rs",
    "uninstall.rs",
    "workflow/store.rs",
    "workflow/workdir.rs",
];

/// A new module that deletes files has to say so here first.
///
/// This exists because of a real bug, and the failure it is aimed at is not
/// "somebody called `remove_dir_all`" but what surrounded the call:
/// `agent_skills::uninstall` took a name straight off the command line, joined
/// it to a destination and deleted the result. `Path::join` on an *absolute*
/// argument discards the left-hand side entirely, so `--dir ./skills` bounded
/// nothing, and `..` was resolved by the OS at removal time. The same module
/// already rejected an escaping path when it came out of a tarball.
///
/// No lint catches that, and no grep can tell a checked join from an unchecked
/// one. What this can do is make every deletion site something a reviewer has
/// to have agreed to, and put the question in front of whoever adds the next
/// one: *where did this path come from, and what stops it leaving the
/// directory you meant?*
#[test]
fn only_named_modules_delete_from_the_filesystem() {
    let allowed: BTreeSet<&str> = MAY_DELETE.iter().copied().collect();
    let mut unexpected = vec![];

    for (name, source) in sources() {
        if allowed.contains(name.as_str()) {
            continue;
        }
        for call in ["remove_dir_all(", "remove_file(", "remove_dir("] {
            if source.contains(call) {
                unexpected.push(format!("src/{name} calls {call}…)"));
            }
        }
    }

    assert!(
        unexpected.is_empty(),
        "these modules delete from the filesystem and are not in MAY_DELETE:\n  {}\n\n\
         Deleting has no undo, and a path built from a caller's input is how a delete \
         leaves the directory it was meant for — join it through a check that the result \
         is still underneath, the way `agent_skills::is_skill_name` does, then add the \
         module to `MAY_DELETE` in tests/source_guards.rs with a line saying what it \
         removes.",
        unexpected.join("\n  ")
    );
}

/// The list must not rot in the other direction either.
///
/// An entry left behind after the deletes it covered were removed is an entry
/// that silently permits the next one — the same reason a maintainer-only
/// drift check reports ignore-file lines whose spec is gone.
#[test]
fn every_module_allowed_to_delete_still_does() {
    let sources = sources();
    let mut stale = vec![];

    for allowed in MAY_DELETE {
        let Some((_, source)) = sources.iter().find(|(name, _)| name == allowed) else {
            stale.push(format!("src/{allowed} no longer exists"));
            continue;
        };
        let deletes = ["remove_dir_all(", "remove_file(", "remove_dir("]
            .iter()
            .any(|call| source.contains(call));
        if !deletes {
            stale.push(format!("src/{allowed} no longer deletes anything"));
        }
    }

    assert!(
        stale.is_empty(),
        "MAY_DELETE in tests/source_guards.rs has entries that are no longer true:\n  {}\n\
         Remove them, so the list keeps meaning what it says.",
        stale.join("\n  ")
    );
}

/// stdout is the result, and `output::emit` is the only thing that writes it.
///
/// Files under `dir` with one of `extensions`, recursively, each named by its
/// path relative to `dir` with `/` between components on every platform.
fn files_under(dir: &std::path::Path, extensions: &[&str]) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in std::fs::read_dir(&current).expect("read a source directory") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path
                .extension()
                .is_some_and(|ext| extensions.iter().any(|k| ext == *k))
            {
                let name = path
                    .strip_prefix(dir)
                    .expect("under the directory walked")
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                out.push((name, path));
            }
        }
    }
    out
}

/// `clippy::print_stdout` (denied in Cargo.toml) covers the macros. This
/// covers the other way in: taking the handle and writing to it directly,
/// which is what `output` itself does and what nothing else should.
///
/// Two modules are exceptions the output contract already names, and both are
/// listed here with the reason rather than passing unexplained: `completion`,
/// because a shell script is the result and an envelope around it is
/// unsourceable, and `executor`, because a binary response is bytes — a PNG
/// wrapped in JSON is a corrupted PNG. Both are in README's list of the four
/// things `--output` does not apply to.
///
/// `telemetry` is a third, and does not write at all — it only reads
/// `stdout().is_terminal()`, same as `output/mod.rs` already does.
#[test]
fn only_output_completion_and_binary_responses_write_to_stdout() {
    const MAY_WRITE_STDOUT: &[&str] = &[
        "output/mod.rs",
        "completion.rs",
        "executor.rs",
        "telemetry.rs",
    ];

    let mut unexpected = vec![];
    for (name, source) in sources() {
        if MAY_WRITE_STDOUT.contains(&name.as_str()) {
            continue;
        }
        if source.contains("stdout()") {
            unexpected.push(format!("src/{name}"));
        }
    }

    assert!(
        unexpected.is_empty(),
        "these modules reach for stdout directly:\n  {}\n\n\
         A result goes through `output::emit`, which is where `--output` is honored; \
         anything else belongs on stderr through `output::progress`. If a command really \
         does own its bytes — as `completion` does — add it to MAY_WRITE_STDOUT with the \
         reason.",
        unexpected.join("\n  ")
    );
}

/// Every request goes through `http::send`, which is what adds it to the
/// run's record.
///
/// A `reqwest` client has no response hook, so a request sent with
/// `RequestBuilder::send` anywhere else is one the record never holds —
/// silently, since nothing fails. `http.rs` is exempt: it is where `send` is
/// defined, and its own tests call the builder directly.
#[test]
fn only_http_sends_requests() {
    let unexpected: Vec<String> = sources()
        .into_iter()
        .filter(|(name, source)| name != "http.rs" && source.contains(".send()"))
        .map(|(name, _)| format!("src/{name}"))
        .collect();

    assert!(
        unexpected.is_empty(),
        "these modules call `.send()` directly:\n  {}\n\n\
         Wrap the request builder in `http::send(...)` instead, so the request is \
         in the run's record.",
        unexpected.join("\n  ")
    );
}

/// A `--debug` line printed on its own lands in the middle of a line being
/// redrawn in place, such as an upload's meter, and loses the muted color.
#[test]
fn only_output_prints_debug_lines() {
    let unexpected: Vec<String> = sources()
        .into_iter()
        .filter(|(name, source)| name != "output/mod.rs" && source.contains("\"[debug]"))
        .map(|(name, _)| format!("src/{name}"))
        .collect();

    assert!(
        unexpected.is_empty(),
        "these modules print a `[debug]` line themselves:\n  {}\n\n\
         Call `output::debug` instead, which clears a redrawn line first.",
        unexpected.join("\n  ")
    );
}

/// Modules that turn a Mapbox API failure into a `CliError::http`, and so
/// must carry the response's `X-Request-Id` into it.
const CARRIES_A_REQUEST_ID: &[&str] = &[
    "account_usage.rs",
    "auth.rs",
    "datasources_upload.rs",
    "executor.rs",
    "tilesets_add_layer.rs",
];

/// Modules that raise `CliError::http` and deliberately carry no request id.
///
/// `agent_skills.rs` talks to GitHub codeload, which identifies requests with
/// `x-github-request-id`. That is not something Mapbox support can look up,
/// so an id there would point at the wrong company — worse than none.
///
/// `workflow/store.rs` fetches a tarball from the GitHub API, for the same
/// reason.
const NO_REQUEST_ID_TO_CARRY: &[&str] = &["agent_skills.rs", "workflow/store.rs"];

/// `output/error.rs` defines `CliError::http` rather than calling it over a
/// wire.
const NOT_A_SEND_PATH: &[&str] = &["output/error.rs"];

/// A new path that reports an API failure has to decide about the request id.
///
/// The failure this is aimed at is not a missing field — it is the shape of
/// the mistake that made #117 worth filing: `bytes()` and `text()` both
/// consume the response, so every header not read *before* the body is gone
/// for good. Someone adding a fifth send path will read the status and the
/// body, because those are what the code after it needs, and the id will be
/// unrecoverable by the time anyone wants it. Being on one of two lists is a
/// decision; being on neither is an oversight, which is what this catches.
#[test]
fn every_mapbox_failure_path_carries_the_request_id() {
    for (name, body) in sources() {
        let file = name.as_str();
        if NOT_A_SEND_PATH.contains(&file) {
            continue;
        }
        let raises = body.contains("CliError::http(");
        let carries = CARRIES_A_REQUEST_ID.contains(&file);
        let exempt = NO_REQUEST_ID_TO_CARRY.contains(&file);

        assert!(
            !(carries && exempt),
            "{file} is on both lists; it cannot both carry an id and have none to carry"
        );

        if carries {
            assert!(
                raises,
                "{file} is listed in CARRIES_A_REQUEST_ID but no longer raises \
                 CliError::http — drop it from the list"
            );
            assert!(
                body.contains("with_request_id") || body.contains("request_id("),
                "{file} reports an API failure without carrying its request id. \
                 Read `executor::request_id(response.headers())` before the body, \
                 because `text()`/`bytes()` consume the response and the header is \
                 gone afterwards."
            );
        } else if exempt {
            assert!(
                raises,
                "{file} is listed in NO_REQUEST_ID_TO_CARRY but no longer raises \
                 CliError::http — drop it from the list"
            );
        } else {
            assert!(
                !raises,
                "{file} raises CliError::http but is on neither request-id list. \
                 Either carry the id (see `executor::request_id`) and add it to \
                 CARRIES_A_REQUEST_ID, or add it to NO_REQUEST_ID_TO_CARRY with the \
                 reason this endpoint has no id Mapbox support could look up."
            );
        }
    }
}

/// Every marker the `User-Agent` can carry, and the words in README.md that
/// disclose it.
///
/// The left side is what `telemetry::telemetry_markers` emits; the right side
/// is a phrase that has to appear in the Privacy section. Adding a marker
/// without a row here fails `every_telemetry_marker_is_disclosed`, and so does
/// rewording the disclosure out from under one.
const DISCLOSED: &[(&str, &str)] = &[
    ("os/", "OS/architecture"),
    ("arch/", "OS/architecture"),
    ("env/ci", "run in a CI"),
    ("agent/", "AI coding agent"),
    ("stdin_tty/", "stdin and stdout are attached to a terminal"),
    ("stdout_tty/", "stdin and stdout are attached to a terminal"),
    ("command/", "service a Mapbox API command belongs to"),
];

/// A marker nobody wrote down is a thing we collect and do not admit to.
///
/// This exists because it happened. The Privacy section claimed we collect
/// exit codes, which we never have; described `command/` as the command name
/// when it is the service; and did not mention the terminal markers at all,
/// which we send on every request. Prose and code drifted because nothing
/// compared them.
///
/// Deliberately blunt, in the spirit of the other guards here. It does not
/// prove the disclosure is *well* written — only that no marker is missing
/// from it, and that the sentence disclosing one cannot quietly be edited
/// away.
#[test]
fn every_telemetry_marker_is_disclosed() {
    let telemetry =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/telemetry.rs"))
            .expect("read src/telemetry.rs");
    let readme =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("README.md"))
            .expect("read README.md");

    // The Privacy section alone: a marker named anywhere else in the README
    // is not a disclosure.
    let privacy = readme
        .split_once("\n## Privacy\n")
        .expect("README.md has a Privacy section")
        .1;
    let privacy = privacy.split("\n## ").next().unwrap_or(privacy);

    for (marker, disclosure) in DISCLOSED {
        assert!(
            privacy.contains(disclosure),
            "README.md's Privacy section no longer says {disclosure:?}, which is what \
             discloses the `{marker}` marker. Either put it back or update DISCLOSED."
        );
    }

    // The other direction: a marker emitted but never written down. Matching
    // the emission sites rather than the runtime output, because two of them
    // are conditional on the environment the test happens to run in.
    for prefix in ["os/", "arch/", "env/ci", "agent/", "stdin_tty/", "command/"] {
        assert!(
            telemetry.contains(prefix),
            "`{prefix}` is in DISCLOSED but src/telemetry.rs no longer emits it — \
             drop the row, and the sentence in README.md with it"
        );
    }

    let emitted =
        telemetry.matches("markers.push").count() + telemetry.matches("markers.extend").count();
    assert_eq!(
        emitted, 4,
        "telemetry_markers gained or lost a marker. Add a DISCLOSED row and a \
         sentence in README.md's Privacy section, then update this count."
    );
}

/// British spellings, and the American spelling to use instead.
///
/// Not a dictionary. This is the set that actually drifted into this
/// repository — 91 lines across 27 files before anyone noticed — so it is the
/// set most likely to come back. A word missing from here is not permission
/// for it; it is a word nobody has written yet.
///
/// Each entry is a prefix, so one row covers a word's whole family: its
/// past tense, its plural and its adverb need no rows of their own.
///
/// `cancelled` is deliberately absent. It is the machine-readable `code` in
/// the JSON error contract, documented in `docs/commands.md` and asserted in
/// `tests/non_interactive.rs`, which makes it a compatibility promise rather
/// than a spelling. Renaming it is a breaking change for anyone matching on
/// it, and that is somebody's decision rather than this test's.
const BRITISH: &[(&str, &str)] = &[
    ("acknowledgement", "acknowledgment"),
    ("amongst", "among"),
    ("analyse", "analyze"),
    ("apologis", "apologiz"),
    ("artefact", "artifact"),
    ("behaviour", "behavior"),
    ("catalogue", "catalog"),
    ("centre", "center"),
    ("colour", "color"),
    ("criticis", "criticiz"),
    ("defence", "defense"),
    ("favour", "favor"),
    ("honour", "honor"),
    ("initialis", "initializ"),
    ("judgement", "judgment"),
    ("labelled", "labeled"),
    ("labelling", "labeling"),
    ("licence", "license"),
    ("modelled", "modeled"),
    ("modelling", "modeling"),
    ("neighbour", "neighbor"),
    ("normalis", "normaliz"),
    ("organis", "organiz"),
    ("prioritis", "prioritiz"),
    ("programme", "program"),
    ("recognis", "recogniz"),
    ("sanitis", "sanitiz"),
    ("serialis", "serializ"),
    ("summaris", "summariz"),
    ("utilis", "utiliz"),
    ("whilst", "while"),
];

/// Every file whose prose is ours to write, as (path, contents).
///
/// `openapi/` and `custom-openapi/` are left out. Their descriptions do reach
/// the user as help text, but the words are the API teams', mirrored from
/// upstream specs, and an edit here would not survive the next regenerate.
/// Both happen to be clean today; neither is ours to hold to this rule.
fn prose_files() -> Vec<(String, String)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut out = vec![];

    for name in [
        "AGENTS.md",
        "CLAUDE.md",
        "README.md",
        "CONTRIBUTING.md",
        "CHANGELOG.md",
        "SECURITY.md",
    ] {
        out.push((
            name.to_owned(),
            std::fs::read_to_string(root.join(name)).expect("read a root document"),
        ));
    }

    for dir in ["src", "tests", "docs", "scripts", "site"] {
        for (name, path) in files_under(&root.join(dir), &["rs", "md", "sh", "ps1"]) {
            out.push((
                format!("{dir}/{name}"),
                std::fs::read_to_string(&path).expect("read a file"),
            ));
        }
    }

    out.sort();
    // The trap this guard could fall into is reading nothing and passing for
    // it, so the count is asserted rather than assumed.
    assert!(out.len() > 30, "prose_files found only {}", out.len());
    out
}

/// A row of a two-column table of string literals, like `BRITISH`'s own.
///
/// Without this the guard fails on itself: the table of spellings to avoid is
/// a list of spellings to avoid. Narrow on purpose — a line has to be nothing
/// but two quoted strings and a comma — so it excuses a data row and not a
/// sentence.
fn is_a_table_row(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("(\"") && line.ends_with("\"),")
}

/// One spelling, everywhere, and American because Mapbox is.
///
/// Fenced code blocks in Markdown are skipped: sample output and captured API
/// responses are quoted from somewhere else, and `docs/commands.md` is full of
/// both. A British place name in a captured geocoding result is not a
/// spelling mistake, and rewriting it would make the document misquote the
/// API.
#[test]
fn prose_is_american_english() {
    let mut found = vec![];
    for (name, text) in prose_files() {
        let markdown = name.ends_with(".md");
        let mut fenced = false;
        for (index, line) in text.lines().enumerate() {
            if markdown && line.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            if fenced || is_a_table_row(line) {
                continue;
            }
            let lower = line.to_lowercase();
            for (british, american) in BRITISH {
                if lower.contains(british) {
                    found.push(format!("{name}:{}: {british} -> {american}", index + 1));
                }
            }
        }
    }

    assert!(
        found.is_empty(),
        "British spellings:\n  {}\n\n\
         This repository writes American English, in comments and documentation \
         as well as in anything the CLI prints. If one of these is a proper noun \
         rather than a spelling — a place name in a fixture, say — move it inside \
         a fenced block or drop the word from BRITISH with the reason.",
        found.join("\n  ")
    );
}

/// Every end-to-end test file that runs the binary says what it does about
/// telemetry.
///
/// A run with a token posts an event to Mapbox from a detached child, so a
/// test that spawns `mapbox` with a fake `--token` — or on a machine with
/// `MAPBOX_CLI_TOKEN` exported — would send real requests, and could fall back
/// to the developer's own login. Setting `MAPBOX_CLI_NO_TELEMETRY=1`, or
/// pointing `MAPBOX_INTERNAL_TELEMETRY_URL` at loopback as
/// `telemetry_events.rs`, `doctor.rs` and `update_check.rs` do, is the
/// decision this asks for. Removing the variable alone is not.
#[test]
fn every_test_that_runs_the_binary_decides_about_telemetry() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut undecided: Vec<String> = files_under(&dir, &["rs"])
        .into_iter()
        .filter_map(|(name, path)| {
            let text = std::fs::read_to_string(&path).expect("read a test");
            let decided = text.contains(r#".env("MAPBOX_CLI_NO_TELEMETRY", "1")"#)
                || text.contains(r#".env("MAPBOX_INTERNAL_TELEMETRY_URL""#);
            (text.contains("CARGO_BIN_EXE_mapbox") && !decided).then_some(name)
        })
        .collect();
    undecided.sort();
    assert!(
        undecided.is_empty(),
        "these run `mapbox` without setting MAPBOX_CLI_NO_TELEMETRY, so a run with a \
         token sends real telemetry: {undecided:?}. Set it on the command they build."
    );
}

/// `env_allows_telemetry` is `MAPBOX_CLI_NO_TELEMETRY` alone, so a caller
/// that gates telemetry on it ignores `mapbox config set telemetry off`.
/// Only `telemetry.rs`, which combines the two, and `doctor.rs`, which
/// reports them apart, may call it.
#[test]
fn only_telemetry_and_doctor_read_the_env_opt_out_alone() {
    let unexpected: Vec<String> = sources()
        .into_iter()
        .filter(|(name, source)| {
            !["telemetry.rs", "doctor.rs"].contains(&name.as_str())
                && source.contains("env_allows_telemetry")
        })
        .map(|(name, _)| format!("src/{name}"))
        .collect();
    assert!(
        unexpected.is_empty(),
        "these modules call `telemetry::env_allows_telemetry`, which ignores the \
         persisted setting: {unexpected:?}. Call `telemetry::telemetry_allowed` instead."
    );
}

/// Every end-to-end test file that runs the binary keeps the CLI token's
/// fetch and check off the network.
///
/// Every build fetches the CLI's token from cli.mapbox.com when it needs one,
/// a test build included: telemetry's child does. A refusal of it is checked
/// with the Tokens API at api.mapbox.com. Pointing `MAPBOX_INTERNAL_CLI_TOKEN_URL` and
/// `MAPBOX_INTERNAL_TOKENS_URL` at loopback is the decision this asks for, on
/// every command a file builds.
#[test]
fn every_test_that_runs_the_binary_keeps_the_token_fetch_offline() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut undecided: Vec<String> = files_under(&dir, &["rs"])
        .into_iter()
        .filter_map(|(name, path)| {
            let text = std::fs::read_to_string(&path).expect("read a test");
            let decided = text.contains(r#".env("MAPBOX_INTERNAL_CLI_TOKEN_URL""#)
                && text.contains(r#".env("MAPBOX_INTERNAL_TOKENS_URL""#);
            (text.contains("CARGO_BIN_EXE_mapbox") && !decided).then_some(name)
        })
        .collect();
    undecided.sort();
    assert!(
        undecided.is_empty(),
        "these run `mapbox` without setting both MAPBOX_INTERNAL_CLI_TOKEN_URL and \
         MAPBOX_INTERNAL_TOKENS_URL, so a run that needs the CLI's token reaches \
         cli.mapbox.com or api.mapbox.com: {undecided:?}. Point both at loopback \
         on the command they build."
    );
}

/// The repository URL is written in four places that cannot share it: the
/// crate's `repo_url!`, `Cargo.toml`, and each installer, which is served on
/// its own. They drifted once, and the crate's issues link pointed at a repo
/// outside users can't open.
#[test]
fn every_copy_of_the_repository_url_agrees() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let expected = env!("CARGO_PKG_REPOSITORY");
    // The first GitHub URL after `marker`, up to its closing quote.
    let url_in = |file: &str, marker: &str| -> String {
        let text = std::fs::read_to_string(root.join(file)).expect("read a file");
        let after = &text[text
            .find(marker)
            .unwrap_or_else(|| panic!("{file} has no `{marker}`"))..];
        let start = after.find("https://github.com/").expect("a GitHub URL");
        let url = &after[start..];
        url[..url.find(['"', '\'']).expect("a closing quote")].to_owned()
    };
    for (file, marker) in [
        ("src/main.rs", "macro_rules! repo_url"),
        ("scripts/install.sh", "REPO="),
        ("scripts/install.ps1", "$Repo ="),
    ] {
        assert_eq!(
            url_in(file, marker),
            expected,
            "{file} names a different repository than Cargo.toml's `repository`"
        );
    }
}
