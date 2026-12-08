//! `mapbox datasources upload`: sends a file to a datasource, creating the
//! datasource first if it doesn't exist.
//!
//! An upload is three steps that only work together and in order: start it,
//! send the file in parts, commit. `spec::WITHHELD_OPERATIONS` keeps each step
//! from being a command of its own; this sends them, with their paths and
//! query parameters read from the datasources spec.
//!
//! Every upload is `type=multipart`, whatever the file's size. The API takes a
//! one-part upload as readily as a many-part one, so a small file needs no
//! second code path.
//!
//! Parts go one at a time, in file order, and a failed part is not retried.
//! The part request carries no part number: api-sources numbers parts in the
//! order they arrive and assembles them in that order at commit. Two parts in
//! flight could be assembled out of order, and a part that reached the server
//! but lost its response would be stored twice if sent again.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{value_parser, Arg, ArgMatches, Command};
use reqwest::blocking::{Body, Client, RequestBuilder};
use serde_json::{json, Value};

use crate::executor::{self, RunFlags};
use crate::http::{self, Payload};
use crate::output::{self, CliError, Mode};
use crate::remedy::{self, Remedy};
use crate::spec::{Operation, ServiceSpec};

pub const SERVICE: &str = "datasources";
pub const COMMAND: &str = "upload";

const ID_ARG: &str = "id";
const FILE_ARG: &str = "file";
const PART_SIZE_ARG: &str = "part-size";

const DRY_RUN_HELP: &str = "Print the requests this would send, then exit without sending them";

/// Set by the command rather than by a flag: every upload is multipart.
const TYPE_PARAM: &str = "type";
const MULTIPART: &str = "multipart";

const ACCESS_TOKEN: &str = "access_token";
const REDACTED: &str = "<redacted>";

/// Stands in for the upload id in a dry run, which never gets one.
const UPLOAD_ID_PLACEHOLDER: &str = "<upload-id>";

const MB: u64 = 1024 * 1024;
const DEFAULT_PART_SIZE_MB: u64 = 50;
/// api-sources stores the parts as an S3 multipart upload. S3 refuses a part
/// under 5 MB unless it is the last one, and any part over 5 GB.
const MIN_PART_SIZE_MB: u64 = 5;
const MAX_PART_SIZE_MB: u64 = 5 * 1024;

/// The spec operations an upload sends, by their `x-mapbox-cli-command`.
struct Steps<'a> {
    get: &'a Operation,
    create: &'a Operation,
    start: &'a Operation,
    part: &'a Operation,
    commit: &'a Operation,
}

impl<'a> Steps<'a> {
    /// `None` if the spec lost one of them, which leaves `upload` out of the
    /// command tree instead of failing every command at startup.
    /// `the_bundled_spec_has_every_step` fails CI first.
    fn of(svc: &'a ServiceSpec) -> Option<Self> {
        let find = |name: &str| {
            svc.operations
                .iter()
                .find(|op| op.command_path.len() == 1 && op.command_path[0] == name)
        };
        Some(Steps {
            get: find("get")?,
            create: find("create")?,
            start: find("upload-init")?,
            part: find("upload-part")?,
            commit: find("upload-commit")?,
        })
    }

    fn flag_params(&self) -> impl Iterator<Item = &'a crate::spec::Parameter> {
        self.start
            .query_params
            .iter()
            .filter(|param| param.name != TYPE_PARAM)
    }
}

