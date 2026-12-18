//! `mapbox config` — settings that persist across shells and sessions.
//!
//! `MAPBOX_NO_UPDATE_CHECK=1` silences the update notice, but only for the
//! shell session that set it — there is no way to turn the check off once
//! and have it stay off. This is the persisted alternative: a small JSON
//! file beside the credentials, written through the same
//! [`crate::auth::write_private`] so it gets the same `0600` treatment.
//!
//! `get`/`set`/`unset` take a `key`, restricted by clap to [`KEYS`], so
//! adding a setting is a new key and a new match arm rather than a new
//! subcommand.
//! `list` needs no key at all: it walks [`KEYS`] and reports every setting's
//! current value in one call, which `get` cannot — the whole reason it
//! exists alongside `get`/`set` rather than waiting for a second setting to
//! make the gap visible.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgMatches, Command};
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::auth;
use crate::output::{self, CliError, Mode};
use crate::remedy::Remedy;

pub const COMMAND: &str = "config";

const CONFIG_FILE: &str = "config.json";

const UPDATE_CHECK_KEY: &str = "update-check";
const HISTORY_KEY: &str = "history";
const LOG_KEY: &str = "log";
const TELEMETRY_KEY: &str = "telemetry";
const UPLOAD_CONCURRENCY_KEY: &str = "upload-concurrency";
const KEYS: &[&str] = &[
    UPDATE_CHECK_KEY,
    HISTORY_KEY,
    LOG_KEY,
    TELEMETRY_KEY,
    UPLOAD_CONCURRENCY_KEY,
];

/// How many parts of a multipart datasource upload are sent at once.
pub const DEFAULT_UPLOAD_CONCURRENCY: u32 = 4;
pub const MAX_UPLOAD_CONCURRENCY: u32 = 16;

const ON: &str = "on";
const OFF: &str = "off";

