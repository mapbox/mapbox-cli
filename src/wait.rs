//! Waiting on work the server finishes after it has answered: `--wait`,
//! `--no-wait` and `--wait-timeout`, and the polling behind them.
//!
//! The caller decides how long to wait; the CLI and the server decide how
//! often to ask. A delay the server gives comes first, `retry_after_ms` in
//! the body before `Retry-After`, and is trusted even when it is short.
//! Without one, the delay doubles from 5s to a 60s cap. Each delay gets up to
//! 20% more at random, so clients that started together drift apart.
//!
//! The clock covers only the wait: uploads and the request that started the
//! work are done before it starts. When it runs out, the CLI stops asking and
//! exits non-zero; the server's work carries on.

use std::cell::RefCell;
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::{Duration, Instant};

use anyhow::Result;
use clap::{Arg, ArgAction, ArgMatches};
use serde_json::Value;

use crate::output::{self, style, CliError, Mode};
use crate::remedy::Remedy;

pub const WAIT_ARG: &str = "wait";
pub const NO_WAIT_ARG: &str = "no-wait";
pub const WAIT_TIMEOUT_ARG: &str = "wait-timeout";

/// The error code for a wait that ran out of time.
pub const TIMED_OUT: &str = "wait_timeout";

pub(crate) const DEFAULT_LIMIT: Duration = Duration::from_secs(30 * 60);
const LONGEST_LIMIT_SECONDS: f64 = 86_400.0;
const FIRST_DELAY: Duration = Duration::from_secs(5);
const LONGEST_DELAY: Duration = Duration::from_secs(60);
/// A server's delay is trusted below [`FIRST_DELAY`]; this only keeps a `0`
/// from becoming a busy loop.
const SHORTEST_SERVER_DELAY: Duration = Duration::from_millis(250);
const MOST_JITTER: f64 = 0.2;
pub const ERRORS_IN_A_ROW: u32 = 5;
/// How long before the deadline the last check goes out, so it has time to
/// be answered. A status check is a small GET.
const LAST_CHECK: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Default {
    Wait,
    NoWait,
}

pub fn args(default: Default) -> [Arg; 3] {
    let (wait, no_wait) = match default {
        Default::Wait => (
            "Wait until the server has finished (the default)",
            "Return once the server has accepted the work, without waiting for it to finish",
        ),
        Default::NoWait => (
            "Wait until the server has finished",
            "Return without waiting for the server to finish (the default)",
        ),
    };
    [
        Arg::new(WAIT_ARG)
            .long(WAIT_ARG)
            .action(ArgAction::SetTrue)
            .help(wait),
        Arg::new(NO_WAIT_ARG)
            .long(NO_WAIT_ARG)
            .action(ArgAction::SetTrue)
            .conflicts_with_all([WAIT_ARG, WAIT_TIMEOUT_ARG])
            .help(no_wait),
        Arg::new(WAIT_TIMEOUT_ARG)
            .long(WAIT_TIMEOUT_ARG)
            .value_name("DURATION")
            .value_parser(parse_limit)
            .help(
                "How long to wait, in seconds or with a unit: 90, 90s, 30m, 2h. At most 24h; \
                 defaults to 30m. Implies --wait",
            ),
    ]
}

/// How long to wait, or `None` when the command should not wait.
pub fn requested(matches: &ArgMatches, default: Default) -> Option<Duration> {
    let limit = matches.get_one::<Duration>(WAIT_TIMEOUT_ARG).copied();
    let wait = matches.get_flag(WAIT_ARG)
        || limit.is_some()
        || (default == Default::Wait && !matches.get_flag(NO_WAIT_ARG));
    wait.then(|| limit.unwrap_or(DEFAULT_LIMIT))
}

/// Seconds, as `--timeout` takes them, or a number with `s`, `m` or `h`.
pub fn parse_limit(text: &str) -> Result<Duration, String> {
    let expected = || "expected a duration above 0 and no more than 24h, like `90`, `30m` or `2h`";
    let text = text.trim();
    let (number, scale) = match text.chars().last() {
        Some('s') => (&text[..text.len() - 1], 1.0),
        Some('m') => (&text[..text.len() - 1], 60.0),
        Some('h') => (&text[..text.len() - 1], 3600.0),
        _ => (text, 1.0),
    };
    let seconds = number
        .trim()
        .parse::<f64>()
        .map_err(|_| expected().to_string())?
        * scale;
    if !seconds.is_finite() || seconds <= 0.0 || seconds > LONGEST_LIMIT_SECONDS {
        return Err(expected().to_string());
    }
    Ok(Duration::from_secs_f64(seconds))
}