pub fn command(svc: &ServiceSpec) -> Option<Command> {
    let steps = Steps::of(svc)?;
    let id_help = steps
        .start
        .path_params
        .iter()
        .find(|param| param.name == ID_ARG)
        .map(crate::help_text)
        .unwrap_or_default();

    let mut cmd = Command::new(COMMAND)
        .about("Upload a file to a datasource, creating the datasource if it doesn't exist")
        .long_about(crate::with_docs_link(
            "Upload a file to a datasource, creating the datasource if it doesn't exist.\n\n\
             The file is sent in parts, one at a time, and the upload is then committed. \
             Ingestion continues after the command returns; `mapbox datasources \
             upload-status` reports on it.\n\n\
             The format is read from the file itself: GeoJSON or line-delimited GeoJSON, \
             gzip-compressed or not, or another common geospatial format such as KML, GPX \
             or FlatGeobuf."
                .to_string(),
            SERVICE,
        ))
        .arg(Arg::new(ID_ARG).required(true).help(id_help))
        .arg(
            Arg::new(FILE_ARG)
                .required(true)
                .value_parser(value_parser!(PathBuf))
                .help("The file to upload"),
        )
        .arg(
            Arg::new(PART_SIZE_ARG)
                .long(PART_SIZE_ARG)
                .value_name("MB")
                .value_parser(value_parser!(u64).range(MIN_PART_SIZE_MB..=MAX_PART_SIZE_MB))
                .default_value(DEFAULT_PART_SIZE_MB.to_string())
                .help("Size of each part in MB, from 5 to 5120"),
        )
        .arg(executor::dry_run_arg(DRY_RUN_HELP));

    for param in steps.flag_params() {
        cmd = cmd.arg(crate::query_param_arg(param));
    }
    Some(cmd)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Part {
    offset: u64,
    len: u64,
}

fn parts(file_size: u64, part_size: u64) -> Vec<Part> {
    (0..file_size)
        .step_by(part_size as usize)
        .map(|offset| Part {
            offset,
            len: part_size.min(file_size - offset),
        })
        .collect()
}

/// The token each request is sent with.
///
/// A login's comes with `refresh`, which is asked again before every
/// request: an upload can outlast the hour a login token lives, and
/// `auth::load_fresh_credentials` swaps it for a new one when it has under
/// five minutes left. A token from `--token` or the environment can't be
/// refreshed and has no `refresh`.
pub struct Token<'a> {
    pub token: Option<String>,
    pub refresh: Option<&'a dyn Fn() -> Option<String>>,
}

impl Token<'_> {
    fn current(&mut self) -> Option<&str> {
        if let Some(fresh) = self.refresh.and_then(|refresh| refresh()) {
            self.token = Some(fresh);
        }
        self.token.as_deref()
    }
}

fn with_token(token: Option<&str>, extra: &[(String, String)]) -> Vec<(String, String)> {
    token
        .map(|t| (ACCESS_TOKEN.to_string(), t.to_string()))
        .into_iter()
        .chain(extra.iter().cloned())
        .collect()
}