/// What's persisted. `None` means "never set" for a setting whose CLI-visible
/// default is `on` — distinct from `Some(true)`, which is someone turning it
/// back on after having turned it off, but read identically by
/// [`update_check_setting`].
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
struct Config {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    update_check: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    history: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    log: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    telemetry: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    upload_concurrency: Option<u32>,
    /// Keys this version doesn't know, kept so that writing the file doesn't
    /// erase a setting a newer version saved.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

impl Config {
    /// Reads each key on its own, so one malformed value resets only that
    /// key. Parsed as a whole, a single bad value would reset every key,
    /// `telemetry` included, and an opt-out would quietly turn back on.
    fn parse(text: &str) -> Config {
        let Ok(Value::Object(mut rest)) = serde_json::from_str(text) else {
            return Config::default();
        };
        let mut flag = |key: &str| rest.remove(key).and_then(|value| value.as_bool());
        let update_check = flag("update_check");
        let history = flag("history");
        let log = flag("log");
        let telemetry = flag("telemetry");
        let upload_concurrency = rest
            .remove("upload_concurrency")
            .and_then(|value| value.as_u64())
            .and_then(|count| u32::try_from(count).ok())
            .filter(|count| (1..=MAX_UPLOAD_CONCURRENCY).contains(count));
        Config {
            update_check,
            history,
            log,
            telemetry,
            upload_concurrency,
            rest,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    Some(auth::config_dir_path()?.join(CONFIG_FILE))
}

/// The persisted config, or the all-default one when there is nothing on
/// disk yet or what's there doesn't parse — the same forgiving read
/// [`crate::update_check`]'s cache uses, and for the same reason: a
/// malformed file here should cost nothing more than falling back to
/// defaults, never a failing command.
fn read_config() -> Config {
    config_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| Config::parse(&text))
        .unwrap_or_default()
}

/// Best-effort in the read, deliberate in the write: `config set` is the one
/// command whose entire job is writing this file, so unlike the cache, a
/// failure here is reported rather than swallowed.
fn write_config(config: &Config) -> Result<()> {
    let dir = auth::config_dir()?;
    let text = serde_json::to_string(config).context("could not serialize the config")?;
    auth::write_private(&dir.join(CONFIG_FILE), &text)
}

/// Pure half of [`update_check_enabled`], so the default can be pinned
/// without going through the filesystem.
fn update_check_setting(config: &Config) -> bool {
    config.update_check.unwrap_or(true)
}

/// Whether the update check may run at all, per the persisted setting.
/// [`crate::update_check`] checks this alongside `MAPBOX_NO_UPDATE_CHECK` —
/// either one saying no is enough to stop it.
pub fn update_check_enabled() -> bool {
    update_check_setting(&read_config())
}

/// Whether [`crate::run_history`] records runs, per the persisted setting.
/// On unless turned off.
pub fn history_enabled() -> bool {
    read_config().history.unwrap_or(true)
}

/// Whether [`crate::run_log`] writes diagnostics, per the persisted setting.
/// Off unless turned on, and it has no effect while history is off.
pub fn log_enabled() -> bool {
    read_config().log.unwrap_or(false)
}

/// Whether telemetry is on, per the persisted setting. Read through
/// [`crate::telemetry::telemetry_allowed`], alongside `MAPBOX_CLI_NO_TELEMETRY`.
pub fn telemetry_enabled() -> bool {
    read_config().telemetry.unwrap_or(true)
}

/// How many parts `mapbox db datasources upload` sends at once, per the
/// persisted setting.
pub fn upload_concurrency() -> u32 {
    read_config()
        .upload_concurrency
        .unwrap_or(DEFAULT_UPLOAD_CONCURRENCY)
}

fn on_off(enabled: bool) -> &'static str {
    if enabled {
        ON
    } else {
        OFF
    }
}

/// A setting's value: most are switches, `upload-concurrency` is a count.
#[derive(Debug, PartialEq, Eq)]
enum Setting {
    Switch(bool),
    Count(u32),
}

impl Setting {
    fn text(&self) -> String {
        match self {
            Setting::Switch(enabled) => on_off(*enabled).to_string(),
            Setting::Count(count) => count.to_string(),
        }
    }