/// The delay a server asked for: `retry_after_ms` in the body, else the
/// `Retry-After` header in seconds. An HTTP date in `Retry-After` is ignored.
pub fn server_delay(body: Option<&Value>, retry_after: Option<&str>) -> Option<Duration> {
    let from_body = body
        .and_then(|body| body.get("retry_after_ms"))
        .and_then(Value::as_u64)
        .map(Duration::from_millis);
    let from_header = retry_after
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    // Past the longest wait there is nothing to schedule, and capping here
    // keeps the jitter's multiplication from overflowing.
    from_body
        .or(from_header)
        .map(|delay| delay.min(Duration::from_secs_f64(LONGEST_LIMIT_SECONDS)))
}

/// A job has ended once `completed` is set. Its stage is read too, in case
/// an answer leaves `completed` out.
pub fn job_done(job: &Value) -> bool {
    !job["completed"].is_null()
        || matches!(
            job["stage"].as_str(),
            Some("success" | "complete" | "failed" | "superseded")
        )
}

pub fn upload_done(upload: &Value) -> bool {
    matches!(
        upload["status"].as_str(),
        Some("completed" | "failed" | "retry")
    )
}

pub const JOB_FAILED: &str = "job_failed";

/// The error a finished job exits with, if it did not succeed.
pub fn job_failure(job: &Value) -> Option<anyhow::Error> {
    let stage = job["stage"].as_str().unwrap_or("unknown");
    if matches!(stage, "success" | "complete") {
        return None;
    }
    let errors: Vec<&str> = job["errors"]
        .as_array()
        .map(|errors| errors.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let why = if errors.is_empty() {
        String::new()
    } else {
        format!(": {}", errors.join("; "))
    };
    let fix = if stage == "superseded" {
        "A later publish of the tileset replaced this job; `mapbox tilesets list-jobs` shows it."
    } else {
        "This job published nothing. Fix what its errors say, then publish again."
    };
    Some(
        CliError::new(
            JOB_FAILED,
            format!(
                "Job {} ended as `{stage}`{why}",
                job["id"].as_str().unwrap_or("?")
            ),
        )
        .with_remedy(Remedy::default().with_fix(fix))
        .into(),
    )
}

pub trait Clock {
    fn now(&self) -> Instant;
    fn sleep(&self, duration: Duration);
    /// A fraction of a delay to add to it, from 0 to [`MOST_JITTER`].
    fn jitter(&self) -> f64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration);
    }

    fn jitter(&self) -> f64 {
        rand::random::<f64>() * MOST_JITTER
    }
}

/// What one status check found.
pub enum Check {
    Pending {
        state: Value,
        delay: Option<Duration>,
    },
    Done(Value),
    /// No answer, a 429 or a 5xx: worth asking again.
    Retryable {
        error: anyhow::Error,
        delay: Option<Duration>,
    },
    /// Anything else ends the wait.
    Fatal(anyhow::Error),
}

pub enum Outcome {
    Done(Value),
    TimedOut,
    /// [`ERRORS_IN_A_ROW`] checks failed in a row; the last one's error.
    GaveUp(anyhow::Error),
}

/// Checks until the work is done, the limit passes, or too many checks in a
/// row fail. `delay` is the server's, from the answer that started the wait.
/// `check` is given the time left, which caps its request, and `seen` each
/// pending state.
pub fn poll(
    clock: &dyn Clock,
    limit: Duration,
    mut delay: Option<Duration>,
    mut check: impl FnMut(Duration) -> Check,
    mut seen: impl FnMut(&Value) -> Result<()>,
) -> Result<Outcome> {
    let deadline = clock.now() + limit;
    let mut cycles = 0u32;
    let mut errors = 0u32;
    let mut last = false;
    loop {
        let now = clock.now();
        if now >= deadline || last {
            return Ok(Outcome::TimedOut);
        }
        let mut wait = next_delay(delay, cycles, clock.jitter());
        cycles = cycles.saturating_add(1);
        if now + wait >= deadline {
            // A server's delay is honored even at the cost of the last check.
            if delay.is_some() {
                clock.sleep(deadline - now);
                return Ok(Outcome::TimedOut);
            }
            // Otherwise one more check goes out in time to be answered, so
            // work that ends in the last minute isn't reported as a timeout,
            // and a limit under the first delay still checks once.
            wait = (deadline - now).saturating_sub(LAST_CHECK);
            last = true;
        }
        clock.sleep(wait);
        let now = clock.now();
        if now >= deadline {
            return Ok(Outcome::TimedOut);
        }
        match check(deadline - now) {
            Check::Done(state) => return Ok(Outcome::Done(state)),
            Check::Pending { state, delay: next } => {
                errors = 0;
                delay = next;
                seen(&state)?;
            }
            Check::Retryable { error, delay: next } => {
                // A request cut off by the deadline is the timeout, not
                // another failure.
                if clock.now() >= deadline {
                    return Ok(Outcome::TimedOut);
                }
                errors += 1;
                if errors >= ERRORS_IN_A_ROW {
                    return Ok(Outcome::GaveUp(error));
                }
                delay = next;
            }
            Check::Fatal(error) => return Err(error),
        }
    }
}