/// `auth_fix` adds the token's advice to a 401 or 403. It runs as each
/// failure is built, ahead of what the upload adds about its own state, since
/// an error's `fix` is only filled while it is empty.
pub fn run(
    svc: &ServiceSpec,
    matches: &ArgMatches,
    mut token: Token<'_>,
    auth_fix: &dyn Fn(anyhow::Error) -> anyhow::Error,
    username: Option<&str>,
    flags: RunFlags,
    mode: Mode,
) -> Result<()> {
    let steps = Steps::of(svc).expect("`upload` is only a command when the spec has every step");
    let id = matches
        .get_one::<String>(ID_ARG)
        .expect("the id is required");
    let path = matches
        .get_one::<PathBuf>(FILE_ARG)
        .expect("the file is required");
    let part_size = matches
        .get_one::<u64>(PART_SIZE_ARG)
        .copied()
        .expect("--part-size has a default")
        * MB;

    let parts = parts(file_size(path)?, part_size);

    let datasource_url = executor::operation_url(steps.get, username, &[(ID_ARG, id)])?;
    let create_url = executor::operation_url(steps.create, username, &[(ID_ARG, id)])?;
    let start_url = executor::operation_url(steps.start, username, &[(ID_ARG, id)])?;

    let extra = executor::extra_query_from_env();
    let mut start_params = vec![(TYPE_PARAM.to_string(), MULTIPART.to_string())];
    for param in steps.flag_params() {
        if let Some(value) = matches.get_one::<String>(&param.arg_name) {
            start_params.push((param.name.clone(), value.clone()));
        }
    }

    if flags.dry_run {
        let query = with_token(token.token.as_deref(), &extra);
        let start_query = [query.clone(), start_params].concat();
        if token.token.is_none() {
            output::progress(
                "Note: no access token was resolved, so the real requests would be unauthenticated.",
            );
        }
        let part_url = executor::operation_url(
            steps.part,
            username,
            &[(ID_ARG, id), ("uploadId", UPLOAD_ID_PLACEHOLDER)],
        )?;
        let commit_url = executor::operation_url(
            steps.commit,
            username,
            &[(ID_ARG, id), ("uploadId", UPLOAD_ID_PLACEHOLDER)],
        )?;
        let mut planned = vec![
            Planned::new("GET", &datasource_url, &query),
            Planned::new("POST", &create_url, &query).note("only if the datasource doesn't exist"),
            Planned::new("POST", &start_url, &start_query),
        ];
        for (n, part) in parts.iter().enumerate() {
            planned.push(Planned::new("POST", &part_url, &query).part(n + 1, parts.len(), *part));
        }
        planned.push(Planned::new("POST", &commit_url, &query));
        return describe(mode, path, &parts, &planned);
    }

    let client = http::client_for(Some(SERVICE))?;
    let sender = Sender {
        client: &client,
        flags,
        matches,
        username,
        auth_fix,
    };

    let query = with_token(token.current(), &extra);
    sender.ensure_datasource(&steps, id, &datasource_url, &create_url, &query)?;

    let start_query = [query, start_params].concat();
    let started = sender.exchange("POST", &start_url, &start_query, None, Payload::Bounded)?;
    let started = sender.json_or_fail(steps.start, started)?;
    let upload_id = started["upload_id"]
        .as_str()
        .filter(|upload_id| !upload_id.is_empty())
        .context("The API started the upload but returned no upload_id")?
        .to_string();

    let part_url = executor::operation_url(
        steps.part,
        username,
        &[(ID_ARG, id), ("uploadId", &upload_id)],
    )?;
    for (n, part) in parts.iter().enumerate() {
        let number = n + 1;
        output::progress(&format!(
            "Sending part {number} of {} ({})",
            parts.len(),
            megabytes(part.len)
        ));
        let body = part_body(path, *part)?;
        let query = with_token(token.current(), &extra);
        let step = format!("Part {number} of {}", parts.len());
        let answer = sender
            .exchange("POST", &part_url, &query, Some(body), Payload::File)
            .map_err(|err| not_committed(err, &upload_id, &step))?;
        if !answer.is_success() {
            let err = sender.failure(steps.part, &answer);
            return Err(not_committed(err, &upload_id, &step));
        }
    }

    let commit_url = executor::operation_url(
        steps.commit,
        username,
        &[(ID_ARG, id), ("uploadId", &upload_id)],
    )?;
    let query = with_token(token.current(), &extra);
    // The File budget: the commit assembles and checks the whole file.
    let state = sender
        .exchange("POST", &commit_url, &query, None, Payload::File)
        .and_then(|answer| sender.json_or_fail(steps.commit, answer))
        .map_err(|err| commit_failed(err, id, &upload_id))?;

    if let Some(status @ ("failed" | "retry")) = state["status"].as_str() {
        let why = match &state["error"] {
            Value::String(text) => text.clone(),
            Value::Null => "the API gave no reason".to_string(),
            other => other.to_string(),
        };
        let mut err = CliError::new(
            "upload_failed",
            format!("Upload {upload_id} ended as `{status}`: {why}"),
        );
        if status == "retry" {
            err = err.with_remedy(Remedy::default().with_fix(
                "The API calls this error transient. Running the command again starts a new upload.",
            ));
        }
        return Err(err.into());
    }

    output::emit_value(mode, &state, None, Some(SERVICE), None)
}

/// A commit that got no answer, a 5xx or a 409 may still have queued the
/// upload, and running the command again with `append` would then add the
/// data twice, so point at the upload's status first. Any other 4xx refused
/// the commit.
fn commit_failed(err: anyhow::Error, id: &str, upload_id: &str) -> anyhow::Error {
    let refused = matches!(
        err.downcast_ref::<CliError>().map(|cli| cli.status),
        Some(Some(status @ 400..=499)) if status != 409
    );
    if refused {
        return not_committed(err, upload_id, "Commit");
    }
    let fix = format!(
        "Upload {upload_id} may have been committed anyway. Check its status before running \
         the command again: with `--operation append`, a second upload adds the data twice."
    );
    let action = format!("mapbox {SERVICE} upload-status {id} {upload_id}");
    match err.downcast::<CliError>() {
        Ok(mut cli) => {
            cli.message = format!("Commit: {}", cli.message);
            // Replaces a generic "retry", which is the wrong first move here.
            cli.fix = Some(fix);
            cli.with_remedy(Remedy::default().with_action(Some(action)))
                .into()
        }
        Err(err) => err.context(format!("Commit: {fix} Run `{action}`.")),
    }
}

/// The file's size, refusing what can't be uploaded before anything is sent.
fn file_size(path: &Path) -> Result<u64> {
    let metadata = std::fs::metadata(path).map_err(|e| unreadable(path, &e.to_string()))?;
    if !metadata.is_file() {
        return Err(unreadable(path, "not a file"));
    }
    if metadata.len() == 0 {
        return Err(unreadable(path, "the file is empty"));
    }
    Ok(metadata.len())
}

