//! `mapbox db datasources upload`: sends a file to a datasource, creating the
//! datasource first if it doesn't exist.
//!
//! A file of up to one part's size, 100 MiB, goes up as a `type=singlepart`
//! upload: one request that carries the whole file and commits it, so its
//! answer is the upload's state. `--singlepart` sends a file of up to 300 MiB,
//! the most one request can carry, the same way. A larger file goes up as a
//! `type=multipart` upload, of up to 1024 MiB: a request that starts it, its
//! parts, several at once (`config set upload-concurrency`), and a commit that
//! lists every part's number and `etag`. Nothing is ingested before the
//! commit, so a failure on the way there leaves nothing to clean up, and a
//! part that fails for want of an answer is sent again.
//!
//! `spec::WITHHELD_OPERATIONS` keeps the upload steps from being commands of
//! their own; this sends them, with their path and query parameters read from
//! the datasources spec.

use std::collections::{BTreeMap, VecDeque};
use std::fs::File;
use std::io::{IsTerminal, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::Result;
use clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use reqwest::blocking::{Body, Client, RequestBuilder};
use serde_json::{json, Value};

use crate::executor::{self, RunFlags};
use crate::http::{self, Payload};
use crate::output::{self, style, CliError, Mode};
use crate::remedy::{self, Remedy};
use crate::spec::{Operation, ServiceSpec};
use crate::wait::{self, Check, Follow};

pub const SERVICE: &str = "db";
/// The command group under [`SERVICE`] the datasources operations are in.
pub const GROUP: &str = "datasources";
pub const COMMAND: &str = "upload";

const ID_ARG: &str = "id";
const FILE_ARG: &str = "file";
const SINGLEPART_ARG: &str = "singlepart";

const DRY_RUN_HELP: &str = "Print the requests this would send, then exit without sending them";

/// Set by the command rather than by a flag.
const TYPE_PARAM: &str = "type";
const SINGLEPART: &str = "singlepart";
const MULTIPART: &str = "multipart";
const OPERATION_PARAM: &str = "operation";
const PART_NUMBER_PARAM: &str = "part_number";
const UPLOAD_ID_ARG: &str = "uploadId";
/// Stands in for the upload id in a dry run, which has none yet. Not
/// `{upload_id}`, which `operation_url` would read as a parameter it lacks.
const UPLOAD_ID_PLACEHOLDER: &str = "UPLOAD_ID";

/// What running an upload again would do, should the first have been
/// committed. `append` is the API's default.
#[derive(Clone, Copy)]
pub(crate) enum UploadOperation {
    Append,
    Overwrite,
}

const ACCESS_TOKEN: &str = "access_token";

const OCTET_STREAM: &str = "application/octet-stream";
const JSON: &str = "application/json";

/// Sends every request to this base URL instead of the spec's, so
/// `tests/datasources_upload.rs` can run the command against a loopback
/// server. A production build ignores it, see `http::url_override`.
pub(crate) const BASE_URL_ENV: &str = "MAPBOX_INTERNAL_DATASOURCES_URL";

/// A 2xx answer that isn't an upload's state.
const UNEXPECTED_RESPONSE: &str = "unexpected_response";
/// A file over the size limit. The code stays when the limit is raised.
const FILE_TOO_LARGE: &str = "file_too_large";
/// A file whose size changed between the check and the end of the request.
const FILE_CHANGED: &str = "file_changed";

const MIB: u64 = 1024 * 1024;
/// api-sources' `MAX_CHUNK_SIZE_MB`, which it counts in MiB: the most one
/// request can carry.
const MAX_SINGLEPART_MIB: u64 = 300;
/// api-sources' `MAX_UPLOAD_SIZE_MB`, the spec's 1 GiB. Checked here too, so
/// an oversized file fails before it is sent rather than after.
pub(crate) const MAX_FILE_SIZE_MIB: u64 = 1024;
/// Also where multipart starts: a file that fits in one part goes up in one
/// request. Above the API's 5 MiB minimum and under [`MAX_SINGLEPART_MIB`].
const PART_SIZE_MIB: u64 = 100;
/// Each part, and the commit, is sent at most this many times. The API
/// replaces a part sent again under the same number, and answers a commit
/// sent again after one that went through with a 409.
const ATTEMPTS: u32 = 3;

/// Where an upload is split. Only tests use other sizes than [`SIZES`].
#[derive(Clone, Copy)]
pub(crate) struct Sizes {
    /// The largest file one request takes.
    pub singlepart: u64,
    /// Every part's size but the last one's.
    pub part: u64,
    /// The largest file an upload takes.
    pub max: u64,
}

pub(crate) const SIZES: Sizes = Sizes {
    singlepart: MAX_SINGLEPART_MIB * MIB,
    part: PART_SIZE_MIB * MIB,
    max: MAX_FILE_SIZE_MIB * MIB,
};

/// How a file goes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Transport {
    Singlepart,
    /// `parts` parts of `part` bytes, the last one shorter.
    Multipart {
        part: u64,
        parts: u64,
    },
}

impl Transport {
    /// Part `number`'s offset into a file of `size` bytes, and its length.
    fn range(part: u64, number: u64, size: u64) -> (u64, u64) {
        let offset = (number - 1) * part;
        (offset, part.min(size - offset))
    }
}

/// 1 Mbit/s, the uplink `http::TRANSFER_TIMEOUT` is sized for (about 110 MB
/// in its 15 minutes). A larger file gets time at the same rate.
const SLOWEST_UPLINK_BYTES_PER_SECOND: u64 = 125_000;

/// The spec operations an upload sends, by their `x-mapbox-cli-command`.
pub(crate) struct Steps<'a> {
    pub get: &'a Operation,
    pub create: &'a Operation,
    pub start: &'a Operation,
    pub part: &'a Operation,
    pub commit: &'a Operation,
    pub status: &'a Operation,
}

impl<'a> Steps<'a> {
    /// `None` if the spec lost one of them, which leaves `upload` out of the
    /// command tree instead of failing every command at startup.
    /// `the_bundled_spec_has_every_step` fails CI first.
    pub(crate) fn of(svc: &'a ServiceSpec) -> Option<Self> {
        let find = |name: &str| {
            svc.operations
                .iter()
                .find(|op| op.command_path == [GROUP, name])
        };
        Some(Steps {
            get: find("get")?,
            create: find("create")?,
            start: find("upload-init")?,
            part: find("upload-part")?,
            commit: find("upload-commit")?,
            status: find("upload-status")?,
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
            format!(
                "Upload a file to a datasource, creating the datasource if it doesn't exist.\n\n\
                 A file of up to {PART_SIZE_MIB} MiB is sent in one request, which commits \
                 the upload. A larger one, up to {MAX_FILE_SIZE_MIB} MiB, is sent in parts of \
                 {PART_SIZE_MIB} MiB, {} at once unless `mapbox config set upload-concurrency` \
                 says otherwise, and committed once every part has arrived. A part that gets \
                 no answer is sent again. `--singlepart` sends a file of up to \
                 {MAX_SINGLEPART_MIB} MiB in one request instead. The command then waits until \
                 the API has ingested the file; with `--no-wait` it returns at once, and \
                 `mapbox db datasources upload-status` reports on the ingestion.\n\n\
                 The format is read from the file itself: GeoJSON or line-delimited GeoJSON, \
                 gzip-compressed or not, or another common geospatial format such as KML, GPX \
                 or FlatGeobuf.",
                crate::config::DEFAULT_UPLOAD_CONCURRENCY
            ),
            SERVICE,
        ))
        .arg(Arg::new(ID_ARG).required(true).help(id_help))
        .arg(
            Arg::new(FILE_ARG)
                .required(true)
                .value_parser(value_parser!(PathBuf))
                .help(format!("The file to upload, up to {MAX_FILE_SIZE_MIB} MiB")),
        )
        .arg(
            Arg::new(SINGLEPART_ARG)
                .long(SINGLEPART_ARG)
                .action(ArgAction::SetTrue)
                .help(format!(
                    "Send the file in one request even if it is over {PART_SIZE_MIB} MiB, up to \
                     {MAX_SINGLEPART_MIB} MiB"
                )),
        )
        .arg(executor::dry_run_arg(DRY_RUN_HELP))
        .args(wait::args(wait::Default::Wait));

    for param in steps.flag_params() {
        cmd = cmd.arg(crate::param_flag(param, false));
    }
    Some(cmd)
}

/// The budget for sending the file, when `--timeout` or `MAPBOX_TIMEOUT`
/// named none.
fn upload_budget(asked: Option<Duration>, file_size: u64) -> Duration {
    asked.unwrap_or_else(|| {
        http::TRANSFER_TIMEOUT.max(Duration::from_secs(
            file_size / SLOWEST_UPLINK_BYTES_PER_SECOND,
        ))
    })
}

/// The token each request is sent with.
///
/// A login's comes with `refresh`, which is asked again before every
/// request: `auth::load_fresh_credentials` swaps it for a new one when it has
/// under five minutes left, and a slow upload can start well after the
/// command did. A token from `--token` or the environment can't be refreshed
/// and has no `refresh`. `username` is the account it is sent for.
pub struct Token<'a> {
    pub token: Option<String>,
    pub refresh: Option<&'a dyn Fn() -> Option<String>>,
    pub username: Option<&'a str>,
}

impl Token<'_> {
    pub(crate) fn current(&mut self) -> Option<&str> {
        if let Some(fresh) = self.refresh.and_then(|refresh| refresh()) {
            self.token = Some(fresh);
        }
        self.token.as_deref()
    }
}

pub(crate) fn with_token(token: Option<&str>, extra: &[(String, String)]) -> Vec<(String, String)> {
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
    token: Token<'_>,
    auth_fix: &dyn Fn(anyhow::Error) -> anyhow::Error,
    flags: RunFlags,
    mode: Mode,
    clock: &dyn wait::Clock,
) -> Result<()> {
    let concurrency = crate::config::upload_concurrency();
    run_sized(
        svc,
        matches,
        token,
        auth_fix,
        flags,
        mode,
        (clock, &wait::SystemClock),
        (SIZES, concurrency),
    )
}

/// [`run`], with the sizes and concurrency tests choose.
#[allow(clippy::too_many_arguments)]
fn run_sized(
    svc: &ServiceSpec,
    matches: &ArgMatches,
    mut token: Token<'_>,
    auth_fix: &dyn Fn(anyhow::Error) -> anyhow::Error,
    flags: RunFlags,
    mode: Mode,
    (clock, pause): (&dyn wait::Clock, &dyn Pause),
    (sizes, concurrency): (Sizes, u32),
) -> Result<()> {
    let username = token.username;
    let redirected = http::url_override(BASE_URL_ENV).map(|base| pointed_at(svc, &base));
    let svc = redirected.as_ref().unwrap_or(svc);
    let steps = Steps::of(svc).expect("`upload` is only a command when the spec has every step");
    let id = matches
        .get_one::<String>(ID_ARG)
        .expect("the id is required");
    let path = matches
        .get_one::<PathBuf>(FILE_ARG)
        .expect("the file is required");

    let size = checked_size(path, sizes)?;
    let transport = transport(path, size, matches.get_flag(SINGLEPART_ARG), sizes)?;

    let datasource_url = executor::operation_url(steps.get, username, &[(ID_ARG, id)])?;
    let create_url = executor::operation_url(steps.create, username, &[(ID_ARG, id)])?;

    let extra = executor::extra_query_from_env();
    let mut upload_params = vec![];
    for param in steps.flag_params() {
        if let Some(value) = matches.get_one::<String>(&param.arg_name) {
            upload_params.push((param.name.clone(), value.clone()));
        }
    }
    let overwrites = upload_params
        .iter()
        .any(|(name, value)| name == OPERATION_PARAM && value == "overwrite");
    let operation = if overwrites {
        UploadOperation::Overwrite
    } else {
        UploadOperation::Append
    };
    let upload = Upload {
        id,
        path,
        size,
        transport,
        concurrency,
        params: upload_params,
        operation,
        limit: wait::requested(matches, wait::Default::Wait),
    };

    if flags.dry_run {
        let query = with_token(token.token.as_deref(), &extra);
        if token.token.is_none() {
            output::progress(
                "Note: no access token was resolved, so the real requests would be unauthenticated.",
            );
        }
        let mut planned = vec![
            Planned::new("GET", &datasource_url, &query),
            Planned::new("POST", &create_url, &query).note("only if the datasource doesn't exist"),
        ];
        planned.extend(planned_upload(&steps, username, &upload, &query)?);
        return describe(mode, path, size, &planned);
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

    match send(
        &sender,
        &steps,
        &upload,
        &mut token,
        &extra,
        mode,
        (clock, pause),
    )? {
        Sent::Answered(state) => output::emit_value(mode, &state, None, Some(SERVICE), None),
        Sent::Waited(state) => {
            wait::print_final(mode, SERVICE, &state)?;
            failure(&state, Some(id), username).map_or(Ok(()), Err)
        }
    }
}

/// The file's size, refusing one this can't upload before anything is sent.
pub(crate) fn uploadable_size(path: &Path) -> Result<u64> {
    checked_size(path, SIZES)
}

fn checked_size(path: &Path, sizes: Sizes) -> Result<u64> {
    let size = file_size(path)?;
    if size > sizes.max {
        return Err(too_large(
            path,
            size,
            sizes.max,
            "a datasource upload takes",
            &format!(
                "Nothing was sent. Split it between features into files of up to {}, \
                 compressing each on its own, and upload each one: `append`, the default \
                 operation, adds each to the branch, and `--operation overwrite` on the first \
                 replaces the data.",
                mebibytes_whole(sizes.max)
            ),
        ));
    }
    Ok(size)
}

/// How a file of `size` bytes goes up: in one request if it fits in one part
/// or `singlepart` asks for it, in parts otherwise.
pub(crate) fn transport(
    path: &Path,
    size: u64,
    singlepart: bool,
    sizes: Sizes,
) -> Result<Transport> {
    if singlepart && size > sizes.singlepart {
        return Err(too_large(
            path,
            size,
            sizes.singlepart,
            "one request takes",
            "Nothing was sent. Leave out `--singlepart` to send it in parts.",
        ));
    }
    if singlepart || size <= sizes.part {
        return Ok(Transport::Singlepart);
    }
    Ok(Transport::Multipart {
        part: sizes.part,
        parts: size.div_ceil(sizes.part),
    })
}

fn too_large(path: &Path, size: u64, limit: u64, what: &str, fix: &str) -> anyhow::Error {
    CliError::new(
        FILE_TOO_LARGE,
        format!(
            "`{}` is {}, over the {} {what}",
            path.display(),
            mebibytes(size),
            mebibytes_whole(limit)
        ),
    )
    .with_remedy(Remedy::default().with_fix(fix))
    .into()
}

/// One upload to a datasource that exists.
pub(crate) struct Upload<'a> {
    pub id: &'a str,
    pub path: &'a Path,
    /// From [`uploadable_size`].
    pub size: u64,
    /// From [`transport`].
    pub transport: Transport,
    /// How many parts are sent at once.
    pub concurrency: u32,
    /// The start step's query besides its `type`: `--operation` and
    /// `--branch`.
    pub params: Vec<(String, String)>,
    pub operation: UploadOperation,
    /// How long to wait for the ingestion, or `None` not to.
    pub limit: Option<Duration>,
}