/// Delays that double from `first` up to `longest`.
#[derive(Clone, Copy)]
pub(crate) struct Backoff {
    pub first: Duration,
    pub longest: Duration,
}

const POLLING: Backoff = Backoff {
    first: FIRST_DELAY,
    longest: LONGEST_DELAY,
};

/// The server's delay if it gave one, even below `backoff`'s, else
/// `backoff`'s delay for this cycle; with `jitter` added.
pub(crate) fn backoff_delay(
    server: Option<Duration>,
    cycles: u32,
    backoff: Backoff,
    jitter: f64,
) -> Duration {
    let base = match server {
        Some(server) => server.max(SHORTEST_SERVER_DELAY),
        None => backoff
            .first
            .saturating_mul(1u32.checked_shl(cycles).unwrap_or(u32::MAX))
            .min(backoff.longest),
    };
    base.mul_f64(1.0 + jitter.clamp(0.0, MOST_JITTER))
}

/// Pending answers and failures both count as cycles, so neither resets the
/// backoff.
fn next_delay(server: Option<Duration>, cycles: u32, jitter: f64) -> Duration {
    backoff_delay(server, cycles, POLLING, jitter)
}

/// One wait, as a command runs it.
pub struct Follow<'a> {
    pub mode: Mode,
    pub service: &'a str,
    pub limit: Duration,
    /// What is waited on, as a sentence goes on: `job abc`.
    pub what: String,
    /// The command that resumes the wait.
    pub resume: Option<String>,
    /// What running the command again would repeat, for a failed check to
    /// warn about: `job abc was already started`. `None` when nothing would.
    pub already: Option<String>,
    /// The word a person reads progress by: a job's `stage`.
    pub summary: fn(&Value) -> Option<String>,
    /// Whether a final state is a failure, for the timeline's last mark.
    pub failed: fn(&Value) -> bool,
}

impl Follow<'_> {
    /// Waits on work `first` said was pending, then prints and returns its
    /// final state. Progress goes to stderr and only the final state to
    /// stdout, so `-o json` stays one document however many checks it took.
    pub fn run(
        &self,
        clock: &dyn Clock,
        first: &Value,
        delay: Option<Duration>,
        check: impl FnMut(Duration) -> Check,
    ) -> Result<Value> {
        let state = self.wait(clock, first, delay, check)?;
        self.print(&state)?;
        Ok(state)
    }

    /// [`Follow::run`] without printing the final state, for a command that
    /// goes on to do more and has a result of its own.
    pub fn wait(
        &self,
        clock: &dyn Clock,
        first: &Value,
        delay: Option<Duration>,
        check: impl FnMut(Duration) -> Check,
    ) -> Result<Value> {
        let color = style::enabled(std::io::stderr().is_terminal());
        // Without a stage to show, the command's own answer may still say
        // something a person should see, such as how a publish is billed.
        if (self.summary)(first).is_none() {
            if let Some(message) = first["message"].as_str() {
                output::progress(message);
            }
        }
        output::progress(&format!(
            "Waiting up to {} for {}. {}",
            human(self.limit),
            self.what,
            style::paint(
                "Stopping the wait leaves it running.",
                &style::muted(),
                color
            )
        ));
        let started = clock.now();
        // `--debug`'s request lines don't break the line: it is cleared
        // before each check and drawn again below what the check printed.
        let live = (!self.mode.is_json()).then(Live::for_stderr).flatten();
        let clock = Watched {
            inner: clock,
            live: live.as_ref(),
        };
        let mut last_summary = None;
        let mut seen = |state: &Value| -> Result<()> {
            let summary = (self.summary)(state);
            if summary.is_some() && summary != last_summary {
                let summary = summary.as_deref().unwrap_or_default();
                let now = clock.now();
                if let Some(live) = &live {
                    live.clear();
                    live.entered(summary, now);
                }
                output::progress(&timeline_line(
                    now.saturating_duration_since(started),
                    Step::Passing,
                    summary,
                    color,
                ));
            }
            // The timeout says where things stood.
            if summary.is_some() {
                last_summary = summary;
            }
            Ok(())
        };
        seen(first)?;
        let outcome = poll(&clock, self.limit, delay, check, &mut seen);
        if let Some(live) = &live {
            live.clear();
        }
        match outcome.map_err(|error| self.interrupted(error))? {
            Outcome::Done(state) => {
                // The last step says how long the whole wait took and how it
                // ended, even when its state reads the same as the one before.
                let step = if (self.failed)(&state) {
                    Step::Failed
                } else {
                    Step::Succeeded
                };
                let summary = (self.summary)(&state).unwrap_or_else(|| "done".into());
                let at = clock.now().saturating_duration_since(started);
                output::progress(&timeline_line(at, step, &summary, color));
                Ok(state)
            }
            Outcome::TimedOut => {
                Err(self.timed_out(last_summary.or_else(|| (self.summary)(first))))
            }
            Outcome::GaveUp(error) => Err(self.gave_up(error)),
        }
    }

    fn print(&self, state: &Value) -> Result<()> {
        print_final(self.mode, self.service, state)
    }

    fn timed_out(&self, last: Option<String>) -> anyhow::Error {
        let state = last
            .map(|s| format!(", and was last `{s}`"))
            .unwrap_or_default();
        CliError::new(
            TIMED_OUT,
            format!(
                "Stopped waiting after {}: {} had not finished{state}",
                human(self.limit),
                self.what
            ),
        )
        .with_remedy(
            Remedy::default()
                .with_fix(
                    "Only the wait stopped; the server carries on. The command below checks on \
                     it, and waits again.",
                )
                .with_action(self.resume.clone()),
        )
        .into()
    }

    fn gave_up(&self, error: anyhow::Error) -> anyhow::Error {
        let fix = "The server may still be working on it. The command below checks on it, and \
                   waits again.";
        match error.downcast::<CliError>() {
            Ok(mut cli) => {
                cli.message = format!(
                    "Stopped waiting after {ERRORS_IN_A_ROW} failed checks in a row on {}. The last: {}",
                    self.what, cli.message
                );
                cli.fix = Some(fix.to_string());
                if let Some(resume) = &self.resume {
                    cli.next_actions.push(resume.clone());
                }
                cli.into()
            }
            Err(other) => other.context(format!(
                "Stopped waiting after {ERRORS_IN_A_ROW} failed checks in a row on {}. {fix}",
                self.what
            )),
        }
    }

    /// A check that failed in a way not worth repeating. The work it was
    /// checking on had already started, so the error says so: a caller who
    /// ran the command again would start it twice. Any `fix` already there,
    /// such as a login's, stays.
    fn interrupted(&self, error: anyhow::Error) -> anyhow::Error {
        let note = self.already.as_ref().map(|already| {
            format!(
                "Only the wait failed: {already}, so running the command again would repeat it."
            )
        });
        match error.downcast::<CliError>() {
            Ok(mut cli) => {
                if let Some(note) = note {
                    cli.message = format!("{}. {note}", cli.message.trim_end_matches('.'));
                }
                if let Some(resume) = &self.resume {
                    cli.next_actions.push(resume.clone());
                }
                cli.into()
            }
            Err(other) => match note {
                Some(note) => other.context(note),
                None => other,
            },
        }
    }
}