fn part_body(path: &Path, part: Part) -> Result<Body> {
    let mut file = File::open(path).map_err(|e| unreadable(path, &e.to_string()))?;
    file.seek(SeekFrom::Start(part.offset))
        .map_err(|e| unreadable(path, &e.to_string()))?;
    Ok(Body::sized(file.take(part.len), part.len))
}

/// Worded and coded as the generated commands' `--file` errors are.
fn unreadable(path: &Path, why: &str) -> anyhow::Error {
    CliError::new(
        "invalid_file",
        format!("Cannot read `{}`: {why}", path.display()),
    )
    .into()
}

/// Running the command again starts a new upload, which only helps when the
/// failure may not come back: a 422 for the file's format would.
fn not_committed(err: anyhow::Error, upload_id: &str, step: &str) -> anyhow::Error {
    let mut fix = format!("Upload {upload_id} was not committed, so nothing was ingested.");
    let again = " Run the command again to start a new upload.";
    match err.downcast::<CliError>() {
        Ok(mut cli) => {
            if matches!(cli.status, None | Some(429 | 500..=599)) {
                fix.push_str(again);
            }
            cli.message = format!("{step}: {}", cli.message);
            // After any fix already there, such as the token's or raising `--timeout`.
            cli.fix = Some(match cli.fix.take() {
                Some(earlier) => format!("{earlier} {fix}"),
                None => fix,
            });
            cli.into()
        }
        Err(err) => err.context(format!("{step}: {fix}{again}")),
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / MB as f64)
}

/// One request's answer, read whole: every one an upload makes is small.
struct Answer {
    status: u16,
    request_id: Option<String>,
    text: String,
}

impl Answer {
    fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

struct Sender<'a> {
    client: &'a Client,
    flags: RunFlags,
    matches: &'a ArgMatches,
    username: Option<&'a str>,
    auth_fix: &'a dyn Fn(anyhow::Error) -> anyhow::Error,
}

impl Sender<'_> {
    fn ensure_datasource(
        &self,
        steps: &Steps<'_>,
        id: &str,
        datasource_url: &str,
        create_url: &str,
        query: &[(String, String)],
    ) -> Result<()> {
        let found = self.exchange("GET", datasource_url, query, None, Payload::Bounded)?;
        if found.is_success() {
            return Ok(());
        }
        if found.status != 404 {
            return Err(self.failure(steps.get, &found));
        }

        let created = self.exchange("POST", create_url, query, None, Payload::Bounded)?;
        match created.status {
            200..=299 => {
                output::progress(&format!("Created datasource {id}."));
                Ok(())
            }
            // Created by someone else since the GET.
            409 => Ok(()),
            _ => Err(self.failure(steps.create, &created)),
        }
    }

    fn exchange(
        &self,
        method: &str,
        url: &str,
        query: &[(String, String)],
        body: Option<Body>,
        payload: Payload,
    ) -> Result<Answer> {
        if self.flags.debug {
            eprintln!("[debug] {method} {}", executor::redacted_url(url, query));
        }
        let mut request: RequestBuilder = match method {
            "GET" => self.client.get(url),
            _ => self.client.post(url),
        }
        .query(query)
        .timeout(http::budget(self.flags.timeout, payload));
        if let Some(body) = body {
            request = request
                .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
                .body(body);
        }

        let response =
            http::send(request).map_err(|e| executor::transport_failure("Request failed", e))?;
        let status = response.status().as_u16();
        let request_id = executor::request_id(response.headers());
        let text = response
            .text()
            .map_err(|e| executor::transport_failure("Failed to read response", e))?;
        Ok(Answer {
            status,
            request_id,
            text,
        })
    }

    fn json_or_fail(&self, op: &Operation, answer: Answer) -> Result<Value> {
        if !answer.is_success() {
            return Err(self.failure(op, &answer));
        }
        serde_json::from_str(&answer.text).map_err(|e| {
            anyhow::anyhow!("The Datasources API returned a body that isn't JSON: {e}")
        })
    }

    fn failure(&self, op: &Operation, answer: &Answer) -> anyhow::Error {
        (self.auth_fix)(
            CliError::http(answer.status, &answer.text)
                .with_request_id(answer.request_id.clone())
                .with_remedy(self.remedy(op, answer))
                .into(),
        )
    }

    /// The shared advice where it fits. Its 400, 404 and 409 advice is about
    /// a command's own arguments, and these steps aren't commands: it would
    /// suggest `--schema` for `upload-init`, which nobody can run.
    fn remedy(&self, op: &Operation, answer: &Answer) -> Remedy {
        match answer.status {
            401 | 403 | 429 | 500..=599 => {
                remedy::for_http(answer.status, op, self.matches, self.username, &answer.text)
            }
            _ => Remedy::default().with_doc(remedy::docs_for_service(SERVICE)),
        }
    }
}