/// How [`send`] ended, short of an error.
pub(crate) enum Sent {
    /// Not waited on: the upload's state as the API answered it.
    Answered(Value),
    /// Waited on until the API was done. May be a `failed` or `retry` that
    /// [`failure`] turns into an error, once the state has been printed.
    Waited(Value),
}

/// The requests [`send`] sends for `upload`, for a dry run. `query` carries
/// the token.
pub(crate) fn planned_upload(
    steps: &Steps<'_>,
    username: Option<&str>,
    upload: &Upload<'_>,
    query: &[(String, String)],
) -> Result<Vec<Planned>> {
    let id = upload.id;
    let upload_url = executor::operation_url(steps.start, username, &[(ID_ARG, id)])?;
    let start_query = |kind: &str| {
        [
            query.to_vec(),
            vec![(TYPE_PARAM.to_string(), kind.to_string())],
            upload.params.clone(),
        ]
        .concat()
    };
    let Transport::Multipart { part, parts } = upload.transport else {
        return Ok(vec![Planned::new(
            "POST",
            &upload_url,
            &start_query(SINGLEPART),
        )
        .file(upload.size)]);
    };

    let ids = [(ID_ARG, id), (UPLOAD_ID_ARG, UPLOAD_ID_PLACEHOLDER)];
    let part_url = executor::operation_url(steps.part, username, &ids)?;
    let commit_url = executor::operation_url(steps.commit, username, &ids)?;
    let mut planned = vec![
        Planned::new("POST", &upload_url, &start_query(MULTIPART)).note(&format!(
            "starts the upload; its {parts} parts are then sent {} at once",
            upload.concurrency
        )),
    ];
    for number in 1..=parts {
        let (offset, len) = Transport::range(part, number, upload.size);
        let part_query = [
            query.to_vec(),
            vec![(PART_NUMBER_PARAM.to_string(), number.to_string())],
        ]
        .concat();
        planned.push(Planned::new("POST", &part_url, &part_query).part(offset, len));
    }
    planned.push(
        Planned::new("POST", &commit_url, query).note("every part's number and etag, as JSON"),
    );
    Ok(planned)
}

/// Sends the file and, given a limit, waits for its ingestion. Prints
/// progress, and leaves the result to the caller.
pub(crate) fn send(
    sender: &Sender<'_>,
    steps: &Steps<'_>,
    upload: &Upload<'_>,
    token: &mut Token<'_>,
    extra: &[(String, String)],
    mode: Mode,
    (clock, pause): (&dyn wait::Clock, &dyn Pause),
) -> Result<Sent> {
    let Upload { id, path, size, .. } = *upload;
    let (flags, matches, username) = (sender.flags, sender.matches, sender.username);
    let client = sender.client;

    let started = Instant::now();
    let (state, upload_id) = match upload.transport {
        Transport::Singlepart => {
            output::progress(&format!(
                "Uploading {} ({})",
                path.display(),
                mebibytes(size)
            ));
            send_whole(sender, steps, upload, token, extra)?
        }
        Transport::Multipart { parts, .. } => {
            output::progress(&format!(
                "Uploading {} ({}) in {parts} parts, {} at once",
                path.display(),
                mebibytes(size),
                upload.concurrency.min(parts as u32)
            ));
            send_parts(sender, steps, upload, token, extra, clock, pause)?
        }
    };
    // The meter clears its line, so this is what is left of it on screen.
    output::progress(&uploaded_line(
        size,
        started.elapsed(),
        style::enabled(std::io::stderr().is_terminal()),
    ));
    let upload_id = upload_id.as_str();
    let status_action = status_command(id, upload_id, username);

    let (Some(limit), Some(_)) = (upload.limit, status_action.as_ref()) else {
        return Ok(Sent::Answered(state));
    };
    if wait::upload_done(&state) {
        return Ok(Sent::Answered(state));
    }

    let request = executor::StatusRequest {
        client,
        method: reqwest::Method::GET,
        url: executor::operation_url(
            steps.status,
            username,
            &[(ID_ARG, id), (UPLOAD_ID_ARG, upload_id)],
        )?,
        query: extra.to_vec(),
        headers: vec![],
        referer: flags.referer,
        budget: http::budget(flags.timeout, Payload::Bounded),
        debug: flags.debug,
    };
    let follow = Follow {
        mode,
        service: SERVICE,
        limit,
        what: format!("upload {upload_id}"),
        resume: status_action.map(|action| format!("{action} --wait")),
        already: Some(format!("upload {upload_id} was already committed")),
        summary: |state| state["status"].as_str().map(String::from),
        failed: |state| failure(state, None, None).is_some(),
    };
    let auth_fix = sender.auth_fix;
    let delay = wait::server_delay(Some(&state), None);
    let state = follow.wait(clock, &state, delay, |remaining| {
        let remedy =
            |status, text: &str| remedy::for_http(status, steps.status, matches, username, text);
        // A refresh can take a request of its own. Its time comes off what is
        // left, though the deadline can't cut it short.
        let refreshing = Instant::now();
        let current = token.current().map(String::from);
        let remaining = remaining.saturating_sub(refreshing.elapsed());
        match request.check(current.as_deref(), remaining, &remedy) {
            Ok(reply) if wait::upload_done(&reply.body) => Check::Done(reply.body),
            Ok(reply) => Check::Pending {
                delay: wait::server_delay(Some(&reply.body), reply.retry_after.as_deref()),
                state: reply.body,
            },
            Err(Check::Fatal(err)) => Check::Fatal(auth_fix(err)),
            Err(check) => check,
        }
    })?;
    Ok(Sent::Waited(state))
}

/// A singlepart upload: one request that sends the file and commits it.
/// Returns the upload's state and id.
fn send_whole(
    sender: &Sender<'_>,
    steps: &Steps<'_>,
    upload: &Upload<'_>,
    token: &mut Token<'_>,
    extra: &[(String, String)],
) -> Result<(Value, String)> {
    let Upload {
        id,
        path,
        size,
        operation,
        ..
    } = *upload;
    let (flags, username) = (sender.flags, sender.username);
    let upload_url = executor::operation_url(steps.start, username, &[(ID_ARG, id)])?;

    let upload_query = [
        with_token(token.current(), extra),
        vec![(TYPE_PARAM.to_string(), SINGLEPART.to_string())],
        upload.params.clone(),
    ]
    .concat();
    let sent = Arc::new(AtomicU64::new(0));
    let body = file_body(
        path,
        0,
        size,
        &[Arc::clone(&sent)],
        Arc::new(AtomicBool::new(false)),
    )?;
    let meter = Meter::start(Arc::clone(&sent), size);
    let answer = sender.exchange(
        "POST",
        &upload_url,
        &upload_query,
        Some((body, OCTET_STREAM)),
        upload_budget(flags.timeout, size),
    );
    drop(meter);
    let answer = answer.map_err(|err| match shrunk(path, size, &sent) {
        Some(now) => cut_short(path, size, now),
        None => not_uploaded(err, id, operation),
    })?;
    if !answer.is_success() {
        return Err(not_uploaded(
            sender.failure(steps.start, &answer),
            id,
            operation,
        ));
    }
    let (http_status, request_id) = (answer.status, answer.request_id.clone());
    let state = parse_state(answer).map_err(|err| accepted_unreadable(err, id))?;

    // A 200 with a multipart session is what the API answers when it ignores
    // `type=singlepart`: the file went nowhere, and this sends no parts.
    if let Some(kind) = state["upload_type"]
        .as_str()
        .filter(|kind| *kind != SINGLEPART)
    {
        let mut err = CliError::new(
            UNEXPECTED_RESPONSE,
            format!("Upload: the API started a `{kind}` upload rather than a singlepart one"),
        )
        .with_request_id(request_id)
        .with_remedy(Remedy::default().with_fix(
            "Nothing was ingested: that kind of upload takes the file in later requests, which \
             this command doesn't send.",
        ));
        err.status = Some(http_status);
        err.body = Some(state);
        return Err(err.into());
    }

    // Required by the spec. Without it a 2xx is no upload's state, though the
    // API still accepted the file.
    let Some(upload_id) = state["upload_id"]
        .as_str()
        .filter(|upload_id| !upload_id.is_empty())
        .map(str::to_string)
    else {
        let mut err = CliError::new(
            UNEXPECTED_RESPONSE,
            format!("The API answered {http_status} without an upload id"),
        )
        .with_request_id(request_id);
        err.status = Some(http_status);
        err.body = Some(state);
        return Err(accepted_unreadable(err.into(), id));
    };
    let named = format!("Upload {upload_id}");
    let status_action = status_command(id, &upload_id, username);

    if let Some(err) = failure(&state, Some(id), username) {
        return Err(err);
    }

    // The request sent the bytes there were at the start. A file still being
    // written has more by now, and the upload was committed without them. Read
    // leniently: a file deleted since then says nothing about what was sent,
    // and an error here would look like an upload that never happened.
    let now = std::fs::metadata(path).map(|metadata| metadata.len()).ok();
    if let Some(now) = now.filter(|now| *now != size) {
        return Err(CliError::new(
            FILE_CHANGED,
            format!(
                "`{}` changed size during the upload, from {size} to {now} bytes",
                path.display()
            ),
        )
        .with_remedy(
            Remedy::default()
                .with_fix(&format!(
                    "{named} was committed with the first {size} bytes. If the file was still \
                     being written, its last record may be cut off."
                ))
                .with_action(status_action),
        )
        .into());
    }
    Ok((state, upload_id))
}

/// What became of one request for a part.
struct PartSent {
    number: u64,
    attempt: u32,
    answer: Result<Answer>,
    /// To be sent again, with a token read afresh.
    again: bool,
}

/// A multipart upload: start it, send its parts, commit them. Returns the
/// upload's state and id.
fn send_parts(
    sender: &Sender<'_>,
    steps: &Steps<'_>,
    upload: &Upload<'_>,
    token: &mut Token<'_>,
    extra: &[(String, String)],
    clock: &dyn wait::Clock,
    pause: &dyn Pause,
) -> Result<(Value, String)> {
    let Upload { id, path, size, .. } = *upload;
    let Transport::Multipart { part, parts } = upload.transport else {
        unreachable!("only a multipart upload is sent in parts");
    };
    let (flags, username) = (sender.flags, sender.username);
    let upload_id = start_multipart(sender, steps, upload, token, extra)?;
    let ids = [(ID_ARG, id), (UPLOAD_ID_ARG, upload_id.as_str())];
    let part_url = executor::operation_url(steps.part, username, &ids)?;
    let commit_url = executor::operation_url(steps.commit, username, &ids)?;
    let named = format!("Upload {upload_id}");

    let sent = Arc::new(AtomicU64::new(0));
    let meter = Meter::start(Arc::clone(&sent), size);
    let concurrency = u64::from(upload.concurrency.max(1));
    let sharing = concurrency.min(parts);
    let cancel = Arc::new(AtomicBool::new(false));
    let etags = std::thread::scope(|scope| -> Result<BTreeMap<u64, String>> {
        let (done, results) = mpsc::channel::<PartSent>();
        let mut etags = BTreeMap::new();
        let mut again: VecDeque<(u64, u32)> = VecDeque::new();
        let (mut next, mut in_flight) = (1, 0);
        let mut failed = None;
        loop {
            // Nothing new starts after a failure, and the parts in flight
            // stop at their next read: their reader errs, and the request
            // ends with it.
            if failed.is_some() {
                cancel.store(true, Ordering::Relaxed);
            }
            while failed.is_none()
                && in_flight < concurrency
                && (!again.is_empty() || next <= parts)
            {
                let (number, attempt) = again.pop_front().unwrap_or_else(|| {
                    next += 1;
                    (next - 1, 1)
                });
                let (offset, len) = Transport::range(part, number, size);
                let query = [
                    with_token(token.current(), extra),
                    vec![(PART_NUMBER_PARAM.to_string(), number.to_string())],
                ]
                .concat();
                let counted = Arc::new(AtomicU64::new(0));
                let counters = [Arc::clone(&sent), Arc::clone(&counted)];
                let (sent, cancel) = (Arc::clone(&sent), Arc::clone(&cancel));
                let (done, part_url) = (done.clone(), &part_url);
                let client = sender.client;
                let jitter = clock.jitter();
                scope.spawn(move || {
                    let answer = file_body(path, offset, len, &counters, Arc::clone(&cancel))
                        .and_then(|body| {
                            exchange(
                                client,
                                flags.debug,
                                "POST",
                                part_url,
                                &query,
                                Some((body, OCTET_STREAM)),
                                // The parts in flight share the uplink.
                                upload_budget(flags.timeout, len * sharing),
                            )
                        });
                    // Not after the upload was stopped, which ends a part's
                    // request too, nor when the file ran out under the
                    // request: sending it again would only fail the same way.
                    let wait = retry_wait(&answer, attempt, jitter)
                        .filter(|_| !cancel.load(Ordering::Relaxed))
                        .filter(|_| answer.is_ok() || shorter_than(path, offset + len).is_none());
                    if let Some(wait) = wait {
                        sent.fetch_sub(counted.load(Ordering::Relaxed), Ordering::Relaxed);
                        if flags.debug {
                            output::debug(&format!(
                                "part {number} failed, sending it again in {}",
                                crate::workflow::progress::elapsed(wait)
                            ));
                        }
                        pause.pause(wait, &cancel);
                    }
                    let _ = done.send(PartSent {
                        number,
                        attempt,
                        answer,
                        again: wait.is_some(),
                    });
                });
                in_flight += 1;
            }
            if in_flight == 0 {
                break;
            }
            let PartSent {
                number,
                attempt,
                answer,
                again: send_again,
            } = results.recv().expect("every part sends its result");
            in_flight -= 1;
            if failed.is_some() {
                continue;
            }
            if send_again {
                again.push_back((number, attempt + 1));
                continue;
            }
            let (offset, len) = Transport::range(part, number, size);
            match answer {
                Ok(answer) if answer.is_success() => match part_etag(answer) {
                    Ok(etag) => {
                        etags.insert(number, etag);
                    }
                    Err(err) => failed = Some(err),
                },
                Ok(answer) => {
                    failed = Some(throttled(sender.failure(steps.part, &answer), &answer))
                }
                Err(err) => {
                    failed = Some(match shorter_than(path, offset + len) {
                        Some(now) => cut_short(path, size, now),
                        None => err,
                    });
                }
            }
        }
        failed.map_or(Ok(etags), Err)
    });
    let etags = etags.map_err(|err| part_failed(err, &named))?;

    // The parts hold the bytes there were at the start. Committing a file
    // still being written would cut its last record off.
    if let Some(now) = std::fs::metadata(path)
        .map(|metadata| metadata.len())
        .ok()
        .filter(|now| *now != size)
    {
        return Err(CliError::new(
            FILE_CHANGED,
            format!(
                "`{}` changed size during the upload, from {size} to {now} bytes",
                path.display()
            ),
        )
        .with_remedy(Remedy::default().with_fix(&format!(
            "Nothing was ingested: {named} was not committed. Run the command again once the \
             file is complete."
        )))
        .into());
    }

    let state = commit(
        sender,
        steps,
        upload,
        token,
        extra,
        clock,
        &upload_id,
        &commit_url,
        &etags,
    );
    drop(meter);
    let state = state?;
    if let Some(err) = failure(&state, Some(id), username) {
        return Err(err);
    }
    Ok((state, upload_id))
}