/// How [`Follow::run`] prints the state a wait ended on.
pub fn print_final(mode: Mode, service: &str, state: &Value) -> Result<()> {
    // Sets the result apart from the progress above it.
    output::progress("");
    if mode.is_json() {
        return output::emit_value(mode, state, None, Some(service), None);
    }
    let (shown, left_out) = glance(state);
    let note = (!left_out.is_empty()).then(|| {
        let names: Vec<String> = left_out.iter().map(|key| format!("`{key}`")).collect();
        format!("Left out above: {}.", names.join(", "))
    });
    output::emit_value(mode, &shown, None, Some(service), note.as_deref())
}

/// `30m`, `2h`, `90s`, `2.5s`.
pub fn human(duration: Duration) -> String {
    let ms = duration.as_millis();
    if ms > 0 && ms.is_multiple_of(3_600_000) {
        format!("{}h", ms / 3_600_000)
    } else if ms > 0 && ms.is_multiple_of(60_000) {
        format!("{}m", ms / 60_000)
    } else if ms.is_multiple_of(1000) {
        format!("{}s", ms / 1000)
    } else {
        format!("{:.1}s", duration.as_secs_f64())
    }
}

/// The final state as a person reads it after a wait: the fields a field
/// list can show, and the names of the rest. A finished job carries its
/// recipe and per-zoom tile statistics, which would otherwise turn the whole
/// answer into screens of JSON. `-o json` still prints every field.
fn glance(state: &Value) -> (Value, Vec<String>) {
    let Some(object) = state.as_object() else {
        return (state.clone(), Vec::new());
    };
    let flat = |value: &Value| match value {
        Value::Array(items) => items
            .iter()
            .all(|item| !item.is_object() && !item.is_array()),
        Value::Object(_) => false,
        _ => true,
    };
    let mut shown = serde_json::Map::new();
    let mut left_out = Vec::new();
    for (key, value) in object {
        let fits = match value {
            Value::Object(nested) => nested.values().all(flat),
            other => flat(other),
        };
        if fits {
            shown.insert(key.clone(), value.clone());
        } else {
            left_out.push(key.clone());
        }
    }
    if shown.is_empty() {
        // Nothing would be left to read.
        return (state.clone(), Vec::new());
    }
    (Value::Object(shown), left_out)
}