    fn json(&self) -> Value {
        match self {
            Setting::Switch(enabled) => json!(enabled),
            Setting::Count(count) => json!(count),
        }
    }
}

/// `key`'s current value in `config`, resolved to its default the same way
/// every getter here does. Shared by [`get`] and [`list`] so the two cannot
/// answer a key differently.
fn setting(config: &Config, key: &str) -> Setting {
    match key {
        UPLOAD_CONCURRENCY_KEY => Setting::Count(
            config
                .upload_concurrency
                .unwrap_or(DEFAULT_UPLOAD_CONCURRENCY),
        ),
        _ => Setting::Switch(resolve(config, key)),
    }
}

/// A switch's current value in `config`, resolved to its default.
fn resolve(config: &Config, key: &str) -> bool {
    match key {
        UPDATE_CHECK_KEY => update_check_setting(config),
        HISTORY_KEY => config.history.unwrap_or(true),
        LOG_KEY => config.log.unwrap_or(false),
        TELEMETRY_KEY => config.telemetry.unwrap_or(true),
        _ => unreachable!("clap's value_parser restricts `key` to {KEYS:?}"),
    }
}

/// Clears `key` back to "never set" in `config`, in place. The counterpart
/// to `set`'s `Some(enabled)` — distinct from setting a key to its default
/// value, which [`resolve`] would read identically but which
/// `serde(skip_serializing_if)` would not write identically: a later default
/// change reaches only a key that was actually cleared.
fn clear(config: &mut Config, key: &str) {
    match key {
        UPDATE_CHECK_KEY => config.update_check = None,
        HISTORY_KEY => config.history = None,
        LOG_KEY => config.log = None,
        TELEMETRY_KEY => config.telemetry = None,
        UPLOAD_CONCURRENCY_KEY => config.upload_concurrency = None,
        _ => unreachable!("clap's value_parser restricts `key` to {KEYS:?}"),
    }
}

pub fn command() -> Command {
    let key_arg = || {
        Arg::new("key")
            .required(true)
            .value_parser(PossibleValuesParser::new(KEYS))
            // Defaults as `resolve` reads them.
            .help(
                "update-check: look for a newer version (default on); history: record \
                 each run (on); log: keep diagnostic detail for recorded runs, needs \
                 history (off); telemetry: send usage events to Mapbox (on); \
                 upload-concurrency: parts a datasource upload sends at once (4)",
            )
    };

    Command::new(COMMAND)
        // Every key would wrap top-level help at 80 columns; `key`'s help
        // lists them all.
        .about("Get or set settings such as telemetry and upload-concurrency")
        .long_about(
            "Get or set a mapbox setting that persists across shells and sessions, \
             written to a file beside the stored credentials rather than an \
             environment variable that only lasts for the session it was set in.",
        )
        .subcommand_required(true)
        .subcommand(
            Command::new("get")
                .about("Print a setting's current value")
                .arg(key_arg()),
        )
        .subcommand(
            Command::new("set")
                .about("Turn a setting on or off, or set a number, and keep it that way")
                .arg(key_arg())
                .arg(Arg::new("value").required(true).help(format!(
                    "`on` or `off`; for upload-concurrency, a number from 1 to \
                     {MAX_UPLOAD_CONCURRENCY}"
                ))),
        )
        .subcommand(Command::new("list").about("List every setting and its current value"))
        .subcommand(
            Command::new("unset")
                .about("Clear a setting back to its default")
                .long_about(
                    "Clear a setting back to its default, rather than setting it to that \
                     default value explicitly — the difference matters the next time this \
                     CLI changes what the default is: a cleared key picks up the new default, \
                     a key explicitly set to the old default value does not.",
                )
                .arg(key_arg()),
        )
}

pub fn get(matches: &ArgMatches, mode: Mode) -> Result<()> {
    let key = matches.get_one::<String>("key").expect("required");
    let value = setting(&read_config(), key);

    output::emit(
        mode,
        &value.text(),
        json!({ "key": key, "value": value.json() }),
    )
}

/// Refuses a `config set` value its key doesn't take before the command
/// runs, as a usage error like any clap refuses (exit 2). `<value>` can't
/// carry clap's own check, which is one list for every key: a switch takes
/// `on` or `off`, `upload-concurrency` a number.
pub fn check_value(matches: &ArgMatches, app: &Command) -> std::result::Result<(), clap::Error> {
    let Some(("set", set)) = matches
        .subcommand_matches(COMMAND)
        .and_then(ArgMatches::subcommand)
    else {
        return Ok(());
    };
    let key = set.get_one::<String>("key").expect("required");
    let value = set.get_one::<String>("value").expect("required");
    parse_value(key, value).map(|_| ()).map_err(|e| {
        // Formatting against the built `config set` adds the usage and
        // "try '--help'" lines clap's own value check would have printed.
        let mut app = crate::help_layout::for_parsing(app.clone());
        app.build();
        match app
            .find_subcommand_mut(COMMAND)
            .and_then(|config| config.find_subcommand_mut("set"))
        {
            Some(set) => e.format(set),
            None => e,
        }
    })
}

/// `value` read as `key` takes it: a switch only `on` or `off`, a count only
/// digits in range.
fn parse_value(key: &str, value: &str) -> std::result::Result<Setting, clap::Error> {
    let (parsed, expected) = match key {
        UPLOAD_CONCURRENCY_KEY => (
            Some(value)
                .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|digits| digits.parse::<u32>().ok())
                .filter(|count| (1..=MAX_UPLOAD_CONCURRENCY).contains(count))
                .map(Setting::Count),
            format!(": {key} takes a number from 1 to {MAX_UPLOAD_CONCURRENCY}"),
        ),
        _ => (
            match value {
                ON => Some(Setting::Switch(true)),
                OFF => Some(Setting::Switch(false)),
                _ => None,
            },
            format!("\n  [possible values: {ON}, {OFF}]"),
        ),
    };
    parsed.ok_or_else(|| {
        clap::Error::raw(
            clap::error::ErrorKind::InvalidValue,
            format!("invalid value '{value}' for '<value>'{expected}"),
        )
    })
}