struct Planned {
    method: &'static str,
    url: String,
    query: Vec<(String, String)>,
    note: Option<String>,
    part: Option<Part>,
}

impl Planned {
    fn new(method: &'static str, url: &str, query: &[(String, String)]) -> Self {
        Planned {
            method,
            url: url.to_string(),
            query: query.to_vec(),
            note: None,
            part: None,
        }
    }

    fn note(mut self, note: &str) -> Self {
        self.note = Some(note.to_string());
        self
    }

    fn part(mut self, number: usize, total: usize, part: Part) -> Self {
        self.note = Some(format!(
            "part {number} of {total}, bytes {}-{}",
            part.offset,
            part.offset + part.len - 1
        ));
        self.part = Some(part);
        self
    }
}

fn describe(mode: Mode, path: &Path, parts: &[Part], planned: &[Planned]) -> Result<()> {
    let total: u64 = parts.iter().map(|part| part.len).sum();
    let mut text = format!(
        "Dry run — nothing was sent.\n{} ({}) in {} part{}:",
        path.display(),
        megabytes(total),
        parts.len(),
        if parts.len() == 1 { "" } else { "s" }
    );
    for request in planned {
        text.push_str(&format!(
            "\n{} {}",
            request.method,
            executor::redacted_url(&request.url, &request.query)
        ));
        if let Some(note) = &request.note {
            text.push_str(&format!("  ({note})"));
        }
    }

    let requests: Vec<Value> = planned
        .iter()
        .map(|request| {
            let query: serde_json::Map<String, Value> = request
                .query
                .iter()
                .map(|(name, value)| {
                    let shown = if name == ACCESS_TOKEN {
                        REDACTED
                    } else {
                        value
                    };
                    (name.clone(), Value::String(shown.to_string()))
                })
                .collect();
            let mut entry = json!({
                "method": request.method,
                "url": request.url,
                "query": query,
            });
            if let Some(part) = request.part {
                entry["offset"] = json!(part.offset);
                entry["bytes"] = json!(part.len);
            } else if let Some(note) = &request.note {
                entry["note"] = json!(note);
            }
            entry
        })
        .collect();

    output::emit(
        mode,
        &text,
        json!({
            "dry_run": true,
            "command": format!("{SERVICE} {COMMAND}"),
            "file": path.display().to_string(),
            "bytes": total,
            "requests": requests,
        }),
    )
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;
    use std::time::Duration;

    use super::*;

    const UPLOAD_ID: &str = "3fa85f64-5717-4562-b3fc-2c963f66afa6";
    const DATASOURCE: &str = "/db/v1/datasources/user/earthquakes";

    fn bundled() -> ServiceSpec {
        crate::spec::effective_services()
            .expect("the bundled specs parse")
            .into_iter()
            .find(|svc| svc.name == SERVICE)
            .expect("the datasources spec is bundled")
    }

    /// The bundled spec with every request sent to `base_url` instead.
    fn pointed_at(base_url: &str) -> ServiceSpec {
        let mut svc = bundled();
        for op in &mut svc.operations {
            op.base_url = base_url.to_string();
        }
        svc
    }

    struct Seen {
        line: String,
        head: String,
        body: Vec<u8>,
    }

    /// Answers one request per connection with each response in turn, and
    /// returns what it was sent. `Connection: close` keeps it to one request
    /// a connection, so the order it accepts them in is the order they came.
    fn serve(responses: Vec<(&'static str, String)>) -> (JoinHandle<Vec<Seen>>, String) {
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
                let mut head = String::new();
                let mut length = 0usize;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).expect("a header line");
                    if header == "\r\n" || header.is_empty() {
                        break;
                    }
                    let lower = header.to_ascii_lowercase();
                    if let Some(value) = lower.strip_prefix("content-length:") {
                        length = value.trim().parse().expect("a numeric Content-Length");
                    }
                    head.push_str(&lower);
                }
                let mut request_body = vec![0u8; length];
                reader
                    .read_exact(&mut request_body)
                    .expect("the request body");
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nx-request-id: req-{}\r\nContent-Length: {}\r\n\r\n{body}",
                    seen.len() + 1,
                    body.len()
                );
                let mut stream = reader.into_inner();
                let _ = stream.write_all(response.as_bytes());
                seen.push(Seen {
                    line: line.trim_end().to_string(),
                    head,
                    body: request_body,
                });
            }
            seen
        });
        (server, format!("http://{addr}"))
    }

    fn started() -> (&'static str, String) {
        (
            "200 OK",
            format!(r#"{{"upload_id":"{UPLOAD_ID}","upload_type":"multipart"}}"#),
        )
    }

    fn committed() -> (&'static str, String) {
        (
            "202 Accepted",
            format!(r#"{{"upload_id":"{UPLOAD_ID}","status":"committed"}}"#),
        )
    }

    fn ok() -> (&'static str, String) {
        ("200 OK", r#"{"id":"earthquakes"}"#.to_string())
    }

    /// A file whose bytes differ from one offset to the next, so a part sent
    /// from the wrong place doesn't match.
    fn file_of(len: usize) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "mapbox-cli-datasources-upload-{}",
            rand::random::<u64>()
        ));
        let bytes: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, bytes).expect("write the test file");
        path
    }

    fn upload(svc: &ServiceSpec, path: &Path, extra: &[&str]) -> Result<()> {
        let token = Token {
            token: Some("pk.test".to_string()),
            refresh: None,
        };
        upload_with(svc, path, extra, token, &|err| err)
    }

    fn upload_with(
        svc: &ServiceSpec,
        path: &Path,
        extra: &[&str],
        token: Token<'_>,
        auth_fix: &dyn Fn(anyhow::Error) -> anyhow::Error,
    ) -> Result<()> {
        let mut argv = vec![
            "upload",
            "earthquakes",
            path.to_str().expect("a UTF-8 path"),
        ];
        argv.extend_from_slice(extra);
        let matches = command(svc)
            .expect("the spec has every step")
            .get_matches_from(argv);
        let flags = RunFlags {
            debug: false,
            assume_yes: true,
            dry_run: false,
            timeout: Some(Duration::from_secs(20)),
            referer: None,
        };
        run(
            svc,
            &matches,
            token,
            auth_fix,
            Some("user"),
            flags,
            Mode::Json { pretty: false },
        )
    }

    #[test]
    fn a_datasource_created_meanwhile_is_uploaded_to() {
        let conflict = (
            "409 Conflict",
            r#"{"message":"Already exists"}"#.to_string(),
        );
        let not_found = ("404 Not Found", r#"{"message":"Not Found"}"#.to_string());
        let (server, base_url) = serve(vec![not_found, conflict, started(), ok(), committed()]);
        let path = file_of(10);
        upload(&pointed_at(&base_url), &path, &[]).expect("a 409 on create is not a failure");
        assert_eq!(server.join().expect("the server thread").len(), 5);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_failed_commit_names_the_upload_to_check_before_running_again() {
        let unavailable = (
            "503 Service Unavailable",
            r#"{"message":"Try later"}"#.to_string(),
        );
        let (server, base_url) = serve(vec![ok(), started(), ok(), unavailable]);
        let path = file_of(10);
        let err = upload(&pointed_at(&base_url), &path, &[]).expect_err("the commit fails");

        let cli = err.downcast::<CliError>().expect("a CliError");
        assert_eq!(cli.message, "Commit: Try later");
        assert!(
            cli.fix
                .as_deref()
                .is_some_and(|fix| fix.contains(UPLOAD_ID) && fix.contains("twice")),
            "{:?}",
            cli.fix
        );
        assert!(
            cli.next_actions.contains(&format!(
                "mapbox datasources upload-status earthquakes {UPLOAD_ID}"
            )),
            "{:?}",
            cli.next_actions
        );
        assert_eq!(server.join().expect("the server thread").len(), 4);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_upload_that_ended_failed_is_an_error() {
        let failed = (
            "200 OK",
            format!(r#"{{"upload_id":"{UPLOAD_ID}","status":"failed","error":"Not GeoJSON"}}"#),
        );
        let (server, base_url) = serve(vec![ok(), started(), ok(), failed]);
        let path = file_of(10);
        let err = upload(&pointed_at(&base_url), &path, &[]).expect_err("the upload failed");

        let cli = err.downcast::<CliError>().expect("a CliError");
        assert_eq!(cli.code, "upload_failed");
        assert!(
            cli.message.ends_with("`failed`: Not GeoJSON"),
            "{}",
            cli.message
        );
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_login_token_is_asked_for_again_before_each_request() {
        let asked = std::cell::Cell::new(0);
        let refresh = || {
            asked.set(asked.get() + 1);
            Some(format!("tk.{}", asked.get()))
        };
        let token = Token {
            token: Some("tk.0".to_string()),
            refresh: Some(&refresh),
        };
        let (server, base_url) = serve(vec![ok(), started(), ok(), committed()]);
        let path = file_of(10);
        upload_with(&pointed_at(&base_url), &path, &[], token, &|err| err)
            .expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        // The GET and the start share the first; the part and the commit each
        // ask again.
        assert!(
            seen[0].line.contains("access_token=tk.1 "),
            "{}",
            seen[0].line
        );
        assert!(
            seen[1].line.contains("access_token=tk.1&"),
            "{}",
            seen[1].line
        );
        assert!(
            seen[2].line.contains("access_token=tk.2 "),
            "{}",
            seen[2].line
        );
        assert!(
            seen[3].line.contains("access_token=tk.3 "),
            "{}",
            seen[3].line
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn the_bundled_spec_has_every_step() {
        let svc = bundled();
        let steps = Steps::of(&svc).expect("every upload step is in the spec");
        assert!(
            steps
                .start
                .query_params
                .iter()
                .any(|param| param.name == TYPE_PARAM),
            "the start step takes a type"
        );
        assert!(
            steps.flag_params().any(|param| param.name == "operation"),
            "--operation comes from the spec"
        );
    }

    #[test]
    fn parts_split_the_file_with_a_shorter_last_part() {
        let part = |offset, len| Part { offset, len };
        assert_eq!(parts(3, 5), vec![part(0, 3)]);
        assert_eq!(parts(10, 5), vec![part(0, 5), part(5, 5)]);
        assert_eq!(parts(11, 5), vec![part(0, 5), part(5, 5), part(10, 1)]);
    }

    #[test]
    fn an_existing_datasource_is_uploaded_to_without_creating_it() {
        let (server, base_url) = serve(vec![ok(), started(), ok(), committed()]);
        let path = file_of(1000);
        upload(&pointed_at(&base_url), &path, &["--operation", "overwrite"])
            .expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        let lines: Vec<&str> = seen.iter().map(|s| s.line.as_str()).collect();
        assert!(lines[0].starts_with(&format!("GET {DATASOURCE}?access_token=pk.test ")));
        assert!(lines[1].starts_with(&format!("POST {DATASOURCE}/uploads?")));
        assert!(lines[1].contains("type=multipart"), "{}", lines[1]);
        assert!(lines[1].contains("operation=overwrite"), "{}", lines[1]);
        assert!(lines[2].starts_with(&format!("POST {DATASOURCE}/uploads/{UPLOAD_ID}?")));
        assert!(lines[3].starts_with(&format!("POST {DATASOURCE}/uploads/{UPLOAD_ID}/commit?")));
        assert_eq!(seen[2].body, std::fs::read(&path).expect("the test file"));
        assert!(seen[2].head.contains("content-length: 1000"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_missing_datasource_is_created_first() {
        let not_found = ("404 Not Found", r#"{"message":"Not Found"}"#.to_string());
        let (server, base_url) = serve(vec![not_found, ok(), started(), ok(), committed()]);
        let path = file_of(10);
        upload(&pointed_at(&base_url), &path, &[]).expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        assert!(seen[0].line.starts_with(&format!("GET {DATASOURCE}?")));
        assert!(seen[1].line.starts_with(&format!("POST {DATASOURCE}?")));
        assert!(seen[2]
            .line
            .starts_with(&format!("POST {DATASOURCE}/uploads?")));
        assert_eq!(seen.len(), 5);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_rejected_part_stops_the_upload_before_commit() {
        let rejected = (
            "400 Bad Request",
            r#"{"message":"Part rejected"}"#.to_string(),
        );
        // Three answers only. A commit sent after the rejection would fail to
        // connect, so the error checked below would be a different one.
        let (server, base_url) = serve(vec![ok(), started(), rejected]);
        let path = file_of(10);
        let err = upload(&pointed_at(&base_url), &path, &[]).expect_err("the part is rejected");

        let cli = err.downcast::<CliError>().expect("a CliError");
        assert_eq!(cli.status, Some(400));
        assert_eq!(cli.message, "Part 1 of 1: Part rejected");
        assert!(
            cli.fix
                .as_deref()
                .is_some_and(|fix| fix.contains(UPLOAD_ID)),
            "{:?}",
            cli.fix
        );
        assert_eq!(cli.request_id.as_deref(), Some("req-3"));
        assert_eq!(server.join().expect("the server thread").len(), 3);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn several_parts_go_in_file_order_then_commit() {
        let len = (11 * MB) as usize;
        let (server, base_url) = serve(vec![ok(), started(), ok(), ok(), ok(), committed()]);
        let path = file_of(len);
        upload(&pointed_at(&base_url), &path, &["--part-size", "5"]).expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        let file = std::fs::read(&path).expect("the test file");
        let five = (5 * MB) as usize;
        let expected = [&file[..five], &file[five..2 * five], &file[2 * five..]];
        for (n, want) in expected.iter().enumerate() {
            let part = &seen[2 + n];
            assert!(part
                .line
                .starts_with(&format!("POST {DATASOURCE}/uploads/{UPLOAD_ID}?")));
            assert_eq!(part.body.len(), want.len(), "part {}", n + 1);
            assert!(part.body == *want, "part {} has the wrong bytes", n + 1);
        }
        assert!(seen[5]
            .line
            .starts_with(&format!("POST {DATASOURCE}/uploads/{UPLOAD_ID}/commit?")));
        let _ = std::fs::remove_file(path);
    }

    fn answer(status: &'static str, message: &str) -> (&'static str, String) {
        (status, format!(r#"{{"message":"{message}"}}"#))
    }

    fn fix_of(err: anyhow::Error) -> String {
        err.downcast::<CliError>()
            .expect("a CliError")
            .fix
            .expect("a fix")
    }

    #[test]
    fn a_datasource_that_cannot_be_read_is_not_created() {
        // One answer only: a create sent after the 403 would fail to connect.
        let (server, base_url) = serve(vec![answer("403 Forbidden", "Forbidden")]);
        let path = file_of(10);
        let err = upload(&pointed_at(&base_url), &path, &[]).expect_err("the GET is refused");

        let cli = err.downcast::<CliError>().expect("a CliError");
        assert_eq!(cli.status, Some(403));
        assert_eq!(server.join().expect("the server thread").len(), 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_part_refused_for_its_format_is_not_worth_running_again() {
        let refused = answer("422 Unprocessable Entity", "Unsupported file format");
        let (server, base_url) = serve(vec![ok(), started(), refused]);
        let path = file_of(10);
        let fix = fix_of(upload(&pointed_at(&base_url), &path, &[]).expect_err("refused"));

        assert!(fix.contains("was not committed"), "{fix}");
        assert!(!fix.contains("Run the command again"), "{fix}");
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_part_the_server_failed_says_to_run_again() {
        let unavailable = answer("503 Service Unavailable", "Try later");
        let (server, base_url) = serve(vec![ok(), started(), unavailable]);
        let path = file_of(10);
        let fix = fix_of(upload(&pointed_at(&base_url), &path, &[]).expect_err("a 503"));

        assert!(fix.contains("Run the command again"), "{fix}");
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_refused_commit_says_the_upload_was_not_committed() {
        let refused = answer("400 Bad Request", "Unknown key");
        let (server, base_url) = serve(vec![ok(), started(), ok(), refused]);
        let path = file_of(10);
        let err = upload(&pointed_at(&base_url), &path, &[]).expect_err("the commit is refused");

        let cli = err.downcast::<CliError>().expect("a CliError");
        assert_eq!(cli.message, "Commit: Unknown key");
        let fix = cli.fix.expect("a fix");
        assert!(fix.contains("was not committed"), "{fix}");
        assert!(!fix.contains("may have been committed"), "{fix}");
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_rejected_token_keeps_its_advice_ahead_of_the_upload_note() {
        let auth_fix = |err: anyhow::Error| match err.downcast::<CliError>() {
            Ok(cli) if cli.status == Some(401) => cli
                .with_remedy(Remedy::default().with_fix("Log in again."))
                .into(),
            Ok(cli) => cli.into(),
            Err(other) => other,
        };
        let token = Token {
            token: Some("pk.test".to_string()),
            refresh: None,
        };
        let rejected = answer("401 Unauthorized", "Not Authorized - Invalid Token");
        let (server, base_url) = serve(vec![ok(), started(), rejected]);
        let path = file_of(10);
        let err = upload_with(&pointed_at(&base_url), &path, &[], token, &auth_fix)
            .expect_err("the part's token is rejected");

        let fix = fix_of(err);
        assert!(fix.starts_with("Log in again."), "{fix}");
        assert!(fix.contains("was not committed"), "{fix}");
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }
}