/// Starts a multipart upload and returns its id. Nothing is ingested until
/// the commit, so any failure here leaves nothing behind.
fn start_multipart(
    sender: &Sender<'_>,
    steps: &Steps<'_>,
    upload: &Upload<'_>,
    token: &mut Token<'_>,
    extra: &[(String, String)],
) -> Result<String> {
    let upload_url = executor::operation_url(steps.start, sender.username, &[(ID_ARG, upload.id)])?;
    let query = [
        with_token(token.current(), extra),
        vec![(TYPE_PARAM.to_string(), MULTIPART.to_string())],
        upload.params.clone(),
    ]
    .concat();
    let answer = sender
        .exchange(
            "POST",
            &upload_url,
            &query,
            None,
            sender.budget(Payload::Bounded),
        )
        .map_err(|err| nothing_ingested(err, "Upload: "))?;
    if !answer.is_success() {
        return Err(nothing_ingested(
            sender.failure(steps.start, &answer),
            "Upload: ",
        ));
    }
    let (http_status, request_id) = (answer.status, answer.request_id.clone());
    let state = parse_state(answer).map_err(|err| nothing_ingested(err, "Upload: "))?;
    match state["upload_id"].as_str().filter(|id| !id.is_empty()) {
        Some(upload_id) => Ok(upload_id.to_string()),
        None => {
            let mut err = CliError::new(
                UNEXPECTED_RESPONSE,
                format!("The API answered {http_status} without an upload id"),
            )
            .with_request_id(request_id);
            err.status = Some(http_status);
            err.body = Some(state);
            Err(nothing_ingested(err.into(), "Upload: "))
        }
    }
}

/// Commits a multipart upload's parts and returns its state. A commit that
/// got no answer is sent again: if the first went through, the second gets a
/// 409, and the upload's state is read instead.
#[allow(clippy::too_many_arguments)]
fn commit(
    sender: &Sender<'_>,
    steps: &Steps<'_>,
    upload: &Upload<'_>,
    token: &mut Token<'_>,
    extra: &[(String, String)],
    clock: &dyn wait::Clock,
    upload_id: &str,
    commit_url: &str,
    etags: &BTreeMap<u64, String>,
) -> Result<Value> {
    let parts: Vec<Value> = etags
        .iter()
        .map(|(number, etag)| json!({ "part_number": number, "etag": etag }))
        .collect();
    let body = json!({ "parts": parts }).to_string();
    let status_action = status_command(upload.id, upload_id, sender.username);
    let named = format!("Upload {upload_id}");
    // An attempt that got no answer or a 5xx may have committed the upload.
    let mut maybe_committed = false;
    for attempt in 1..=ATTEMPTS {
        let query = with_token(token.current(), extra);
        let answer = sender.exchange(
            "POST",
            commit_url,
            &query,
            Some((Body::from(body.clone()), JSON)),
            sender.budget(Payload::Bounded),
        );
        let wait = retry_wait(&answer, attempt, clock.jitter());
        let unanswered = match answer {
            Ok(answer) if answer.is_success() => {
                return parse_state(answer)
                    .map_err(|err| committed_unreadable(err, &named, &status_action));
            }
            Ok(answer) if answer.status == 409 => {
                return state_after_conflict(sender, steps, upload, token, extra, upload_id)
                    .map_err(|err| {
                        commit_unknown(
                            err,
                            &named,
                            "The API answered the commit with a 409",
                            &status_action,
                        )
                    });
            }
            // A 429 wasn't acted on, so it alone commits nothing.
            Ok(answer) if answer.status == 429 && wait.is_none() && !maybe_committed => {
                let mut cli = cli_of(throttled(sender.failure(steps.commit, &answer), &answer));
                cli.message = format!("{named}, commit: {}", cli.message);
                return Err(with_fix(
                    cli,
                    "Nothing was ingested: the API refused the commit for now. Running the \
                     command again starts a new upload.",
                ));
            }
            Ok(answer) if retried_status(answer.status) => {
                maybe_committed |= answer.status != 429;
                sender.failure(steps.commit, &answer)
            }
            Ok(answer) => {
                let mut cli = cli_of(sender.failure(steps.commit, &answer));
                cli.message = format!("{named}, commit: {}", cli.message);
                return Err(with_fix(
                    cli,
                    "Nothing was ingested: the API refused the commit.",
                ));
            }
            Err(err) => {
                maybe_committed = true;
                err
            }
        };
        let Some(wait) = wait else {
            return Err(commit_unknown(
                unanswered,
                &named,
                "The commit may have gone through",
                &status_action,
            ));
        };
        clock.sleep(wait);
    }
    unreachable!("the last attempt returns")
}

/// The upload's state, read after a commit answered 409: the upload was
/// already committed, or it failed.
fn state_after_conflict(
    sender: &Sender<'_>,
    steps: &Steps<'_>,
    upload: &Upload<'_>,
    token: &mut Token<'_>,
    extra: &[(String, String)],
    upload_id: &str,
) -> Result<Value> {
    let url = executor::operation_url(
        steps.status,
        sender.username,
        &[(ID_ARG, upload.id), (UPLOAD_ID_ARG, upload_id)],
    )?;
    let query = with_token(token.current(), extra);
    let answer = sender.exchange("GET", &url, &query, None, sender.budget(Payload::Bounded))?;
    if !answer.is_success() {
        return Err(sender.failure(steps.status, &answer));
    }
    parse_state(answer)
}

/// Before sending a part or the commit again when the API doesn't say: 2s,
/// then 4s. Shorter than a wait's checks, which only ask how work is going.
const RETRY_BACKOFF: wait::Backoff = wait::Backoff {
    first: Duration::from_secs(2),
    longest: Duration::from_secs(4),
};

/// An API delay longer than this ends the upload rather than holding it.
const LONGEST_RETRY_WAIT: Duration = Duration::from_secs(60);

/// How long to wait before sending a part or the commit again after
/// `answer`, or `None` not to send it again. Worked out as a wait's checks
/// are, with [`RETRY_BACKOFF`]. `jitter` spreads parts refused together.
fn retry_wait(answer: &Result<Answer>, attempt: u32, jitter: f64) -> Option<Duration> {
    if attempt >= ATTEMPTS {
        return None;
    }
    let asked = match answer {
        Ok(answer) if retried_status(answer.status) => asked_wait(answer),
        Ok(_) => return None,
        Err(_) => None,
    };
    if asked.is_some_and(|asked| asked > LONGEST_RETRY_WAIT) {
        return None;
    }
    Some(wait::backoff_delay(
        asked,
        attempt - 1,
        RETRY_BACKOFF,
        jitter,
    ))
}

/// The delay the API asked for, read as a wait's checks read it.
fn asked_wait(answer: &Answer) -> Option<Duration> {
    let body = serde_json::from_str::<Value>(&answer.text).ok();
    wait::server_delay(body.as_ref(), answer.retry_after.as_deref())
}

/// Says how long the API asked to wait, when that was too long to hold the
/// upload for, so the command isn't run again at once.
fn throttled(err: anyhow::Error, answer: &Answer) -> anyhow::Error {
    match asked_wait(answer).filter(|asked| *asked > LONGEST_RETRY_WAIT) {
        Some(asked) => with_fix(
            cli_of(err),
            &format!(
                "The API asked to wait {}.",
                crate::workflow::progress::elapsed(asked)
            ),
        ),
        None => err,
    }
}

/// The wait before a part is sent again, on the part's own thread so the
/// others go on meanwhile. Not a [`wait::Clock`], which can't cross threads.
pub(crate) trait Pause: Sync {
    /// Returns early once `cancel` is set.
    fn pause(&self, duration: Duration, cancel: &AtomicBool);
}

impl Pause for wait::SystemClock {
    fn pause(&self, duration: Duration, cancel: &AtomicBool) {
        // In steps, so a part refused meanwhile ends the wait too.
        let end = Instant::now() + duration;
        while !cancel.load(Ordering::Relaxed) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_millis(100)));
        }
    }
}

/// Answers worth sending the same request again for.
fn retried_status(status: u16) -> bool {
    status == 429 || status >= 500
}

/// A part's `etag`, which the commit lists.
fn part_etag(answer: Answer) -> Result<String> {
    let (http_status, request_id) = (answer.status, answer.request_id.clone());
    let body = parse_state(answer)?;
    match body["etag"].as_str().filter(|etag| !etag.is_empty()) {
        Some(etag) => Ok(etag.to_string()),
        None => {
            let mut err = CliError::new(
                UNEXPECTED_RESPONSE,
                format!("The API answered {http_status} without the part's etag"),
            )
            .with_request_id(request_id);
            err.status = Some(http_status);
            err.body = Some(body);
            Err(err.into())
        }
    }
}

fn cli_of(err: anyhow::Error) -> CliError {
    match err.downcast::<CliError>() {
        Ok(cli) => cli,
        Err(err) => CliError::new("request_failed", err.to_string()),
    }
}

/// After any fix already there, such as the token's, or a 429's advice to
/// back off and retry.
fn with_fix(mut cli: CliError, fix: &str) -> anyhow::Error {
    cli.fix = Some(match cli.fix.take() {
        Some(earlier) => format!("{earlier} {fix}"),
        None => fix.to_string(),
    });
    cli.into()
}

/// A failure before anything was committed.
fn nothing_ingested(err: anyhow::Error, prefix: &str) -> anyhow::Error {
    let mut cli = cli_of(err);
    cli.message = format!("{prefix}{}", cli.message);
    with_fix(cli, "Nothing was ingested.")
}

/// A part that failed, after any retries: the upload was never committed.
fn part_failed(err: anyhow::Error, named: &str) -> anyhow::Error {
    let mut cli = cli_of(err);
    if cli.code == FILE_CHANGED {
        return cli.into();
    }
    cli.message = format!("{named}, sending a part: {}", cli.message);
    with_fix(
        cli,
        "Nothing was ingested: the upload was never committed. Running the command again \
         starts a new upload.",
    )
}

/// A commit whose outcome is unknown: the upload may have been committed.
fn commit_unknown(
    err: anyhow::Error,
    named: &str,
    what: &str,
    status_action: &Option<String>,
) -> anyhow::Error {
    let mut cli = cli_of(err);
    cli.message = format!("{named}, commit: {}", cli.message);
    // A token's advice stays; a generic "retry" is the wrong first move here.
    if !matches!(cli.status, Some(401 | 403)) {
        cli.fix = None;
    }
    let cli = cli.with_remedy(Remedy::default().with_action(status_action.clone()));
    with_fix(
        cli,
        &format!(
            "{what}, so the upload may be committed. Check its state before running the \
             command again, which would start a new upload."
        ),
    )
}

/// A commit the API accepted with a body that couldn't be read.
fn committed_unreadable(
    err: anyhow::Error,
    named: &str,
    status_action: &Option<String>,
) -> anyhow::Error {
    let mut cli = cli_of(err);
    cli.message = format!("{named}, commit: {}", cli.message);
    let cli = cli.with_remedy(Remedy::default().with_action(status_action.clone()));
    with_fix(
        cli,
        "The API accepted the commit, so the upload is committed. Check its state rather than \
         running the command again, which would upload the data a second time.",
    )
}