/// One step of the wait as it is printed: when the state was first seen,
/// counted from the start of the wait, then the state.
#[derive(Clone, Copy)]
enum Step {
    Passing,
    Succeeded,
    Failed,
}

fn timeline_line(at: Duration, step: Step, summary: &str, color: bool) -> String {
    let at = format!("{:>7}", elapsed(at));
    let (mark, look) = match step {
        Step::Passing => ("·", style::muted()),
        Step::Succeeded => ("✓", style::accent()),
        Step::Failed => ("✗", style::error()),
    };
    format!(
        "{}  {} {summary}",
        style::paint(&at, &style::muted(), color),
        style::paint(mark, &look, color)
    )
}

/// The line redrawn below the timeline: how long the current state has
/// lasted, and when the next check goes out. Cleared while a check is in
/// flight.
fn live_line(frame: &str, summary: &str, lasted: Duration, next: Duration) -> String {
    let state = if summary.is_empty() {
        "waiting"
    } else {
        summary
    };
    format!(
        "{frame} {state} for {} · next check in {}s",
        elapsed(lasted),
        next.as_secs_f64().ceil() as u64
    )
}

/// Whole seconds: `3s`, `2m 05s`, `1h 02m`. Checks are seconds apart, so a
/// tenth would only flicker.
fn elapsed(duration: Duration) -> String {
    let seconds = duration.as_secs();
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{}m {:02}s", seconds / 60, seconds % 60),
        _ => format!("{}h {:02}m", seconds / 3600, seconds % 3600 / 60),
    }
}

/// The spinner's frame rate, as a workflow step's; the seconds beside it
/// still change once a second.
const TICK: Duration = Duration::from_millis(80);

/// Whether a live line is on screen, for the Ctrl-C handler, which runs on
/// its own thread and outlives any one [`Live`].
static DRAWN: AtomicBool = AtomicBool::new(false);
const CLEAR_LINE: &str = "\r\x1b[2K";

/// Ctrl-C would otherwise end the process with the line still drawn and the
/// prompt landing after it, since nothing unwinds to drop [`Live`].
fn clear_on_interrupt() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        // Without the handler Ctrl-C keeps its default; only the line stays.
        let _ = ctrlc::set_handler(|| {
            // Held until exit, so the waiting thread can't draw it again.
            let mut stderr = std::io::stderr().lock();
            interrupted(&DRAWN, &mut stderr);
            // What a shell reports for a process Ctrl-C ended.
            std::process::exit(130);
        });
    });
}

fn interrupted(drawn: &AtomicBool, out: &mut dyn Write) {
    if drawn.swap(false, Ordering::SeqCst) {
        let _ = out.write_all(CLEAR_LINE.as_bytes());
    }
    let _ = out.flush();
}

/// The line a person at a terminal watches during a wait. Not drawn under an
/// agent, which would read every redraw as output, nor on a
/// stream that can't redraw a line in place. Dropping it clears the line, and
/// so does Ctrl-C.
struct Live {
    color: bool,
    shown: RefCell<Shown>,
}

#[derive(Default)]
struct Shown {
    summary: String,
    since: Option<Instant>,
    frame: usize,
    drawn: bool,
}

impl Live {
    fn for_stderr() -> Option<Live> {
        let terminal = std::io::stderr().is_terminal();
        (style::redraws(terminal) && crate::agent_detect::detect_agent().is_none()).then(|| {
            clear_on_interrupt();
            Live {
                color: style::enabled(terminal),
                shown: RefCell::default(),
            }
        })
    }

    fn entered(&self, summary: &str, at: Instant) {
        let mut shown = self.shown.borrow_mut();
        shown.summary = summary.to_string();
        shown.since = Some(at);
    }

    fn draw(&self, now: Instant, next_check: Instant) {
        // A wait sent to the background with Ctrl-Z and `bg` must not draw
        // over the prompt.
        if !crate::datasources_upload::in_foreground() {
            return;
        }
        let mut shown = self.shown.borrow_mut();
        shown.frame = (shown.frame + 1) % FRAMES.len();
        let lasted = shown
            .since
            .map(|since| now.saturating_duration_since(since))
            .unwrap_or_default();
        let next = next_check.saturating_duration_since(now);
        let line = live_line(FRAMES[shown.frame], &shown.summary, lasted, next);
        // Set first: a Ctrl-C between the two then clears a line that may
        // not be there yet, which is harmless, rather than missing one.
        DRAWN.store(true, Ordering::SeqCst);
        eprint!(
            "{CLEAR_LINE}  {}",
            style::paint(&line, &style::muted(), self.color)
        );
        shown.drawn = true;
    }