pub fn set(matches: &ArgMatches, mode: Mode) -> Result<()> {
    let key = matches.get_one::<String>("key").expect("required");
    let value = matches.get_one::<String>("value").expect("required");
    // `check_value` refused anything else before the command ran.
    let value = parse_value(key, value).map_err(|err| {
        let message = err.to_string();
        CliError::new("usage", message.trim().trim_start_matches("error: "))
    })?;
    let enabled = value == Setting::Switch(true);

    let mut config = read_config();
    // Diagnostics belong to history records, so they need history on.
    // Refused rather than stored: a setting that reads `on` and does
    // nothing would be worse than an error that says why.
    if key == LOG_KEY && enabled && !resolve(&config, HISTORY_KEY) {
        return Err(CliError::new(
            "history_required",
            "Diagnostic logging needs command history, which is off.",
        )
        .with_remedy(
            Remedy::default().with_action(Some("mapbox config set history on".to_string())),
        )
        .into());
    }
    if key == HISTORY_KEY && !enabled && resolve(&config, LOG_KEY) {
        output::progress("Diagnostic logging (`log`) stays off while history is off.");
    }
    match (key.as_str(), &value) {
        (UPDATE_CHECK_KEY, _) => config.update_check = Some(enabled),
        (HISTORY_KEY, _) => config.history = Some(enabled),
        (LOG_KEY, _) => config.log = Some(enabled),
        (TELEMETRY_KEY, _) => config.telemetry = Some(enabled),
        (UPLOAD_CONCURRENCY_KEY, Setting::Count(count)) => {
            config.upload_concurrency = Some(*count);
        }
        _ => unreachable!("clap's value_parser restricts `key` to {KEYS:?}"),
    }
    write_config(&config)?;

    output::emit(
        mode,
        &format!("{key} set to {}.", value.text()),
        json!({ "key": key, "value": value.json() }),
    )
}

pub fn list(mode: Mode) -> Result<()> {
    let config = read_config();
    let entries: Vec<Value> = KEYS
        .iter()
        .map(|key| json!({ "key": key, "value": setting(&config, key).json() }))
        .collect();

    let fields: Vec<(&str, String)> = KEYS
        .iter()
        .map(|key| (*key, setting(&config, key).text()))
        .collect();
    let text = output::field_lines(&fields, output::result_in_color());

    output::emit(mode, &text, Value::Array(entries))
}