/// `username` is spelled out because it may have been typed rather than
/// stored; without it the command would check another account's upload.
fn status_command(id: &str, upload_id: &str, username: Option<&str>) -> Option<String> {
    (!upload_id.is_empty()).then(|| {
        let account = username
            .map(|username| format!(" --username {}", remedy::shell_quoted(username)))
            .unwrap_or_default();
        format!(
            "mapbox {SERVICE} {GROUP} upload-status {} {}{account}",
            remedy::shell_quoted(id),
            remedy::shell_quoted(upload_id)
        )
    })
}

/// The error an upload the API reports as `failed` or `retry` exits with.
/// Shared with `upload-status --wait`. `id` is the datasource's, when the
/// state may not carry it.
pub fn failure(state: &Value, id: Option<&str>, username: Option<&str>) -> Option<anyhow::Error> {
    let status @ ("failed" | "retry") = state["status"].as_str()? else {
        return None;
    };
    let upload_id = state["upload_id"].as_str().unwrap_or_default();
    let upload = if upload_id.is_empty() {
        "The upload".to_string()
    } else {
        format!("Upload {upload_id}")
    };
    let why = match &state["error"] {
        Value::String(text) => text.clone(),
        Value::Null => "the API gave no reason".to_string(),
        other => other.to_string(),
    };
    let fix = if status == "retry" {
        "Nothing was ingested. The API calls this error transient: running `mapbox db datasources \
         upload` again starts a new upload."
    } else {
        "Nothing was ingested. The API calls this error unrecoverable, so uploading the same \
         file again would fail the same way."
    };
    let action = id
        .or(state["id"].as_str())
        .and_then(|id| status_command(id, upload_id, username));
    Some(
        CliError::new(
            "upload_failed",
            format!("{upload} ended as `{status}`: {why}"),
        )
        .with_remedy(Remedy::default().with_fix(fix).with_action(action))
        .into(),
    )
}

/// The upload request's failure, with what it means for the data.
///
/// A 4xx other than 409 refused the upload, so nothing was ingested. A 2xx
/// whose body couldn't be read accepted it. A request that got no answer, a
/// 5xx or a 409 may still have committed it, and running the command again
/// with `append` would then add the data twice. Without the upload's id
/// there's no looking it up, so this points at the datasource's branches
/// instead.
fn not_uploaded(err: anyhow::Error, id: &str, operation: UploadOperation) -> anyhow::Error {
    let mut cli = match err.downcast::<CliError>() {
        Ok(cli) => cli,
        Err(err) => return err,
    };
    if matches!(cli.status, Some(200..=299)) {
        return accepted_unreadable(cli.into(), id);
    }
    cli.message = format!("Upload: {}", cli.message);
    match cli.status {
        Some(status @ 400..=499) if status != 409 => {
            // After any fix already there, such as the token's, or a 429's
            // advice to back off and retry.
            let fix = "Nothing was ingested.";
            cli.fix = Some(match cli.fix.take() {
                Some(earlier) => format!("{earlier} {fix}"),
                None => fix.to_string(),
            });
            cli.into()
        }
        _ => {
            // Replaces a generic "retry", which is the wrong first move here.
            let mut fix = may_be_committed(id, operation);
            if cli.code == "request_timed_out" {
                fix.push_str(match operation {
                    UploadOperation::Append => {
                        " If none appears, raise `--timeout` before running it again."
                    }
                    UploadOperation::Overwrite => " Raise `--timeout` before running it again.",
                });
            }
            cli.fix = Some(fix);
            cli.with_remedy(Remedy::default().with_action(Some(get_command(id))))
                .into()
        }
    }
}

fn may_be_committed(id: &str, operation: UploadOperation) -> String {
    let maybe = "The upload may have been committed anyway, and without its id there is no \
                 looking it up.";
    match operation {
        UploadOperation::Overwrite => format!(
            "{maybe} Running the command again is safe: `overwrite` replaces the branch's data \
             rather than adding to it."
        ),
        UploadOperation::Append => format!(
            "{maybe} Running it again with `append` would then add the data twice, so first \
             check whether a branch of `{id}` has a new version. A version appears only once the \
             upload is ingested, which can take a while for a large file."
        ),
    }
}

/// The file's size now, if it shrank before the request could send `size`
/// bytes of it.
fn shrunk(path: &Path, size: u64, sent: &AtomicU64) -> Option<u64> {
    if sent.load(Ordering::Relaxed) >= size {
        return None;
    }
    std::fs::metadata(path)
        .ok()
        .map(|metadata| metadata.len())
        .filter(|now| *now < size)
}

/// The request ended short of the length it declared, so the API can't have
/// committed it.
fn cut_short(path: &Path, size: u64, now: u64) -> anyhow::Error {
    CliError::new(
        FILE_CHANGED,
        format!(
            "`{}` changed size during the upload, from {size} to {now} bytes",
            path.display()
        ),
    )
    .with_remedy(Remedy::default().with_fix(
        "Nothing was ingested: the file ran out before the request sent all of it. Run the \
         command again once the file is complete.",
    ))
    .into()
}

/// A 2xx whose body couldn't be read: the upload was committed.
fn accepted_unreadable(err: anyhow::Error, id: &str) -> anyhow::Error {
    match err.downcast::<CliError>() {
        Ok(mut cli) => {
            cli.message = format!("Upload: {}", cli.message);
            cli.fix = Some(format!(
                "The API accepted the upload, so it is committed. Don't run the command again, \
                 which would upload the data a second time; check `{id}`'s branches for the new \
                 version instead, which appears once the upload is ingested."
            ));
            cli.with_remedy(Remedy::default().with_action(Some(get_command(id))))
                .into()
        }
        Err(err) => err,
    }
}

/// A 2xx answer's body: the upload's state.
fn parse_state(answer: Answer) -> Result<Value> {
    serde_json::from_str(&answer.text).map_err(|e| {
        let mut err = CliError::new(
            UNEXPECTED_RESPONSE,
            format!(
                "The API answered {} with a body that isn't JSON: {e}",
                answer.status
            ),
        )
        .with_request_id(answer.request_id);
        err.status = Some(answer.status);
        err.body_text = Some(answer.text.trim().to_string()).filter(|text| !text.is_empty());
        err.into()
    })
}

fn get_command(id: &str) -> String {
    format!("mapbox {SERVICE} {GROUP} get {id}")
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

/// The file's size now, if it is shorter than `end`.
fn shorter_than(path: &Path, end: u64) -> Option<u64> {
    std::fs::metadata(path)
        .ok()
        .map(|metadata| metadata.len())
        .filter(|now| *now < end)
}

/// `len` bytes of the file from `offset`, streamed rather than read into
/// memory, and cut at `len`: the length the request declares. Each of
/// `counters` counts what the request reads. Setting `cancel` ends the
/// request at its next read.
fn file_body(
    path: &Path,
    offset: u64,
    len: u64,
    counters: &[Arc<AtomicU64>],
    cancel: Arc<AtomicBool>,
) -> Result<Body> {
    let mut file = File::open(path).map_err(|e| unreadable(path, &e.to_string()))?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| unreadable(path, &e.to_string()))?;
    let inner = file.take(len);
    Ok(Body::sized(
        Counting {
            inner,
            counters: counters.to_vec(),
            cancel,
        },
        len,
    ))
}

/// Counts the bytes the request has read from the file. That is a little
/// ahead of what the API has received, by whatever the connection buffers.
struct Counting<R> {
    inner: R,
    counters: Vec<Arc<AtomicU64>>,
    cancel: Arc<AtomicBool>,
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("another part of the upload failed"));
        }
        let read = self.inner.read(buf)?;
        for counter in &self.counters {
            counter.fetch_add(read as u64, Ordering::Relaxed);
        }
        Ok(read)
    }
}

const METER_TICK: Duration = Duration::from_millis(250);

/// Not drawn under an agent: one that runs commands on a terminal would read
/// four redraws a second as output. It goes on after the last byte, since a
/// large file is committed before the answer comes back. Dropping it clears
/// the line, so whatever follows starts on a clean one.
struct Meter {
    stop: Arc<AtomicBool>,
    drawer: Option<JoinHandle<()>>,
}

impl Meter {
    fn start(sent: Arc<AtomicU64>, total: u64) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let shown = style::redraws(std::io::stderr().is_terminal())
            && crate::agent_detect::detect_agent().is_none();
        let drawer = shown.then(|| {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || draw_meter(&sent, total, &stop))
        });
        Meter { stop, drawer }
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(drawer) = self.drawer.take() {
            drawer.thread().unpark();
            let _ = drawer.join();
        }
    }
}

fn draw_meter(sent: &AtomicU64, total: u64, stop: &AtomicBool) {
    let started = Instant::now();
    let mut all_sent_at = None;
    loop {
        std::thread::park_timeout(METER_TICK);
        // Checked every tick, so a job sent to the background with Ctrl-Z
        // and `bg` stops drawing over the prompt, and `fg` brings it back.
        let foreground = in_foreground();
        if stop.load(Ordering::Relaxed) {
            if foreground {
                output::clear_redrawn();
            }
            return;
        }
        let bytes = sent.load(Ordering::Relaxed);
        // A part sent again takes its bytes back off `sent`.
        if bytes >= total {
            all_sent_at.get_or_insert_with(Instant::now);
        } else {
            all_sent_at = None;
        }
        if foreground {
            let waiting = all_sent_at.map(|at| at.elapsed());
            output::redraw(&format!(
                "  {}",
                meter_line(bytes, total, started.elapsed(), waiting)
            ));
        }
    }
}

#[cfg(unix)]
pub(crate) fn in_foreground() -> bool {
    style::terminal_foreground()
}

/// A Windows console has no portable way to tell its foreground, so a job
/// started with `start /b` draws over the prompt.
#[cfg(not(unix))]
pub(crate) fn in_foreground() -> bool {
    true
}

fn meter_line(sent: u64, total: u64, elapsed: Duration, waiting: Option<Duration>) -> String {
    if let Some(waiting) = waiting {
        return format!(
            "Sent {}, waiting for the API ({})",
            mebibytes(total),
            crate::workflow::progress::elapsed(waiting)
        );
    }
    let percent = sent * 100 / total.max(1);
    let mut line = format!("{} of {}  {percent}%", mebibytes(sent), mebibytes(total));
    // The first second is mostly buffers filling, so a rate there is noise.
    if elapsed >= Duration::from_secs(1) {
        let rate = sent as f64 / MIB as f64 / elapsed.as_secs_f64();
        line.push_str(&format!("  {rate:.1} MiB/s"));
    }
    line
}

/// What an upload took, muted past the size as the wait's notes are.
fn uploaded_line(size: u64, took: Duration, color: bool) -> String {
    let mut detail = format!(" in {}", crate::workflow::progress::elapsed(took));
    // Under a second the rate is mostly buffering, as on the meter.
    if took >= Duration::from_secs(1) {
        let rate = size as f64 / MIB as f64 / took.as_secs_f64();
        detail.push_str(&format!(" · {rate:.1} MiB/s"));
    }
    format!(
        "Uploaded {}{}",
        mebibytes(size),
        style::paint(&detail, &style::muted(), color)
    )
}

/// Worded and coded as the generated commands' `--file` errors are.
fn unreadable(path: &Path, why: &str) -> anyhow::Error {
    CliError::new(
        "invalid_file",
        format!("Cannot read `{}`: {why}", path.display()),
    )
    .into()
}

pub(crate) fn mebibytes(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / MIB as f64)
}

/// A limit, which is a whole number of MiB in production but not in tests.
fn mebibytes_whole(bytes: u64) -> String {
    if bytes.is_multiple_of(MIB) {
        format!("{} MiB", bytes / MIB)
    } else {
        format!("{bytes} bytes")
    }
}

/// `svc` with every request sent to `base_url` instead.
pub(crate) fn pointed_at(svc: &ServiceSpec, base_url: &str) -> ServiceSpec {
    let mut svc = svc.clone();
    for op in &mut svc.operations {
        op.base_url = base_url.to_string();
    }
    svc
}

/// One request's answer, read whole: every one an upload gets is small.
pub(crate) struct Answer {
    pub status: u16,
    pub request_id: Option<String>,
    /// The `Retry-After` header, if the API sent one.
    pub retry_after: Option<String>,
    pub text: String,
}

impl Answer {
    pub(crate) fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

pub(crate) struct Sender<'a> {
    pub client: &'a Client,
    pub flags: RunFlags,
    pub matches: &'a ArgMatches,
    pub username: Option<&'a str>,
    pub auth_fix: &'a dyn Fn(anyhow::Error) -> anyhow::Error,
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
        let found = self.exchange(
            "GET",
            datasource_url,
            query,
            None,
            self.budget(Payload::Bounded),
        )?;
        if found.is_success() {
            return Ok(());
        }
        if found.status != 404 {
            return Err(self.failure(steps.get, &found));
        }

        let created = self.exchange(
            "POST",
            create_url,
            query,
            None,
            self.budget(Payload::Bounded),
        )?;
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

    pub(crate) fn budget(&self, payload: Payload) -> Duration {
        http::budget(self.flags.timeout, payload)
    }

    /// `body` comes with its content type.
    pub(crate) fn exchange(
        &self,
        method: &str,
        url: &str,
        query: &[(String, String)],
        body: Option<(Body, &str)>,
        timeout: Duration,
    ) -> Result<Answer> {
        exchange(
            self.client,
            self.flags.debug,
            method,
            url,
            query,
            body,
            timeout,
        )
    }