    fn clear(&self) {
        let mut shown = self.shown.borrow_mut();
        if shown.drawn {
            eprint!("{CLEAR_LINE}");
            shown.drawn = false;
            DRAWN.store(false, Ordering::SeqCst);
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.clear();
    }
}

const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// A clock whose sleeps keep the live line moving.
struct Watched<'a> {
    inner: &'a dyn Clock,
    live: Option<&'a Live>,
}

impl Clock for Watched<'_> {
    fn now(&self) -> Instant {
        self.inner.now()
    }

    fn jitter(&self) -> f64 {
        self.inner.jitter()
    }

    fn sleep(&self, duration: Duration) {
        let Some(live) = self.live else {
            return self.inner.sleep(duration);
        };
        let end = self.inner.now() + duration;
        loop {
            let now = self.inner.now();
            if now >= end {
                break;
            }
            live.draw(now, end);
            self.inner.sleep((end - now).min(TICK));
        }
        // A check follows, and what it prints, such as a failed token
        // refresh's warning, must not land in the middle of the line.
        live.clear();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Time that moves only when slept, with a fixed jitter. `Sync`, so an
    /// upload's part threads can sleep on it too.
    pub(crate) struct FakeClock {
        start: Instant,
        elapsed: Mutex<Duration>,
        jitter: f64,
        slept: Mutex<Vec<Duration>>,
    }

    impl FakeClock {
        pub(crate) fn new(jitter: f64) -> Self {
            FakeClock {
                start: Instant::now(),
                elapsed: Mutex::new(Duration::ZERO),
                jitter,
                slept: Mutex::new(vec![]),
            }
        }

        pub(crate) fn advance(&self, by: Duration) {
            *self.elapsed.lock().expect("the fake clock") += by;
        }

        pub(crate) fn elapsed(&self) -> Duration {
            *self.elapsed.lock().expect("the fake clock")
        }

        /// Every sleep so far, in the order they began.
        pub(crate) fn slept(&self) -> Vec<Duration> {
            self.slept.lock().expect("the fake clock").clone()
        }
    }

    impl Clock for FakeClock {
        fn now(&self) -> Instant {
            self.start + self.elapsed()
        }

        fn sleep(&self, duration: Duration) {
            self.slept.lock().expect("the fake clock").push(duration);
            self.advance(duration);
        }

        fn jitter(&self) -> f64 {
            self.jitter
        }
    }

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    fn pending() -> Check {
        Check::Pending {
            state: serde_json::json!({"stage": "processing"}),
            delay: None,
        }
    }

    fn retryable() -> Check {
        Check::Retryable {
            error: CliError::new("http_503", "Try later").into(),
            delay: None,
        }
    }

    fn run(clock: &FakeClock, limit: Duration, answers: Vec<Check>) -> (Outcome, usize) {
        let mut answers = answers.into_iter();
        let mut asked = 0;
        let outcome = poll(
            clock,
            limit,
            None,
            |_| {
                asked += 1;
                answers.next().expect("asked once more than expected")
            },
            |_| Ok(()),
        )
        .expect("no fatal error");
        (outcome, asked)
    }

    #[test]
    fn the_client_delay_doubles_from_five_seconds_to_a_minute() {
        let delays: Vec<u64> = (0..7)
            .map(|cycle| next_delay(None, cycle, 0.0).as_secs())
            .collect();
        assert_eq!(delays, [5, 10, 20, 40, 60, 60, 60]);
        assert_eq!(next_delay(None, 200, 0.0), secs(60));
    }

    #[test]
    fn jitter_only_lengthens_a_delay_by_up_to_a_fifth() {
        assert_eq!(next_delay(None, 0, 0.2), Duration::from_secs(6));
        assert_eq!(next_delay(None, 0, 5.0), Duration::from_secs(6));
        assert_eq!(next_delay(None, 0, -1.0), Duration::from_secs(5));
        assert_eq!(next_delay(Some(secs(120)), 0, 0.2), secs(144));
    }

    #[test]
    fn a_server_delay_is_trusted_below_the_client_minimum_and_above_its_cap() {
        assert_eq!(
            next_delay(Some(Duration::from_secs(2)), 0, 0.0),
            Duration::from_secs(2)
        );
        assert_eq!(next_delay(Some(secs(300)), 9, 0.0), secs(300));
        // Only a zero is raised, so it can't become a busy loop.
        assert_eq!(
            next_delay(Some(Duration::ZERO), 0, 0.0),
            SHORTEST_SERVER_DELAY
        );
    }

    #[test]
    fn the_body_delay_comes_before_the_header() {
        let body = serde_json::json!({"status": "planning", "retry_after_ms": 1500});
        assert_eq!(
            server_delay(Some(&body), Some("30")),
            Some(Duration::from_millis(1500))
        );
        assert_eq!(server_delay(None, Some(" 30 ")), Some(secs(30)));
        assert_eq!(
            server_delay(
                Some(&serde_json::json!({})),
                Some("Wed, 21 Oct 2015 07:28:00 GMT")
            ),
            None
        );
        assert_eq!(server_delay(None, Some("99999999999")), Some(secs(86_400)));
    }

    #[test]
    fn server_cycles_count_toward_the_client_backoff() {
        let clock = FakeClock::new(0.0);
        let mut answers = vec![
            Check::Pending {
                state: Value::Null,
                delay: Some(Duration::from_secs(1)),
            },
            pending(),
            Check::Done(Value::Null),
        ]
        .into_iter();
        poll(
            &clock,
            secs(600),
            Some(Duration::from_secs(1)),
            |_| answers.next().unwrap(),
            |_| Ok(()),
        )
        .unwrap();
        // Two server-directed cycles, then the client's third: 20s.
        assert_eq!(clock.slept(), [secs(1), secs(1), secs(20)]);
    }

    #[test]
    fn a_wait_ends_with_the_done_state() {
        let clock = FakeClock::new(0.0);
        let (outcome, asked) = run(
            &clock,
            secs(600),
            vec![
                pending(),
                pending(),
                Check::Done(serde_json::json!({"stage": "success"})),
            ],
        );
        assert!(matches!(outcome, Outcome::Done(state) if state["stage"] == "success"));
        assert_eq!(asked, 3);
        assert_eq!(clock.elapsed(), secs(5 + 10 + 20));
    }

    #[test]
    fn the_last_check_goes_out_before_the_deadline_rather_than_not_at_all() {
        let clock = FakeClock::new(0.0);
        // 5 + 10 = 15s; the next would start at 35s, past 30s, so it goes
        // out at 20s, leaving it 10s to be answered.
        let (outcome, asked) = run(&clock, secs(30), vec![pending(), pending(), pending()]);
        assert!(matches!(outcome, Outcome::TimedOut));
        assert_eq!(asked, 3);
        assert_eq!(clock.slept(), [secs(5), secs(10), secs(5)]);
    }

    #[test]
    fn work_that_ends_by_the_last_check_is_done_not_timed_out() {
        let clock = FakeClock::new(0.0);
        let (outcome, asked) = run(
            &clock,
            secs(30),
            vec![pending(), pending(), Check::Done(Value::Null)],
        );
        assert!(matches!(outcome, Outcome::Done(_)));
        assert_eq!(asked, 3);
    }

    #[test]
    fn a_limit_under_the_first_delay_still_checks_once() {
        let clock = FakeClock::new(0.0);
        let mut given = None;
        let outcome = poll(
            &clock,
            secs(4),
            None,
            |remaining| {
                given = Some(remaining);
                pending()
            },
            |_| Ok(()),
        )
        .unwrap();
        assert!(matches!(outcome, Outcome::TimedOut));
        assert_eq!(given, Some(secs(4)));
        assert_eq!(clock.elapsed(), Duration::ZERO);
    }

    #[test]
    fn a_server_delay_past_the_deadline_is_not_cut_short_for_a_last_check() {
        let clock = FakeClock::new(0.0);
        let outcome = poll(
            &clock,
            secs(30),
            Some(secs(45)),
            |_| panic!("checked before the server's delay"),
            |_| Ok(()),
        )
        .unwrap();
        assert!(matches!(outcome, Outcome::TimedOut));
        assert_eq!(clock.elapsed(), secs(30));
    }

    #[test]
    fn a_check_cut_off_by_the_deadline_is_a_timeout() {
        let clock = FakeClock::new(0.0);
        let mut asked = 0;
        let outcome = poll(
            &clock,
            secs(8),
            None,
            |remaining| {
                asked += 1;
                assert_eq!(remaining, secs(3));
                clock.advance(remaining);
                retryable()
            },
            |_| Ok(()),
        )
        .unwrap();
        assert!(matches!(outcome, Outcome::TimedOut));
        assert_eq!(asked, 1);
    }

    #[test]
    fn five_failures_in_a_row_stop_the_wait_and_a_pending_answer_resets_the_count() {
        let clock = FakeClock::new(0.0);
        let answers = vec![
            retryable(),
            retryable(),
            pending(),
            retryable(),
            retryable(),
            retryable(),
            retryable(),
            retryable(),
        ];
        let (outcome, asked) = run(&clock, Duration::from_secs(86_400), answers);
        let Outcome::GaveUp(error) = outcome else {
            panic!("expected to give up");
        };
        assert_eq!(error.to_string(), "Try later");
        assert_eq!(asked, 8);
    }

    #[test]
    fn a_fatal_answer_ends_the_wait_at_once() {
        let clock = FakeClock::new(0.0);
        let mut answers = vec![
            pending(),
            Check::Fatal(CliError::new("http_404", "Not Found").into()),
        ]
        .into_iter();
        let result = poll(
            &clock,
            secs(600),
            None,
            |_| answers.next().unwrap(),
            |_| Ok(()),
        );
        assert_eq!(result.err().unwrap().to_string(), "Not Found");
    }

    #[test]
    fn a_limit_is_seconds_or_a_number_with_a_unit() {
        assert_eq!(parse_limit("90"), Ok(secs(90)));
        assert_eq!(parse_limit("2.5"), Ok(Duration::from_millis(2500)));
        assert_eq!(parse_limit("90s"), Ok(secs(90)));
        assert_eq!(parse_limit("30m"), Ok(secs(1800)));
        assert_eq!(parse_limit(" 24h "), Ok(secs(86_400)));
        for bad in [
            "",
            "0",
            "-5",
            "25h",
            "1d",
            "m",
            "inf",
            "nan",
            "1h30m",
            "30 minutes",
        ] {
            assert!(parse_limit(bad).is_err(), "{bad} should be refused");
        }
    }

    #[test]
    fn the_timeline_lines_up_each_state_after_when_it_was_seen() {
        assert_eq!(
            timeline_line(Duration::from_millis(5900), Step::Passing, "queued", false),
            "     5s  · queued"
        );
        assert_eq!(
            timeline_line(secs(182), Step::Succeeded, "success", false),
            " 3m 02s  ✓ success"
        );
        assert_eq!(
            timeline_line(secs(3720), Step::Failed, "failed", false),
            " 1h 02m  ✗ failed"
        );
    }

    #[test]
    fn a_finished_job_is_shown_without_its_recipe_and_tile_statistics() {
        let job = serde_json::json!({
            "id": "job1",
            "stage": "success",
            "cu": 0.35,
            "errors": [],
            "warnings": ["slow"],
            "recipe": {"version": 1, "layers": {"quakes": {"maxzoom": 6}}},
            "layer_stats": {"quakes": {"zooms": {"0": {"size_histogram": [0, 0]}}}},
            "tags": {"preview": "a6"},
        });
        let (shown, left_out) = glance(&job);
        assert_eq!(
            shown,
            serde_json::json!({
                "id": "job1",
                "stage": "success",
                "cu": 0.35,
                "errors": [],
                "warnings": ["slow"],
                "tags": {"preview": "a6"},
            })
        );
        assert_eq!(left_out, ["layer_stats", "recipe"]);
        // A flat state, as an upload's, is shown whole.
        let upload = serde_json::json!({"upload_id": "up1", "status": "completed"});
        assert_eq!(glance(&upload), (upload.clone(), Vec::<String>::new()));
    }

    #[test]
    fn the_live_line_counts_down_to_the_next_check() {
        assert_eq!(
            live_line("⠋", "processing", secs(130), Duration::from_millis(7200)),
            "⠋ processing for 2m 10s · next check in 8s"
        );
        assert_eq!(
            live_line("⠋", "", secs(3), secs(5)),
            "⠋ waiting for 3s · next check in 5s"
        );
    }

    #[test]
    fn ctrl_c_clears_a_drawn_line_and_nothing_else() {
        let drawn = AtomicBool::new(true);
        let mut out = Vec::new();
        interrupted(&drawn, &mut out);
        assert_eq!(out, CLEAR_LINE.as_bytes());
        assert!(!drawn.load(Ordering::SeqCst));

        let mut out = Vec::new();
        interrupted(&drawn, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn a_duration_reads_in_its_largest_whole_unit() {
        assert_eq!(human(secs(1800)), "30m");
        assert_eq!(human(secs(7200)), "2h");
        assert_eq!(human(secs(90)), "90s");
        assert_eq!(human(Duration::from_millis(2500)), "2.5s");
    }

    fn matches(default: Default, argv: &[&str]) -> Result<ArgMatches, clap::Error> {
        clap::Command::new("test")
            .args(args(default))
            .try_get_matches_from(std::iter::once("test").chain(argv.iter().copied()))
    }

    #[test]
    fn each_command_has_its_own_default_and_either_flag_overrides_it() {
        let asked = |default, argv: &[&str]| requested(&matches(default, argv).unwrap(), default);
        assert_eq!(asked(Default::Wait, &[]), Some(DEFAULT_LIMIT));
        assert_eq!(asked(Default::Wait, &["--no-wait"]), None);
        assert_eq!(asked(Default::NoWait, &[]), None);
        assert_eq!(asked(Default::NoWait, &["--wait"]), Some(DEFAULT_LIMIT));
        assert_eq!(
            asked(Default::NoWait, &["--wait-timeout", "2m"]),
            Some(secs(120))
        );
    }

    #[test]
    fn conflicting_flags_and_a_bad_limit_are_usage_errors() {
        for argv in [
            &["--wait", "--no-wait"][..],
            &["--no-wait", "--wait-timeout", "5m"],
            &["--wait-timeout", "48h"],
        ] {
            assert!(matches(Default::NoWait, argv).is_err(), "{argv:?}");
        }
    }
}
