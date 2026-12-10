//! Diagnostic logs: for a run that [`crate::run_history`] recorded, one
//! line of detail in `~/.mapbox/logs/<UTC date>.jsonl` (or under
//! `$MAPBOX_CONFIG_DIR`), linked to the history record by its `id` and
//! shown by `mapbox history show`.
//!
//! History keeps only what is safe without anyone having asked; this keeps
//! what answers "why did that command fail": the command line, each request
//! and the error message. So it is off unless turned on — `mapbox config
//! set log on`, or `MAPBOX_LOG=1` for a session (`=0` turns it off over the
//! setting) — and it requires history: with history off it never runs,
//! rather than writing detail that nothing could lead back to.
//!
//! Kept for [`RETENTION_DAYS`] days and at most [`LIMIT_BYTES`] in total,
//! the oldest dropped first. The history record stays when its detail is
//! dropped, and says it was captured, so `history show` can tell "not
//! captured" from "no longer available". A day of detail goes when that
//! day of history does.
//!
//! It still never records a token. The command line goes through
//! [`redacted_argv`], URLs arrive with the access token already redacted by
//! [`crate::http::send`], and every string is then scrubbed of token-shaped
//! words, because an error message can quote a URL that a module other than
//! `executor` built.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::SystemTime;

use serde::Serialize;
use serde_json::Value;

use crate::run_record::{self, Record};
use crate::{auth, config, dated_jsonl, run_history, telemetry};

const DIR: &str = "logs";
const LOG_ENV: &str = "MAPBOX_LOG";
const RETENTION_DAYS: u64 = run_history::RETENTION_DAYS;
const LIMIT_BYTES: u64 = 100 * 1024 * 1024;

/// A `--all` run can page hundreds of times; past this, requests are counted
/// rather than listed.
const MAX_REQUESTS: usize = 100;
/// Long enough for an error message or a URL, short enough that an inline
/// `--data` body does not make one line of the log most of the file.
const MAX_TEXT: usize = 2000;
const REDACTED: &str = "<redacted>";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
/// Only what the history record lacks, plus the `id` and `time` that find
/// that record.
struct Line {
    id: String,
    time: String,
    argv: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auth: Option<Auth>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    requests: Vec<Request>,
    #[serde(skip_serializing_if = "is_zero")]
    requests_not_listed: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    more_pages: bool,
    stdout_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    auth_step: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    update_notice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Failure>,
}

#[derive(Serialize)]
struct Auth {
    source: &'static str,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    account: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    method: String,
    url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    request_id: Option<String>,
    duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize)]