    pub(crate) fn failure(&self, op: &Operation, answer: &Answer) -> anyhow::Error {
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

/// [`Sender::exchange`], which the threads that send parts call: a `Sender`
/// can't be shared between threads, since `auth_fix` isn't `Sync`.
fn exchange(
    client: &Client,
    debug: bool,
    method: &str,
    url: &str,
    query: &[(String, String)],
    body: Option<(Body, &str)>,
    timeout: Duration,
) -> Result<Answer> {
    if debug {
        output::debug(&format!("{method} {}", executor::redacted_url(url, query)));
    }
    let mut request: RequestBuilder = match method {
        "GET" => client.get(url),
        "PUT" => client.put(url),
        _ => client.post(url),
    }
    .query(query)
    .timeout(timeout);
    if let Some((body, content_type)) = body {
        request = request
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .body(body);
    }

    let response =
        http::send(request).map_err(|e| executor::transport_failure("Request failed", e))?;
    let status = response.status().as_u16();
    let request_id = executor::request_id(response.headers());
    let retry_after = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .map(String::from);
    // The status says whether the request was accepted, which matters
    // more to an upload than the body that failed to arrive.
    let text = response.text().map_err(|e| {
        let mut err = executor::transport_failure("Failed to read response", e)
            .with_request_id(request_id.clone());
        err.status = Some(status);
        err
    })?;
    Ok(Answer {
        status,
        request_id,
        retry_after,
        text,
    })
}

/// A request a dry run lists.
pub(crate) struct Planned {
    method: &'static str,
    url: String,
    query: Vec<(String, String)>,
    note: Option<String>,
    bytes: Option<u64>,
}

impl Planned {
    pub(crate) fn new(method: &'static str, url: &str, query: &[(String, String)]) -> Self {
        Planned {
            method,
            url: url.to_string(),
            query: query.to_vec(),
            note: None,
            bytes: None,
        }
    }

    pub(crate) fn note(mut self, note: &str) -> Self {
        self.note = Some(note.to_string());
        self
    }

    pub(crate) fn file(mut self, bytes: u64) -> Self {
        self.note = Some(format!("the whole file, {bytes} bytes"));
        self.bytes = Some(bytes);
        self
    }

    fn part(mut self, offset: u64, len: u64) -> Self {
        self.note = Some(format!(
            "bytes {offset} to {} of the file, {len} bytes",
            offset + len - 1
        ));
        self.bytes = Some(len);
        self
    }
}

/// One line per request, the token redacted.
pub(crate) fn planned_lines(planned: &[Planned]) -> String {
    let mut text = String::new();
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
    text
}

/// The `requests` of a dry run's JSON, the token redacted.
pub(crate) fn planned_json(planned: &[Planned]) -> Vec<Value> {
    planned
        .iter()
        .map(|request| {
            let query: serde_json::Map<String, Value> = request
                .query
                .iter()
                .map(|(name, value)| {
                    let shown = executor::shown_value(name, value);
                    (name.clone(), Value::String(shown.to_string()))
                })
                .collect();
            let mut entry = json!({
                "method": request.method,
                "url": request.url,
                "query": query,
            });
            if let Some(bytes) = request.bytes {
                entry["bytes"] = json!(bytes);
            } else if let Some(note) = &request.note {
                entry["note"] = json!(note);
            }
            entry
        })
        .collect()
}

fn describe(mode: Mode, path: &Path, size: u64, planned: &[Planned]) -> Result<()> {
    let text = format!(
        "Dry run — nothing was sent.\n{} ({}):{}",
        path.display(),
        mebibytes(size),
        planned_lines(planned)
    );
    output::emit(
        mode,
        &text,
        json!({
            "dry_run": true,
            "command": format!("{SERVICE} {GROUP} {COMMAND}"),
            "file": path.display().to_string(),
            "bytes": size,
            "requests": planned_json(planned),
        }),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread::JoinHandle;

    use super::*;
    use crate::wait::tests::FakeClock;
    use crate::wait::Clock;

    /// A part's wait is recorded with the clock's other sleeps.
    impl Pause for FakeClock {
        fn pause(&self, duration: Duration, cancel: &AtomicBool) {
            if !cancel.load(Ordering::Relaxed) {
                self.sleep(duration);
            }
        }
    }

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
        super::pointed_at(&bundled(), base_url)
    }

    pub(crate) struct Seen {
        pub line: String,
        pub head: String,
        pub body: Vec<u8>,
    }

    /// In place of a status: close the connection without answering.
    const HANG_UP: &str = "hang up";
    /// In place of a status: answer nothing until the client gives up.
    const STALL: &str = "stall";
    /// After a status: its body ends before its declared length.
    const BREAK_OFF: &str = " (break off)";
    /// Statuses with a `Retry-After` header, which the status line carries.
    const THROTTLED_5S: &str = "429 Too Many Requests\r\nRetry-After: 5";
    const THROTTLED_30S: &str = "429 Too Many Requests\r\nRetry-After: 30";
    const THROTTLED_2M: &str = "429 Too Many Requests\r\nRetry-After: 120";

    /// Answers one request per connection with each response in turn, and
    /// returns what it was sent. `Connection: close` keeps it to one request
    /// a connection, so the order it accepts them in is the order they came.
    pub(crate) fn serve(responses: Vec<(&'static str, String)>) -> (JoinHandle<Vec<Seen>>, String) {
        serve_with(responses, |_| {})
    }

    /// [`serve`], calling `meanwhile` with each request's index after reading
    /// it and before answering.
    fn serve_with(
        responses: Vec<(&'static str, String)>,
        meanwhile: impl Fn(usize) + Send + 'static,
    ) -> (JoinHandle<Vec<Seen>>, String) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let addr = listener.local_addr().expect("the bound address");
        let server = std::thread::spawn(move || {
            let mut seen = vec![];
            for (status, body) in responses {
                // A request the client cancels may never connect, and a
                // blocking accept would then hang the test at `join`.
                let Some(stream) = accept_within(&listener, Duration::from_secs(10)) else {
                    break;
                };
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
                // Shorter than declared when the client gave up on sending it,
                // which can end the connection with a reset rather than a close.
                let mut request_body = vec![];
                let _ = (&mut reader)
                    .take(length as u64)
                    .read_to_end(&mut request_body);
                let whole = request_body.len() == length;
                if whole {
                    meanwhile(seen.len());
                }
                let answered = match status {
                    _ if !whole => false,
                    HANG_UP => false,
                    STALL => {
                        std::thread::sleep(Duration::from_secs(3));
                        false
                    }
                    _ => true,
                };
                let (status, declared) = match status.strip_suffix(BREAK_OFF) {
                    Some(status) => (status, body.len() + 10),
                    None => (status, body.len()),
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nx-request-id: req-{}\r\nContent-Length: {declared}\r\n\r\n{body}",
                    seen.len() + 1,
                );
                let mut stream = reader.into_inner();
                if answered {
                    let _ = stream.write_all(response.as_bytes());
                }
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

    fn accept_within(listener: &TcpListener, wait: Duration) -> Option<TcpStream> {
        listener
            .set_nonblocking(true)
            .expect("a nonblocking listener");
        let deadline = Instant::now() + wait;
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).expect("a blocking stream");
                    return Some(stream);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() >= deadline {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("accepting the client's connection: {e}"),
            }
        }
    }

    fn uploaded() -> (&'static str, String) {
        (
            "202 Accepted",
            format!(
                r#"{{"upload_id":"{UPLOAD_ID}","upload_type":"singlepart","status":"committed"}}"#
            ),
        )
    }

    fn ok() -> (&'static str, String) {
        ("200 OK", r#"{"id":"earthquakes"}"#.to_string())
    }

    fn answer(status: &'static str, message: &str) -> (&'static str, String) {
        (status, format!(r#"{{"message":"{message}"}}"#))
    }

    /// A file whose bytes differ from one offset to the next, so bytes sent
    /// from the wrong place don't match.
    fn file_of(len: usize) -> PathBuf {
        let path = temp_path();
        let bytes: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, bytes).expect("write the test file");
        path
    }

    fn temp_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "mapbox-cli-datasources-upload-{}",
            rand::random::<u64>()
        ))
    }

    fn upload(svc: &ServiceSpec, path: &Path, extra: &[&str]) -> Result<()> {
        upload_with(svc, path, extra, pk_test(), &|err| err)
    }

    fn pk_test() -> Token<'static> {
        Token {
            token: Some("pk.test".to_string()),
            refresh: None,
            username: Some("user"),
        }
    }

    fn upload_with(
        svc: &ServiceSpec,
        path: &Path,
        extra: &[&str],
        token: Token<'_>,
        auth_fix: &dyn Fn(anyhow::Error) -> anyhow::Error,
    ) -> Result<()> {
        upload_within(svc, path, extra, token, auth_fix, Duration::from_secs(20))
    }

    fn upload_within(
        svc: &ServiceSpec,
        path: &Path,
        extra: &[&str],
        token: Token<'_>,
        auth_fix: &dyn Fn(anyhow::Error) -> anyhow::Error,
        timeout: Duration,
    ) -> Result<()> {
        let clock = crate::wait::tests::FakeClock::new(0.0);
        upload_sized(
            svc,
            path,
            extra,
            token,
            auth_fix,
            timeout,
            (SIZES, crate::config::DEFAULT_UPLOAD_CONCURRENCY),
            (&clock, &clock),
        )
    }

    /// Parts of [`PART`] bytes, the most [`TEST_SIZES`] allows in one request.
    const PART: u64 = 10;
    const TEST_SIZES: Sizes = Sizes {
        singlepart: 30,
        part: PART,
        max: 100,
    };

    /// A multipart upload of `path` with [`TEST_SIZES`].
    fn upload_in_parts(
        svc: &ServiceSpec,
        path: &Path,
        extra: &[&str],
        concurrency: u32,
        clock: &FakeClock,
    ) -> Result<()> {
        upload_in_parts_pausing(svc, path, extra, concurrency, (clock, clock))
    }

    /// [`upload_in_parts`], with the parts' waits on `pause`.
    fn upload_in_parts_pausing(
        svc: &ServiceSpec,
        path: &Path,
        extra: &[&str],
        concurrency: u32,
        clocks: (&FakeClock, &dyn Pause),
    ) -> Result<()> {
        upload_sized(
            svc,
            path,
            extra,
            pk_test(),
            &|err| err,
            Duration::from_secs(20),
            (TEST_SIZES, concurrency),
            clocks,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn upload_sized(
        svc: &ServiceSpec,
        path: &Path,
        extra: &[&str],
        token: Token<'_>,
        auth_fix: &dyn Fn(anyhow::Error) -> anyhow::Error,
        timeout: Duration,
        sized: (Sizes, u32),
        (clock, pause): (&FakeClock, &dyn Pause),
    ) -> Result<()> {
        let mut argv = vec![
            "upload",
            "earthquakes",
            path.to_str().expect("a UTF-8 path"),
        ];
        argv.extend_from_slice(extra);
        // Only the tests about waiting wait; the rest end at the upload.
        if !extra.iter().any(|arg| arg.starts_with("--wait")) {
            argv.push("--no-wait");
        }
        let matches = command(svc)
            .expect("the spec has every step")
            .get_matches_from(argv);
        let flags = RunFlags {
            debug: false,
            assume_yes: true,
            dry_run: false,
            timeout: Some(timeout),
            referer: None,
        };
        run_sized(
            svc,
            &matches,
            token,
            auth_fix,
            flags,
            Mode::Json { pretty: false },
            (clock, pause),
            sized,
        )
    }

    fn cli_error(err: anyhow::Error) -> CliError {
        err.downcast::<CliError>().expect("a CliError")
    }

    fn get_action() -> String {
        "mapbox db datasources get earthquakes".to_string()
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
        assert!(
            steps
                .part
                .query_params
                .iter()
                .any(|param| param.name == PART_NUMBER_PARAM && param.required),
            "a part is sent with its number"
        );
    }

    #[test]
    fn a_file_that_fits_in_one_part_goes_up_in_one_request() {
        let path = Path::new("f");
        let one = |size, singlepart| transport(path, size, singlepart, SIZES).expect("in range");
        assert_eq!(one(PART_SIZE_MIB * MIB, false), Transport::Singlepart);
        assert_eq!(
            one(PART_SIZE_MIB * MIB + 1, false),
            Transport::Multipart {
                part: PART_SIZE_MIB * MIB,
                parts: 2
            }
        );
        assert_eq!(
            one(MAX_FILE_SIZE_MIB * MIB, false),
            Transport::Multipart {
                part: PART_SIZE_MIB * MIB,
                parts: 11
            }
        );
        assert_eq!(one(MAX_SINGLEPART_MIB * MIB, true), Transport::Singlepart);
        let cli = cli_error(
            transport(path, MAX_SINGLEPART_MIB * MIB + 1, true, SIZES).expect_err("too large"),
        );
        assert_eq!(cli.code, FILE_TOO_LARGE);
        assert!(
            cli.message.contains("over the 300 MiB one request takes"),
            "{}",
            cli.message
        );
        assert!(cli.fix.expect("a fix").contains("Leave out `--singlepart`"));
    }

    #[test]
    fn a_dry_run_lists_every_part_and_the_commit() {
        let svc = bundled();
        let steps = Steps::of(&svc).expect("every step");
        let upload = Upload {
            id: "earthquakes",
            path: Path::new("f"),
            size: 25,
            transport: transport(Path::new("f"), 25, false, TEST_SIZES).expect("in range"),
            concurrency: 2,
            params: vec![],
            operation: UploadOperation::Append,
            limit: None,
        };
        let query = with_token(Some("pk.test"), &[]);
        let planned = planned_upload(&steps, Some("user"), &upload, &query).expect("URLs");
        let lines = planned_lines(&planned);
        assert_eq!(planned.len(), 5, "{lines}");
        assert!(lines.contains("type=multipart"), "{lines}");
        assert!(lines.contains("3 parts are then sent 2 at once"), "{lines}");
        for (number, bytes) in [
            (1, "bytes 0 to 9"),
            (2, "bytes 10 to 19"),
            (3, "bytes 20 to 24"),
        ] {
            assert!(lines.contains("/uploads/UPLOAD_ID?"), "{lines}");
            assert!(
                lines.contains(&format!("part_number={number}  ({bytes}")),
                "{lines}"
            );
        }
        assert!(lines.contains("/uploads/UPLOAD_ID/commit"), "{lines}");
        let json = planned_json(&planned);
        assert_eq!(json[3]["bytes"], 5);
    }

    const MULTIPART_ID: &str = "3fa85f64-5717-4562-b3fc-2c963f66afa6";

    fn started() -> (&'static str, String) {
        (
            "200 OK",
            format!(
                r#"{{"upload_id":"{MULTIPART_ID}","upload_type":"multipart","status":"pending"}}"#
            ),
        )
    }

    fn part_ok(etag: &str) -> (&'static str, String) {
        (
            "200 OK",
            format!(r#"{{"upload_id":"{MULTIPART_ID}","etag":"{etag}"}}"#),
        )
    }

    fn committed() -> (&'static str, String) {
        (
            "202 Accepted",
            format!(
                r#"{{"upload_id":"{MULTIPART_ID}","upload_type":"multipart","status":"committed"}}"#
            ),
        )
    }

    fn part_number(seen: &Seen) -> u64 {
        let (_, after) = seen.line.split_once("part_number=").expect("a part number");
        after
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .and_then(|n| n.parse().ok())
            .expect("a numeric part number")
    }

    fn commit_body(seen: &Seen) -> Value {
        serde_json::from_slice(&seen.body).expect("a JSON commit body")
    }

    #[test]
    fn a_file_over_one_part_goes_up_in_parts_and_is_committed() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            part_ok("e1"),
            part_ok("e2"),
            part_ok("e3"),
            committed(),
        ]);
        let path = file_of(25);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        upload_in_parts(
            &pointed_at(&base_url),
            &path,
            &["--operation", "overwrite"],
            1,
            &clock,
        )
        .expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        let file = std::fs::read(&path).expect("the test file");
        let start = &seen[1].line;
        assert!(
            start.starts_with(&format!("POST {DATASOURCE}/uploads?")),
            "{start}"
        );
        assert!(start.contains("type=multipart"), "{start}");
        assert!(start.contains("operation=overwrite"), "{start}");
        assert!(seen[1].body.is_empty());
        for (i, range) in [(2, 0..10), (3, 10..20), (4, 20..25)] {
            let line = &seen[i].line;
            assert!(
                line.starts_with(&format!("POST {DATASOURCE}/uploads/{MULTIPART_ID}?")),
                "{line}"
            );
            assert_eq!(part_number(&seen[i]), (i - 1) as u64);
            assert_eq!(seen[i].body, file[range]);
        }
        let commit = &seen[5];
        assert!(commit
            .line
            .starts_with(&format!("POST {DATASOURCE}/uploads/{MULTIPART_ID}/commit?")));
        assert!(commit.head.contains("content-type: application/json"));
        assert_eq!(
            commit_body(commit),
            json!({"parts": [
                {"part_number": 1, "etag": "e1"},
                {"part_number": 2, "etag": "e2"},
                {"part_number": 3, "etag": "e3"},
            ]})
        );
        assert!(clock.slept().is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn parts_sent_at_once_are_each_sent_whole_and_committed_in_order() {
        let mut responses = vec![ok(), started()];
        // The server answers in the order it accepts, which the parts race
        // for: the i-th part it reads gets `e<i>`.
        responses.extend((0..10).map(|i| part_ok(&format!("e{i}"))));
        responses.push(committed());
        let (server, base_url) = serve(responses);
        let path = file_of(95);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        upload_in_parts(&pointed_at(&base_url), &path, &[], 4, &clock)
            .expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        let file = std::fs::read(&path).expect("the test file");
        let mut numbers: Vec<u64> = seen[2..12].iter().map(part_number).collect();
        for part in &seen[2..12] {
            let number = part_number(part);
            let start = ((number - 1) * PART) as usize;
            let end = (start + PART as usize).min(file.len());
            assert_eq!(part.body, file[start..end], "part {number}");
        }
        let mut expected: Vec<Value> = seen[2..12]
            .iter()
            .enumerate()
            .map(|(i, part)| json!({"part_number": part_number(part), "etag": format!("e{i}")}))
            .collect();
        expected.sort_by_key(|part| part["part_number"].as_u64());
        numbers.sort_unstable();
        assert_eq!(numbers, (1..=10).collect::<Vec<u64>>());
        assert_eq!(commit_body(&seen[12]), json!({ "parts": expected }));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_part_that_gets_no_answer_is_sent_again() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            answer("503 Service Unavailable", "busy"),
            (HANG_UP, String::new()),
            part_ok("e1"),
            part_ok("e2"),
            committed(),
        ]);
        let path = file_of(15);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock)
            .expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        let numbers: Vec<u64> = seen[2..6].iter().map(part_number).collect();
        assert_eq!(numbers, [1, 1, 1, 2]);
        assert_eq!(seen[2].body, seen[4].body);
        assert_eq!(
            clock.slept(),
            [Duration::from_secs(2), Duration::from_secs(4)]
        );
        assert_eq!(
            commit_body(&seen[6])["parts"][0],
            json!({"part_number": 1, "etag": "e1"})
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_part_that_keeps_failing_ends_the_upload_uncommitted() {
        let busy = || answer("503 Service Unavailable", "busy");
        // No answer for a commit: one sent would fail to connect instead.
        let (server, base_url) = serve(vec![ok(), started(), busy(), busy(), busy()]);
        let path = file_of(15);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        let cli = cli_error(
            upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock)
                .expect_err("the part fails"),
        );

        assert_eq!(cli.status, Some(503));
        assert!(
            cli.message
                .starts_with(&format!("Upload {MULTIPART_ID}, sending a part:")),
            "{}",
            cli.message
        );
        assert!(cli
            .fix
            .expect("a fix")
            .contains("Nothing was ingested: the upload was never committed."));
        assert_eq!(server.join().expect("the server thread").len(), 5);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_retry_waits_as_long_as_the_api_asks_up_to_a_minute() {
        let secs = Duration::from_secs;
        let answer_with = |status, retry_after: Option<&str>, text: &str| {
            Ok(Answer {
                status,
                request_id: None,
                retry_after: retry_after.map(String::from),
                text: text.to_string(),
            })
        };
        let answer = |status, retry_after| answer_with(status, retry_after, "");
        assert_eq!(retry_wait(&answer(429, Some("5")), 1, 0.0), Some(secs(5)));
        assert_eq!(retry_wait(&answer(503, None), 2, 0.0), Some(secs(4)));
        assert_eq!(
            retry_wait(&Err(anyhow::anyhow!("no answer")), 1, 0.0),
            Some(secs(2))
        );
        // As a wait reads the API's delay: the body's first, and a `0` isn't
        // a busy loop.
        let in_body = answer_with(429, Some("5"), r#"{"retry_after_ms":1500}"#);
        assert_eq!(
            retry_wait(&in_body, 1, 0.0),
            Some(Duration::from_millis(1500))
        );
        assert_eq!(
            retry_wait(&answer(429, Some("0")), 1, 0.0),
            Some(Duration::from_millis(250))
        );
        // An HTTP date isn't read, so the backoff stands.
        let date = Some("Wed, 21 Oct 2026 07:28:00 GMT");
        assert_eq!(retry_wait(&answer(429, date), 1, 0.0), Some(secs(2)));
        // Jitter goes up to a fifth more.
        assert_eq!(retry_wait(&answer(429, Some("60")), 1, 0.5), Some(secs(72)));
        assert_eq!(retry_wait(&answer(429, Some("61")), 1, 0.0), None);
        assert_eq!(retry_wait(&answer(429, Some("5")), ATTEMPTS, 0.0), None);
        assert_eq!(retry_wait(&answer(422, None), 1, 0.0), None);
    }

    #[test]
    fn a_throttled_part_waits_as_long_as_the_api_asks() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            too_many(THROTTLED_5S),
            part_ok("e1"),
            part_ok("e2"),
            committed(),
        ]);
        let path = file_of(15);
        let clock = FakeClock::new(0.0);
        upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock)
            .expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        let numbers: Vec<u64> = seen[2..5].iter().map(part_number).collect();
        assert_eq!(numbers, [1, 1, 2]);
        assert_eq!(clock.slept(), [Duration::from_secs(5)]);
        let _ = std::fs::remove_file(path);
    }

    /// A 429 whose status line carries `Retry-After`.
    fn too_many(status: &'static str) -> (&'static str, String) {
        (status, r#"{"message":"Too Many Requests"}"#.to_string())
    }

    #[test]
    fn a_part_told_to_wait_over_a_minute_ends_the_upload() {
        let (server, base_url) = serve(vec![ok(), started(), too_many(THROTTLED_2M)]);
        let path = file_of(15);
        let clock = FakeClock::new(0.0);
        let cli = cli_error(
            upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock)
                .expect_err("the part is throttled"),
        );

        assert_eq!(cli.status, Some(429));
        let fix = cli.fix.expect("a fix");
        assert!(fix.contains("The API asked to wait 2m 00s."), "{fix}");
        assert!(fix.contains("never committed"), "{fix}");
        assert!(clock.slept().is_empty());
        assert_eq!(server.join().expect("the server thread").len(), 3);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_commit_told_to_wait_over_a_minute_ends_the_upload_uncommitted() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            part_ok("e1"),
            part_ok("e2"),
            too_many(THROTTLED_2M),
        ]);
        let path = file_of(15);
        let clock = FakeClock::new(0.0);
        let cli = cli_error(
            upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock)
                .expect_err("the commit is throttled"),
        );

        assert_eq!(cli.status, Some(429));
        assert!(
            cli.message
                .starts_with(&format!("Upload {MULTIPART_ID}, commit:")),
            "{}",
            cli.message
        );
        let fix = cli.fix.expect("a fix");
        assert!(fix.contains("The API asked to wait 2m 00s."), "{fix}");
        assert!(fix.contains("refused the commit for now"), "{fix}");
        assert!(clock.slept().is_empty());
        assert_eq!(server.join().expect("the server thread").len(), 5);
        let _ = std::fs::remove_file(path);
    }

    /// Holds each part's wait until a second part waits too, or 5 seconds
    /// pass, and counts the most waiting at once.
    #[derive(Default)]
    struct Overlap {
        /// Waiting now, and ever.
        counts: std::sync::Mutex<(usize, usize)>,
        joined: std::sync::Condvar,
        most: std::sync::atomic::AtomicUsize,
    }

    impl Pause for Overlap {
        fn pause(&self, _: Duration, _: &AtomicBool) {
            let mut counts = self.counts.lock().expect("the counts");
            counts.0 += 1;
            counts.1 += 1;
            self.most.fetch_max(counts.0, Ordering::SeqCst);
            self.joined.notify_all();
            let (mut counts, _) = self
                .joined
                .wait_timeout_while(counts, Duration::from_secs(5), |counts| counts.1 < 2)
                .expect("the counts");
            counts.0 -= 1;
        }
    }

    #[test]
    fn parts_throttled_together_wait_together() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            too_many(THROTTLED_5S),
            too_many(THROTTLED_5S),
            part_ok("e1"),
            part_ok("e2"),
            committed(),
        ]);
        let path = file_of(20);
        let (clock, overlap) = (FakeClock::new(0.0), Overlap::default());
        upload_in_parts_pausing(&pointed_at(&base_url), &path, &[], 2, (&clock, &overlap))
            .expect("the upload succeeds");

        assert_eq!(overlap.most.load(Ordering::SeqCst), 2);
        assert_eq!(server.join().expect("the server thread").len(), 7);
        let _ = std::fs::remove_file(path);
    }

    /// Real waits, noting whether any began.
    #[derive(Default)]
    struct RealPause {
        began: AtomicBool,
    }

    impl Pause for RealPause {
        fn pause(&self, duration: Duration, cancel: &AtomicBool) {
            self.began.store(true, Ordering::SeqCst);
            wait::SystemClock.pause(duration, cancel);
        }
    }

    #[test]
    fn a_part_refused_while_another_waits_ends_the_wait() {
        let (server, base_url) = serve_with(
            vec![
                ok(),
                started(),
                too_many(THROTTLED_30S),
                answer("422 Unprocessable Entity", "not a format this API can read"),
            ],
            // The refusal comes once the other part is waiting.
            |n| {
                if n == 3 {
                    std::thread::sleep(Duration::from_millis(500));
                }
            },
        );
        let path = file_of(20);
        let (clock, pause) = (FakeClock::new(0.0), RealPause::default());
        let began = Instant::now();
        let cli = cli_error(
            upload_in_parts_pausing(&pointed_at(&base_url), &path, &[], 2, (&clock, &pause))
                .expect_err("a part is refused"),
        );

        assert_eq!(cli.status, Some(422));
        assert!(pause.began.load(Ordering::SeqCst));
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "{:?}",
            began.elapsed()
        );
        assert_eq!(server.join().expect("the server thread").len(), 4);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_part_stopped_with_the_upload_does_not_wait() {
        // The second part's request is cut off after the first is refused.
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            answer("422 Unprocessable Entity", "not a format this API can read"),
            (STALL, String::new()),
        ]);
        let path = file_of(20);
        let (clock, pause) = (FakeClock::new(0.0), RealPause::default());
        let cli = cli_error(
            upload_in_parts_pausing(&pointed_at(&base_url), &path, &[], 2, (&clock, &pause))
                .expect_err("a part is refused"),
        );

        assert_eq!(cli.status, Some(422));
        assert!(!pause.began.load(Ordering::SeqCst));
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_part_refused_while_others_are_in_flight_ends_the_upload_uncommitted() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            answer("422 Unprocessable Entity", "not a format this API can read"),
            part_ok("e"),
        ]);
        let path = file_of(20);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        let cli = cli_error(
            upload_in_parts(&pointed_at(&base_url), &path, &[], 2, &clock)
                .expect_err("a part is refused"),
        );

        assert_eq!(cli.status, Some(422));
        assert!(cli.fix.expect("a fix").contains("never committed"));
        // The other part reaches the server unless the refusal cancelled it
        // first, which a loaded machine makes likely enough to see.
        let seen = server.join().expect("the server thread");
        assert!((3..=4).contains(&seen.len()), "{} requests", seen.len());
        assert!(seen.iter().all(|s| !s.line.contains("/commit")));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_cancelled_part_stops_at_its_next_read() {
        let cancel = Arc::new(AtomicBool::new(false));
        let mut body = Counting {
            inner: &b"0123456789"[..],
            counters: vec![],
            cancel: Arc::clone(&cancel),
        };
        let mut chunk = [0; 4];
        body.read_exact(&mut chunk)
            .expect("a read before the cancel");
        cancel.store(true, Ordering::Relaxed);
        assert!(body.read(&mut chunk).is_err());
    }

    #[test]
    fn parts_in_flight_share_the_upload_budget() {
        let part = PART_SIZE_MIB * MIB;
        assert_eq!(upload_budget(None, part), http::TRANSFER_TIMEOUT);
        // Four 100 MiB parts at once at 1 Mbit/s.
        assert_eq!(
            upload_budget(None, part * 4),
            Duration::from_secs(4 * part / SLOWEST_UPLINK_BYTES_PER_SECOND)
        );
    }

    #[test]
    fn a_commit_answered_409_for_a_failed_upload_is_upload_failed() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            part_ok("e1"),
            part_ok("e2"),
            answer("409 Conflict", "Upload parts are no longer available"),
            upload_state("failed"),
        ]);
        let path = file_of(15);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        let cli = cli_error(
            upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock)
                .expect_err("the upload failed"),
        );

        assert_eq!(cli.code, "upload_failed");
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_refused_part_is_not_sent_again() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            part_ok("e1"),
            answer("422 Unprocessable Entity", "not a format this API can read"),
        ]);
        let path = file_of(25);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        let cli = cli_error(
            upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock)
                .expect_err("the part is refused"),
        );

        assert_eq!(cli.status, Some(422));
        assert!(cli.fix.expect("a fix").contains("Nothing was ingested"));
        assert!(clock.slept().is_empty());
        // The third part was never sent.
        assert_eq!(server.join().expect("the server thread").len(), 4);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_commit_answered_409_reads_the_upload_state() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            part_ok("e1"),
            part_ok("e2"),
            answer("409 Conflict", "Upload already committed"),
            upload_state("processing"),
        ]);
        let path = file_of(15);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock)
            .expect("the upload was committed");

        let seen = server.join().expect("the server thread");
        assert!(seen[5]
            .line
            .starts_with(&format!("GET {DATASOURCE}/uploads/{MULTIPART_ID}?")));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_commit_that_gets_no_answer_is_sent_again() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            part_ok("e1"),
            part_ok("e2"),
            (HANG_UP, String::new()),
            committed(),
        ]);
        let path = file_of(15);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock)
            .expect("the second commit succeeds");

        let seen = server.join().expect("the server thread");
        assert_eq!(seen[4].body, seen[5].body);
        assert_eq!(clock.slept(), [Duration::from_secs(2)]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_commit_that_never_gets_an_answer_says_to_check_the_state() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            part_ok("e1"),
            part_ok("e2"),
            (HANG_UP, String::new()),
            (HANG_UP, String::new()),
            (HANG_UP, String::new()),
        ]);
        let path = file_of(15);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        let cli = cli_error(
            upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock).expect_err("no answer"),
        );

        assert!(cli.fix.expect("a fix").contains("may be committed"));
        assert!(cli.next_actions.contains(&format!(
            "mapbox db datasources upload-status earthquakes {MULTIPART_ID} --username user"
        )));
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_refused_commit_says_nothing_was_ingested() {
        let (server, base_url) = serve(vec![
            ok(),
            started(),
            part_ok("e1"),
            part_ok("e2"),
            answer("400 Bad Request", "A listed part was never uploaded"),
        ]);
        let path = file_of(15);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        let cli = cli_error(
            upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock).expect_err("refused"),
        );

        assert_eq!(cli.status, Some(400));
        assert!(cli
            .fix
            .expect("a fix")
            .contains("Nothing was ingested: the API refused the commit."));
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_file_that_grew_while_its_parts_were_sent_is_not_committed() {
        let path = file_of(15);
        let growing = path.clone();
        // No answer for a commit: one sent would fail to connect instead.
        let (server, base_url) = serve_with(
            vec![ok(), started(), part_ok("e1"), part_ok("e2")],
            move |n| {
                if n == 3 {
                    let mut file = std::fs::OpenOptions::new()
                        .append(true)
                        .open(&growing)
                        .expect("the test file");
                    file.write_all(b"more").expect("append to the test file");
                }
            },
        );
        let clock = crate::wait::tests::FakeClock::new(0.0);
        let cli = cli_error(
            upload_in_parts(&pointed_at(&base_url), &path, &[], 1, &clock).expect_err("it grew"),
        );

        assert_eq!(cli.code, FILE_CHANGED);
        assert!(cli.fix.expect("a fix").contains("was not committed"));
        assert_eq!(server.join().expect("the server thread").len(), 4);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn singlepart_sends_a_file_over_one_part_in_one_request() {
        let (server, base_url) = serve(vec![ok(), uploaded()]);
        let path = file_of(25);
        let clock = crate::wait::tests::FakeClock::new(0.0);
        upload_in_parts(&pointed_at(&base_url), &path, &["--singlepart"], 4, &clock)
            .expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        assert_eq!(seen.len(), 2);
        assert!(seen[1].line.contains("type=singlepart"), "{}", seen[1].line);
        assert_eq!(seen[1].body.len(), 25);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_existing_datasource_is_uploaded_to_without_creating_it() {
        let (server, base_url) = serve(vec![ok(), uploaded()]);
        let path = file_of(1000);
        upload(
            &pointed_at(&base_url),
            &path,
            &["--operation", "overwrite", "--branch", "staging"],
        )
        .expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        assert_eq!(seen.len(), 2);
        assert!(seen[0]
            .line
            .starts_with(&format!("GET {DATASOURCE}?access_token=pk.test ")));
        let line = &seen[1].line;
        assert!(line.starts_with(&format!("POST {DATASOURCE}/uploads?")));
        assert!(line.contains("type=singlepart"), "{line}");
        assert!(line.contains("operation=overwrite"), "{line}");
        assert!(line.contains("branch=staging"), "{line}");
        assert_eq!(seen[1].body, std::fs::read(&path).expect("the test file"));
        assert!(seen[1].head.contains("content-length: 1000"));
        assert!(seen[1]
            .head
            .contains("content-type: application/octet-stream"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_missing_datasource_is_created_first() {
        let not_found = answer("404 Not Found", "Not Found");
        let (server, base_url) = serve(vec![not_found, ok(), uploaded()]);
        let path = file_of(10);
        upload(&pointed_at(&base_url), &path, &[]).expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        assert!(seen[0].line.starts_with(&format!("GET {DATASOURCE}?")));
        assert!(seen[1].line.starts_with(&format!("POST {DATASOURCE}?")));
        assert!(seen[2]
            .line
            .starts_with(&format!("POST {DATASOURCE}/uploads?")));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_datasource_created_meanwhile_is_uploaded_to() {
        let not_found = answer("404 Not Found", "Not Found");
        let conflict = answer("409 Conflict", "Already exists");
        let (server, base_url) = serve(vec![not_found, conflict, uploaded()]);
        let path = file_of(10);
        upload(&pointed_at(&base_url), &path, &[]).expect("a 409 on create is not a failure");
        assert_eq!(server.join().expect("the server thread").len(), 3);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_datasource_that_cannot_be_read_is_not_created() {
        // One answer only: a create sent after the 403 would fail to connect.
        let (server, base_url) = serve(vec![answer("403 Forbidden", "Forbidden")]);
        let path = file_of(10);
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("403"));

        assert_eq!(cli.status, Some(403));
        assert_eq!(server.join().expect("the server thread").len(), 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_file_over_the_limit_is_refused_before_anything_is_sent() {
        // Nothing listens on the discard port, so a request sent would fail
        // with a different error. The file is sparse, so it costs no disk.
        let path = temp_path();
        File::create(&path)
            .and_then(|file| file.set_len(MAX_FILE_SIZE_MIB * MIB + 1))
            .expect("a sparse test file");
        let cli = cli_error(
            upload(&pointed_at("http://127.0.0.1:9"), &path, &[]).expect_err("too large"),
        );

        assert_eq!(cli.code, FILE_TOO_LARGE);
        assert!(cli.message.contains("over the 1024 MiB"), "{}", cli.message);
        let fix = cli.fix.unwrap_or_default();
        assert!(
            fix.contains("Split it")
                && fix.contains("`append`")
                && fix.contains("`--operation overwrite`"),
            "{fix}"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_empty_file_or_a_directory_is_refused_before_anything_is_sent() {
        let svc = pointed_at("http://127.0.0.1:9");
        let empty = file_of(0);
        let cli = cli_error(upload(&svc, &empty, &[]).expect_err("an empty file"));
        assert_eq!(cli.code, "invalid_file");
        assert!(
            cli.message.ends_with("the file is empty"),
            "{}",
            cli.message
        );
        let _ = std::fs::remove_file(empty);

        let cli = cli_error(upload(&svc, &std::env::temp_dir(), &[]).expect_err("a directory"));
        assert_eq!(cli.code, "invalid_file");
        assert!(cli.message.ends_with("not a file"), "{}", cli.message);
    }

    #[test]
    fn a_refused_upload_says_nothing_was_ingested() {
        let refused = answer("422 Unprocessable Entity", "Unsupported file format");
        let (server, base_url) = serve(vec![ok(), refused]);
        let path = file_of(10);
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("422"));

        assert_eq!(cli.status, Some(422));
        assert_eq!(cli.message, "Upload: Unsupported file format");
        assert_eq!(cli.request_id.as_deref(), Some("req-2"));
        let fix = cli.fix.expect("a fix");
        assert_eq!(fix, "Nothing was ingested.");
        assert!(cli.next_actions.is_empty(), "{:?}", cli.next_actions);
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_rate_limited_upload_keeps_the_retry_advice_and_says_nothing_was_ingested() {
        let (server, base_url) = serve(vec![ok(), answer("429 Too Many Requests", "Slow down")]);
        let path = file_of(10);
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("429"));

        let fix = cli.fix.expect("a fix");
        assert!(fix.ends_with(" Nothing was ingested."), "{fix}");
        assert!(!fix.starts_with("Nothing was ingested."), "{fix}");
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    /// The three ways an upload can fail without saying whether it landed.
    #[test]
    fn an_upload_that_may_have_landed_says_to_check_before_running_again() {
        for (status, code) in [
            (HANG_UP, "request_failed"),
            ("503 Service Unavailable", "http_503"),
            ("409 Conflict", "http_409"),
        ] {
            let (server, base_url) = serve(vec![ok(), answer(status, "No")]);
            let path = file_of(10);
            let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err(status));

            assert_eq!(cli.code, code);
            assert!(cli.message.starts_with("Upload: "), "{}", cli.message);
            let fix = cli.fix.expect("a fix");
            assert!(fix.contains("may have been committed"), "{status}: {fix}");
            assert!(cli.next_actions.contains(&get_action()), "{status}");
            server.join().expect("the server thread");
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn an_upload_that_timed_out_may_have_landed() {
        let (server, base_url) = serve(vec![ok(), (STALL, String::new())]);
        let path = file_of(10);
        let err = upload_within(
            &pointed_at(&base_url),
            &path,
            &[],
            pk_test(),
            &|err| err,
            Duration::from_secs(1),
        )
        .expect_err("the upload times out");

        let cli = cli_error(err);
        assert_eq!(cli.code, "request_timed_out");
        let fix = cli.fix.expect("a fix");
        assert!(fix.contains("may have been committed"), "{fix}");
        assert!(
            fix.ends_with("If none appears, raise `--timeout` before running it again."),
            "{fix}"
        );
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
        let rejected = answer("401 Unauthorized", "Not Authorized - Invalid Token");
        let (server, base_url) = serve(vec![ok(), rejected]);
        let path = file_of(10);
        let err = upload_with(&pointed_at(&base_url), &path, &[], pk_test(), &auth_fix)
            .expect_err("the token is rejected");

        assert_eq!(
            cli_error(err).fix.as_deref(),
            Some("Log in again. Nothing was ingested.")
        );
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_upload_accepted_with_a_body_that_isnt_json_says_it_was_committed() {
        let (server, base_url) = serve(vec![ok(), ("202 Accepted", "Accepted".to_string())]);
        let path = file_of(10);
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("not JSON"));

        assert_eq!(cli.code, UNEXPECTED_RESPONSE);
        assert_eq!(cli.status, Some(202));
        assert_eq!(cli.body_text.as_deref(), Some("Accepted"));
        assert_eq!(cli.request_id.as_deref(), Some("req-2"));
        let fix = cli.fix.expect("a fix");
        assert!(fix.contains("it is committed"), "{fix}");
        assert!(!fix.contains("may have been"), "{fix}");
        assert!(cli.next_actions.contains(&get_action()));
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_upload_that_ended_failed_is_an_error() {
        let failed = (
            "202 Accepted",
            format!(r#"{{"upload_id":"{UPLOAD_ID}","status":"failed","error":"Not GeoJSON"}}"#),
        );
        let (server, base_url) = serve(vec![ok(), failed]);
        let path = file_of(10);
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("failed"));

        assert_eq!(cli.code, "upload_failed");
        assert_eq!(
            cli.message,
            format!("Upload {UPLOAD_ID} ended as `failed`: Not GeoJSON")
        );
        assert!(cli.fix.expect("a fix").contains("unrecoverable"));
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_upload_to_retry_says_running_again_starts_a_new_one() {
        let retry = (
            "202 Accepted",
            format!(r#"{{"upload_id":"{UPLOAD_ID}","status":"retry"}}"#),
        );
        let (server, base_url) = serve(vec![ok(), retry]);
        let path = file_of(10);
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("retry"));

        assert_eq!(cli.code, "upload_failed");
        assert_eq!(
            cli.message,
            format!("Upload {UPLOAD_ID} ended as `retry`: the API gave no reason")
        );
        assert!(cli
            .fix
            .expect("a fix")
            .contains("running `mapbox db datasources upload` again starts a new upload"));
        assert!(cli.next_actions.contains(&format!(
            "mapbox db datasources upload-status earthquakes {UPLOAD_ID} --username user"
        )));
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_multipart_session_instead_of_an_upload_says_nothing_was_ingested() {
        let session = (
            "200 OK",
            format!(r#"{{"upload_id":"{UPLOAD_ID}","upload_type":"multipart"}}"#),
        );
        let (server, base_url) = serve(vec![ok(), session]);
        let path = file_of(10);
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("multipart"));

        assert_eq!(cli.code, UNEXPECTED_RESPONSE);
        assert_eq!(cli.status, Some(200));
        assert!(cli.fix.expect("a fix").starts_with("Nothing was ingested"));
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_file_deleted_during_the_upload_is_not_reported_as_unsent() {
        let path = file_of(10);
        let deleted = path.clone();
        let (server, base_url) = serve_with(vec![ok(), uploaded()], move |n| {
            if n == 1 {
                std::fs::remove_file(&deleted).expect("delete the test file");
            }
        });
        upload(&pointed_at(&base_url), &path, &[]).expect("the upload was committed");
        server.join().expect("the server thread");
    }

    #[test]
    fn a_file_that_grew_during_the_upload_is_reported() {
        let path = file_of(10);
        let growing = path.clone();
        let (server, base_url) = serve_with(vec![ok(), uploaded()], move |n| {
            if n == 1 {
                let mut file = std::fs::OpenOptions::new()
                    .append(true)
                    .open(&growing)
                    .expect("the test file");
                file.write_all(b"more").expect("append to the test file");
            }
        });
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("it grew"));

        assert_eq!(cli.code, "file_changed");
        assert!(
            cli.message.contains("from 10 to 14 bytes"),
            "{}",
            cli.message
        );
        assert!(cli
            .fix
            .expect("a fix")
            .contains("committed with the first 10 bytes"));
        assert!(cli.next_actions.contains(&format!(
            "mapbox db datasources upload-status earthquakes {UPLOAD_ID} --username user"
        )));
        let seen = server.join().expect("the server thread");
        assert_eq!(seen[1].body.len(), 10);
        let _ = std::fs::remove_file(path);
    }

    fn upload_state(status: &str) -> (&'static str, String) {
        (
            "200 OK",
            format!(r#"{{"upload_id":"{UPLOAD_ID}","id":"earthquakes","status":"{status}"}}"#),
        )
    }

    #[test]
    fn the_upload_waits_until_the_upload_is_ingested() {
        let (server, base_url) = serve(vec![
            ok(),
            uploaded(),
            upload_state("committed"),
            upload_state("completed"),
        ]);
        let path = file_of(10);
        upload(&pointed_at(&base_url), &path, &["--wait"]).expect("the upload is ingested");

        let seen = server.join().expect("the server thread");
        assert_eq!(seen.len(), 4);
        for check in &seen[2..] {
            assert!(
                check.line.starts_with(&format!(
                    "GET {DATASOURCE}/uploads/{UPLOAD_ID}?access_token=pk.test"
                )),
                "{}",
                check.line
            );
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_ingestion_that_fails_while_waited_on_exits_with_upload_failed() {
        let (_server, base_url) = serve(vec![ok(), uploaded(), upload_state("failed")]);
        let path = file_of(10);
        let err = upload(&pointed_at(&base_url), &path, &["--wait"]).expect_err("it failed");
        let cli = cli_error(err);
        assert_eq!(cli.code, "upload_failed");
        assert_eq!(
            cli.next_actions,
            [format!(
                "mapbox db datasources upload-status earthquakes {UPLOAD_ID} --username user"
            )]
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_refused_check_after_the_commit_says_not_to_upload_again() {
        let (_server, base_url) =
            serve(vec![ok(), uploaded(), answer("403 Forbidden", "Forbidden")]);
        let path = file_of(10);
        let err = upload(&pointed_at(&base_url), &path, &["--wait"]).expect_err("refused");
        let cli = cli_error(err);
        assert_eq!(cli.status, Some(403));
        assert!(
            cli.message.contains(&format!(
                "upload {UPLOAD_ID} was already committed, so running the command again \
                 would repeat it"
            )),
            "{}",
            cli.message
        );
        assert_eq!(
            cli.next_actions.last().map(String::as_str),
            Some(
                format!("mapbox db datasources upload-status earthquakes {UPLOAD_ID} --username user --wait").as_str()
            )
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_upload_that_outlasts_the_wait_names_the_command_that_resumes_it() {
        let (_server, base_url) = serve(vec![ok(), uploaded(), upload_state("committed")]);
        let path = file_of(10);
        let err = upload(&pointed_at(&base_url), &path, &["--wait-timeout", "10"])
            .expect_err("the wait runs out");
        let cli = cli_error(err);
        assert_eq!(cli.code, crate::wait::TIMED_OUT);
        assert_eq!(
            cli.next_actions,
            [format!(
                "mapbox db datasources upload-status earthquakes {UPLOAD_ID} --username user --wait"
            )]
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_file_that_shrank_during_the_upload_says_nothing_was_ingested() {
        let path = file_of(10);
        let shrinking = path.clone();
        // After the GET and before the upload opens the file, which was
        // measured at 10 bytes.
        let (server, base_url) = serve_with(vec![ok(), uploaded()], move |n| {
            if n == 0 {
                std::fs::write(&shrinking, b"less").expect("shrink the test file");
            }
        });
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("it shrank"));

        assert_eq!(cli.code, FILE_CHANGED);
        assert!(
            cli.message.contains("from 10 to 4 bytes"),
            "{}",
            cli.message
        );
        let fix = cli.fix.expect("a fix");
        assert!(fix.starts_with("Nothing was ingested"), "{fix}");
        assert!(!fix.contains("may have been"), "{fix}");
        let seen = server.join().expect("the server thread");
        // How much of it got out before the request gave up depends on timing.
        assert!(seen[1].body.len() < 10, "{:?}", seen[1].body);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_upload_accepted_without_an_upload_id_says_it_was_committed() {
        for body in [r#"{"message":"ok"}"#, "null", "[]", r#"{"upload_id":""}"#] {
            let (server, base_url) = serve(vec![ok(), ("202 Accepted", body.to_string())]);
            let path = file_of(10);
            let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err(body));

            assert_eq!(cli.code, UNEXPECTED_RESPONSE, "{body}");
            assert!(
                cli.message.contains("without an upload id"),
                "{}",
                cli.message
            );
            assert_eq!(cli.status, Some(202));
            assert_eq!(cli.request_id.as_deref(), Some("req-2"));
            assert!(cli.body.is_some(), "{body}");
            let fix = cli.fix.expect("a fix");
            assert!(fix.contains("it is committed"), "{body}: {fix}");
            assert!(cli.next_actions.contains(&get_action()), "{body}");
            server.join().expect("the server thread");
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn an_upload_accepted_with_a_body_that_breaks_off_says_it_was_committed() {
        let (server, base_url) = serve(vec![ok(), ("202 Accepted (break off)", "{}".to_string())]);
        let path = file_of(10);
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("cut short"));

        assert_eq!(cli.status, Some(202));
        assert_eq!(cli.request_id.as_deref(), Some("req-2"));
        let fix = cli.fix.expect("a fix");
        assert!(fix.contains("it is committed"), "{fix}");
        assert!(!fix.contains("may have been"), "{fix}");
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_refusal_whose_body_breaks_off_says_nothing_was_ingested() {
        let refused = ("422 Unprocessable Entity (break off)", "{}".to_string());
        let (server, base_url) = serve(vec![ok(), refused]);
        let path = file_of(10);
        let cli = cli_error(upload(&pointed_at(&base_url), &path, &[]).expect_err("cut short"));

        assert_eq!(cli.status, Some(422));
        let fix = cli.fix.expect("a fix");
        assert!(fix.ends_with("Nothing was ingested."), "{fix}");
        assert!(!fix.contains("may have been"), "{fix}");
        server.join().expect("the server thread");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn the_advice_after_an_unanswered_upload_follows_the_operation() {
        for (extra, says, never) in [
            (&[][..], "add the data twice", "is safe"),
            (
                &["--operation", "overwrite"][..],
                "is safe",
                "add the data twice",
            ),
        ] {
            let (server, base_url) = serve(vec![ok(), (HANG_UP, String::new())]);
            let path = file_of(10);
            let cli = cli_error(upload(&pointed_at(&base_url), &path, extra).expect_err("hung up"));

            let fix = cli.fix.expect("a fix");
            assert!(fix.contains("may have been committed"), "{fix}");
            assert!(
                fix.contains(says) && !fix.contains(never),
                "{extra:?}: {fix}"
            );
            server.join().expect("the server thread");
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn a_file_of_exactly_the_limit_is_not_refused() {
        // Past the size check, the GET to the discard port fails instead.
        let path = temp_path();
        File::create(&path)
            .and_then(|file| file.set_len(MAX_FILE_SIZE_MIB * MIB))
            .expect("a sparse test file");
        let cli = cli_error(
            upload(&pointed_at("http://127.0.0.1:9"), &path, &[]).expect_err("nothing listens"),
        );

        assert_eq!(cli.code, "request_failed", "{}", cli.message);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_operation_the_spec_doesnt_list_is_refused() {
        let err = command(&bundled())
            .expect("the spec has every step")
            .try_get_matches_from(["upload", "earthquakes", "file", "--operation", "overwrit"])
            .expect_err("not an operation");

        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }

    #[test]
    fn a_login_token_is_asked_for_again_before_the_upload() {
        let asked = std::cell::Cell::new(0);
        let refresh = || {
            asked.set(asked.get() + 1);
            Some(format!("tk.{}", asked.get()))
        };
        let token = Token {
            token: Some("tk.0".to_string()),
            refresh: Some(&refresh),
            username: Some("user"),
        };
        let (server, base_url) = serve(vec![ok(), uploaded()]);
        let path = file_of(10);
        upload_with(&pointed_at(&base_url), &path, &[], token, &|err| err)
            .expect("the upload succeeds");

        let seen = server.join().expect("the server thread");
        assert!(
            seen[0].line.contains("access_token=tk.1 "),
            "{}",
            seen[0].line
        );
        assert!(
            seen[1].line.contains("access_token=tk.2&"),
            "{}",
            seen[1].line
        );
        let _ = std::fs::remove_file(path);
    }

    /// A wait can outlast a login token, so each status check asks again.
    #[test]
    fn a_login_token_is_asked_for_again_before_each_status_check() {
        let asked = std::cell::Cell::new(0);
        let refresh = || {
            asked.set(asked.get() + 1);
            Some(format!("tk.{}", asked.get()))
        };
        let token = Token {
            token: Some("tk.0".to_string()),
            refresh: Some(&refresh),
            username: Some("user"),
        };
        let (server, base_url) = serve(vec![
            ok(),
            uploaded(),
            upload_state("committed"),
            upload_state("completed"),
        ]);
        let path = file_of(10);
        upload_with(&pointed_at(&base_url), &path, &["--wait"], token, &|err| {
            err
        })
        .expect("the upload is ingested");

        let seen = server.join().expect("the server thread");
        assert_eq!(seen.len(), 4);
        for (check, expected) in seen[2..].iter().zip(["tk.3", "tk.4"]) {
            assert!(
                check.line.contains(&format!("access_token={expected}")),
                "{}",
                check.line
            );
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn the_upload_budget_grows_with_the_file_past_the_transfer_budget() {
        assert_eq!(upload_budget(None, 50 * MIB), http::TRANSFER_TIMEOUT);
        // 300 MiB at 1 Mbit/s.
        assert_eq!(
            upload_budget(None, MAX_SINGLEPART_MIB * MIB),
            Duration::from_secs(2516)
        );
        let asked = Duration::from_secs(30);
        assert_eq!(upload_budget(Some(asked), MAX_SINGLEPART_MIB * MIB), asked);
    }

    #[test]
    fn an_upload_ends_with_its_time_and_rate() {
        assert_eq!(
            uploaded_line(1000 * MIB, Duration::from_secs(25), false),
            "Uploaded 1000.0 MiB in 25.0s · 40.0 MiB/s"
        );
        assert_eq!(
            uploaded_line(1000 * MIB, Duration::from_secs(80), false),
            "Uploaded 1000.0 MiB in 1m 20s · 12.5 MiB/s"
        );
        assert_eq!(
            uploaded_line(MIB, Duration::from_millis(300), false),
            "Uploaded 1.0 MiB in 0.3s"
        );
    }

    #[test]
    fn the_meter_shows_the_share_sent_then_the_wait_for_the_api() {
        let total = 200 * MIB;
        assert_eq!(
            meter_line(50 * MIB, total, Duration::from_millis(500), None),
            "50.0 MiB of 200.0 MiB  25%"
        );
        assert_eq!(
            meter_line(50 * MIB, total, Duration::from_secs(10), None),
            "50.0 MiB of 200.0 MiB  25%  5.0 MiB/s"
        );
        assert_eq!(
            meter_line(
                total,
                total,
                Duration::from_secs(40),
                Some(Duration::from_secs(3))
            ),
            "Sent 200.0 MiB, waiting for the API (3.0s)"
        );
        assert_eq!(
            meter_line(
                total,
                total,
                Duration::from_secs(400),
                Some(Duration::from_secs(320))
            ),
            "Sent 200.0 MiB, waiting for the API (5m 20s)"
        );
    }

    #[test]
    fn the_body_counts_what_the_request_reads() {
        let sent = Arc::new(AtomicU64::new(0));
        let mut body = Counting {
            inner: &b"0123456789"[..],
            counters: vec![Arc::clone(&sent)],
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let mut chunk = [0; 4];
        body.read_exact(&mut chunk).unwrap();
        assert_eq!(sent.load(Ordering::Relaxed), 4);
        std::io::copy(&mut body, &mut std::io::sink()).unwrap();
        assert_eq!(sent.load(Ordering::Relaxed), 10);
    }
}