pub fn unset(matches: &ArgMatches, mode: Mode) -> Result<()> {
    let key = matches.get_one::<String>("key").expect("required");

    let mut config = read_config();
    clear(&mut config, key);
    write_config(&config)?;

    let value = setting(&config, key);
    output::emit(
        mode,
        &format!("{key} cleared, now {} (default).", value.text()),
        json!({ "key": key, "value": value.json() }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unset_config_reads_update_check_as_on() {
        assert!(update_check_setting(&Config::default()));
    }

    #[test]
    fn the_config_round_trips_and_tolerates_an_empty_one() {
        let off = Config {
            update_check: Some(false),
            ..Config::default()
        };
        let text = serde_json::to_string(&off).expect("serialize");
        assert_eq!(text, r#"{"update_check":false}"#);
        assert_eq!(Config::parse(&text), off);

        // A file from before this key existed, or one with nothing set yet.
        let empty = Config::parse("{}");
        assert_eq!(empty.update_check, None);
        assert!(update_check_setting(&empty));
    }

    #[test]
    fn a_malformed_value_resets_only_its_own_key() {
        let config = Config::parse(r#"{"telemetry":false,"history":"off"}"#);
        assert_eq!(config.telemetry, Some(false));
        assert_eq!(config.history, None);
        assert_eq!(Config::parse("not json"), Config::default());
    }

    #[test]
    fn keys_from_a_newer_version_survive_a_write() {
        let mut config = Config::parse(r#"{"history":true,"future_key":[1]}"#);
        config.history = Some(false);
        assert_eq!(
            serde_json::to_string(&config).expect("serialize"),
            r#"{"history":false,"future_key":[1]}"#
        );
    }

    #[test]
    fn upload_concurrency_round_trips_and_ignores_a_count_out_of_range() {
        let config = Config::parse(r#"{"upload_concurrency":8}"#);
        assert_eq!(config.upload_concurrency, Some(8));
        assert_eq!(
            serde_json::to_string(&config).expect("serialize"),
            r#"{"upload_concurrency":8}"#
        );
        for bad in ["0", "17", "\"4\"", "-1", "2.5"] {
            let config = Config::parse(&format!(r#"{{"upload_concurrency":{bad}}}"#));
            assert_eq!(config.upload_concurrency, None, "{bad}");
            assert_eq!(
                setting(&config, UPLOAD_CONCURRENCY_KEY),
                Setting::Count(DEFAULT_UPLOAD_CONCURRENCY)
            );
        }
    }

    #[test]
    fn each_key_takes_only_its_own_kind_of_value() {
        assert_eq!(
            parse_value(UPLOAD_CONCURRENCY_KEY, "16").expect("in range"),
            Setting::Count(16)
        );
        assert_eq!(
            parse_value(HISTORY_KEY, OFF).expect("a switch"),
            Setting::Switch(false)
        );
        for (key, value) in [
            (UPLOAD_CONCURRENCY_KEY, "0"),
            (UPLOAD_CONCURRENCY_KEY, "17"),
            (UPLOAD_CONCURRENCY_KEY, ON),
            (HISTORY_KEY, "4"),
            (UPDATE_CHECK_KEY, "sideways"),
            (UPLOAD_CONCURRENCY_KEY, "+4"),
            (UPLOAD_CONCURRENCY_KEY, " 4"),
            (UPLOAD_CONCURRENCY_KEY, ""),
        ] {
            assert!(parse_value(key, value).is_err(), "{key} {value}");
        }
    }

    #[test]
    fn on_and_off_round_trip_through_on_off() {
        assert_eq!(on_off(true), ON);
        assert_eq!(on_off(false), OFF);
    }

    #[test]
    fn resolve_matches_update_check_setting_at_every_state() {
        for update_check in [None, Some(true), Some(false)] {
            let config = Config {
                update_check,
                ..Config::default()
            };
            assert_eq!(
                resolve(&config, UPDATE_CHECK_KEY),
                update_check_setting(&config)
            );
        }
    }

    /// `clear` and `set` leave different bytes on disk even when they leave
    /// the same *value*: this is the difference `unset` exists to offer, so
    /// it is worth pinning rather than only exercising through `resolve`,
    /// which cannot tell the two states apart by design.
    #[test]
    fn clear_removes_the_key_rather_than_writing_the_default() {
        let mut explicit_default = Config {
            update_check: Some(true),
            ..Config::default()
        };
        clear(&mut explicit_default, UPDATE_CHECK_KEY);
        assert_eq!(explicit_default, Config::default());
        assert_eq!(explicit_default.update_check, None);

        let mut explicit_off = Config {
            update_check: Some(false),
            ..Config::default()
        };
        clear(&mut explicit_off, UPDATE_CHECK_KEY);
        assert_eq!(explicit_off.update_check, None);
    }
}