struct Failure {
    code: String,
    message: String,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Appends the run's line. The caller has checked [`enabled`] and that
/// history recorded the run at `at`.
pub(crate) fn write(record: &Record, at: SystemTime) {
    let Ok(text) = serde_json::to_string(&line(record, at)) else {
        return;
    };
    if let Some(dir) = dated_jsonl::private_dir(DIR) {
        dated_jsonl::append(&dir, &text, at, RETENTION_DAYS);
        dated_jsonl::shed(&dir, LIMIT_BYTES);
    }
}

/// Whether this run writes diagnostics: never with history off, otherwise
/// `MAPBOX_LOG` when it is set and the persisted setting when it is not.
pub(crate) fn enabled() -> bool {
    run_history::enabled() && telemetry::env_switch(LOG_ENV).unwrap_or_else(config::log_enabled)
}

/// Where the logs live, without creating them.
fn dir_path() -> Option<PathBuf> {
    Some(auth::config_dir_path()?.join(DIR))
}

/// Deletes each day of detail whose day of history has expired or gone.
/// Run on every run that finishes, logging on or off, so detail never
/// outlives the record it belongs to. Creates nothing.
pub(crate) fn expire_with_history() {
    let Some(dir) = dir_path().filter(|dir| dir.is_dir()) else {
        return;
    };
    let oldest = dated_jsonl::oldest_kept(RETENTION_DAYS);
    dated_jsonl::prune_where(&dir, |date| {
        date >= oldest.as_str() && run_history::has_day(date)
    });
}

/// The detail logged for the run `id` that history recorded at `time`.
/// Only that day's file is read: both lines carry the same time.
pub(crate) fn find(id: &str, time: &str) -> Option<Value> {
    let dir = dir_path()?;
    dated_jsonl::read_day(&dir, time.get(..10)?)
        .into_iter()
        .filter_map(|line| serde_json::from_str::<Value>(&line).ok())
        .find(|entry| entry.get("id").and_then(Value::as_str) == Some(id))
}

fn line(record: &Record, at: SystemTime) -> Line {
    Line {
        id: record.id.clone(),
        time: dated_jsonl::timestamp(at),
        argv: redacted_argv(&record.argv)
            .iter()
            .map(|arg| clean(arg))
            .collect(),
        auth: record.token.as_ref().map(|token| Auth {
            source: token.source.as_str(),
            kind: token.kind,
            account: token.account.as_deref().map(clean),
        }),
        requests: record
            .requests
            .iter()
            .take(MAX_REQUESTS)
            .map(request)
            .collect(),
        requests_not_listed: record.requests.len().saturating_sub(MAX_REQUESTS),
        more_pages: record.more_pages,
        stdout_bytes: record.stdout_bytes,
        auth_step: record.auth_step,
        update_notice: record.update_notice.as_deref().map(clean),
        error: record.error.as_ref().map(|failure| Failure {
            code: clean(&failure.code),
            message: clean(&failure.message),
        }),
    }
}

fn request(request: &run_record::Request) -> Request {
    Request {
        method: request.method.clone(),
        url: clean(&request.url),
        status: request.status,
        request_id: request.request_id.as_deref().map(clean),
        duration_ms: request.elapsed.as_millis() as u64,
        error: request.error.as_deref().map(clean),
    }
}

/// Whether the argument is a Mapbox token rather than something a reader wants
/// to see.
///
/// The prefix is the discriminator — no username, tileset id or file path
/// starts with one — and the length keeps a user literally named `pk` from
/// having their account redacted out of a log line. Real tokens run to
/// eighty characters and more.
fn looks_like_a_token(text: &str) -> bool {
    const PREFIXES: [&str; 3] = ["pk.", "sk.", "tk."];
    text.len() >= 40 && PREFIXES.iter().any(|prefix| text.starts_with(prefix))
}

/// The command line with any token value replaced.
///
/// Both halves are needed. The flag forms catch a value given to `--token`;
/// the shape catches one written anywhere else, including after a `--`
/// where nothing is a flag any more.
fn redacted_argv(args: &[OsString]) -> Vec<String> {
    let mut rendered: Vec<String> = Vec::with_capacity(args.len());
    let mut value_is_a_token = false;

    for arg in args {
        let text = arg.to_string_lossy().into_owned();

        if value_is_a_token {
            value_is_a_token = false;
            // A value never starts with `-`, so a flag here means the token
            // flag was written with nothing after it. Redacting the next flag
            // would hide the shape of the line and protect nothing.
            if !text.starts_with('-') {
                rendered.push(REDACTED.to_string());
                continue;
            }
        }

        let redacted = match text.split_once('=') {
            // `--token=sk...`, keeping the flag readable.
            Some(("--token" | "-t", _)) => Some(format!(
                "{}={REDACTED}",
                text.split('=').next().unwrap_or("--token")
            )),
            _ if text == "--token" || text == "-t" => {
                value_is_a_token = true;
                None
            }
            // `-tsk...`, a short flag joined to its value.
            _ if text.starts_with("-t") && looks_like_a_token(&text[2..]) => {
                Some(format!("-t{REDACTED}"))
            }
            _ if looks_like_a_token(&text) => Some(REDACTED.to_string()),
            _ => None,
        };

        rendered.push(redacted.unwrap_or(text));
    }

    rendered
}

/// Scrubbed of token-shaped words, then clipped to [`MAX_TEXT`].
fn clean(text: &str) -> String {
    let scrubbed = scrub_tokens(text);
    match scrubbed.char_indices().nth(MAX_TEXT) {
        Some((end, _)) => format!("{}…", &scrubbed[..end]),
        None => scrubbed,
    }
}

/// `text` with every word that looks like a Mapbox token replaced. A word
/// here is a run of the characters a token is made of, so a token inside a
/// URL, after `=`, or in quotes is still found. The token may start inside
/// the word, as after a percent-encoded `=` (`%3Dpk.`) or in a short-flag
/// cluster (`-ytpk.`); the word is redacted from there.
fn scrub_tokens(text: &str) -> String {
    let is_token_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(is_token_char) {
        out.push_str(&rest[..start]);
        let word_len = rest[start..]
            .find(|c: char| !is_token_char(c))
            .unwrap_or(rest.len() - start);
        let word = &rest[start..start + word_len];
        // Every token character is ASCII, so every index is a boundary.
        match (0..word.len()).find(|&i| looks_like_a_token(&word[i..])) {
            Some(at) => {
                out.push_str(&word[..at]);
                out.push_str(REDACTED);
            }
            None => out.push_str(word),
        }
        rest = &rest[start + word_len..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "pk.eyJ1IjoiZXhhbXBsZS11c2VyIiwiYSI6IngifQ.SIGNATURE-NOT-FOR-LOGS";

    fn argv(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn every_spelling_of_a_token_in_argv_is_redacted() {
        let cases: [&[&str]; 6] = [
            &["mapbox", "--token", TOKEN, "styles", "list"],
            &["mapbox", "-t", TOKEN, "styles", "list"],
            &["mapbox", "styles", "get", TOKEN],
            // Past a `--` nothing is a flag any more, which is why the shape
            // check exists alongside the flag forms.
            &["mapbox", "styles", "get", "--", TOKEN],
            &["mapbox", "--token=X", "styles", "list"],
            &["mapbox", "-tX", "styles", "list"],
        ];

        for case in cases {
            let case: Vec<OsString> = case
                .iter()
                // The joined forms carry the token inside one argument.
                .map(|arg| match *arg {
                    "--token=X" | "-tX" => OsString::from(arg.replace('X', TOKEN)),
                    _ => OsString::from(arg),
                })
                .collect();
            let rendered = redacted_argv(&case).join(" ");
            assert!(!rendered.contains(TOKEN), "token survived in {rendered:?}");
            assert!(
                rendered.contains(REDACTED),
                "nothing was redacted in {rendered:?}"
            );
        }
    }

    /// A tileset id is `owner.name`, the shape the token check looks at, so
    /// the length floor is what keeps it readable. A short `pk.`-prefixed
    /// word is far more likely an account called `pk` than a token.
    #[test]
    fn ordinary_arguments_survive_redaction() {
        let rendered = redacted_argv(&argv(&[
            "mapbox",
            "tilesets",
            "get",
            "mapbox.mapbox-streets-v8",
            "pk.short",
            "--token",
        ]))
        .join(" ");

        assert_eq!(
            rendered,
            "mapbox tilesets get mapbox.mapbox-streets-v8 pk.short --token"
        );
    }

    #[test]
    fn tokens_are_scrubbed_wherever_they_sit() {
        for (text, expected) in [
            (
                format!("GET https://api.mapbox.com/x?access_token={TOKEN}&a=1"),
                "GET https://api.mapbox.com/x?access_token=<redacted>&a=1".to_string(),
            ),
            (
                format!("token \"{TOKEN}\"."),
                "token \"<redacted>\".".to_string(),
            ),
            (TOKEN.to_string(), REDACTED.to_string()),
            (
                format!("url-https%3A%2F%2Fh%2Fm.png%3Faccess_token%3D{TOKEN}"),
                "url-https%3A%2F%2Fh%2Fm.png%3Faccess_token%3D<redacted>".to_string(),
            ),
            (format!("-yt{TOKEN}"), "-yt<redacted>".to_string()),
        ] {
            assert_eq!(scrub_tokens(&text), expected);
        }
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        for text in [
            "",
            "styles get my-style --username pk",
            "pk.short",
            "No such style: ckabc123.",
            "héllo wörld",
        ] {
            assert_eq!(scrub_tokens(text), text);
        }
    }

    #[test]
    fn long_text_is_clipped_on_a_character_boundary() {
        let text = "é".repeat(MAX_TEXT + 10);
        let clipped = clean(&text);
        assert_eq!(clipped.chars().count(), MAX_TEXT + 1);
        assert!(clipped.ends_with('…'));
        assert_eq!(clean("short"), "short");
    }
}
