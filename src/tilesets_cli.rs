//! What is left of `mapbox tilesets-cli`, which forwarded to the Python
//! Tilesets CLI and was replaced by `mapbox tilesets` and `mapbox datasources`.
//!
//! The command stays, hidden, so an old command line fails by naming the
//! command that replaces it rather than as an unknown command. It runs
//! nothing.

use crate::output::CliError;
use crate::remedy::Remedy;
use clap::{Arg, ArgMatches, Command};
use std::ffi::OsString;

/// Subcommand users typed: `mapbox tilesets-cli ...`.
pub const COMMAND: &str = "tilesets-cli";

const ARGS: &str = "args";

pub fn command() -> Command {
    Command::new(COMMAND)
        .hide(true)
        .about("Removed: use `mapbox tilesets` and `mapbox datasources`")
        // Whatever followed the name is only read for the command it named,
        // so clap must not refuse any of it, `--help` included.
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        .allow_hyphen_values(true)
        .arg(
            Arg::new(ARGS)
                .num_args(0..)
                .trailing_var_arg(true)
                .allow_hyphen_values(true)
                .value_parser(clap::value_parser!(OsString)),
        )
}

/// Each Python `tilesets` command and the native command that replaces it.
/// `None` is a command no public endpoint covers yet.
///
/// The native commands run on Tilesets API v2 and the Interlaken API, so a
/// replacement is the closest command, not always a drop-in for a v1
/// tileset or source.
pub(crate) const REPLACEMENTS: &[(&str, Option<&str>)] = &[
    ("add-source", Some("datasources upload")),
    ("create", Some("tilesets create")),
    ("delete", Some("tilesets delete")),
    ("delete-changeset", Some("datasources set-branch")),
    ("delete-source", None),
    ("estimate-area", None),
    ("job", Some("tilesets get-job")),
    ("jobs", Some("tilesets list-jobs")),
    ("list", Some("tilesets list")),
    ("list-activity", None),
    ("list-sources", Some("datasources list")),
    ("publish", Some("tilesets publish")),
    ("publish-changesets", Some("tilesets publish")),
    ("status", Some("tilesets list-jobs --limit 1")),
    ("tilejson", Some("tilesets get-tilejson")),
    ("update", Some("tilesets update")),
    ("update-recipe", Some("tilesets update-recipe")),
    ("upload-changeset", Some("datasources upload")),
    ("upload-raster-source", None),
    ("upload-source", Some("datasources upload")),
    ("validate-recipe", Some("tilesets validate-recipe")),
    ("validate-source", Some("datasources validate-geojson")),
    ("view-changeset", Some("datasources get-version")),
    ("view-recipe", Some("tilesets get-recipe")),
    ("view-source", Some("datasources get")),
];

/// Always fails, saying what to run instead.
pub fn run(matches: &ArgMatches) -> anyhow::Result<()> {
    let args: Vec<OsString> = matches
        .get_many::<OsString>(ARGS)
        .map(|vals| vals.cloned().collect())
        .unwrap_or_default();
    Err(removed(&args).into())
}

/// Only a known command name is echoed: the first word can be anything, a
/// token included.
fn removed(args: &[OsString]) -> CliError {
    let word = args
        .iter()
        .map(|arg| arg.to_string_lossy())
        .find(|arg| !arg.starts_with('-'));
    let known = word.and_then(|word| REPLACEMENTS.iter().find(|(name, _)| *name == word));
    let remedy = match known {
        Some((_, Some(replacement))) => Remedy::default()
            .with_fix(&format!("Use `mapbox {replacement}` instead."))
            .with_action(Some(format!("mapbox {replacement} --help"))),
        Some((name, None)) => Remedy::default().with_fix(&format!(
            "`{name}` has no `mapbox` command yet. Run it with the Python `tilesets` CLI \
             directly. Other `tilesets` commands moved to `mapbox tilesets` and \
             `mapbox datasources`."
        )),
        None => Remedy::default().with_fix("Use `mapbox tilesets` and `mapbox datasources`."),
    };
    CliError::new("usage", format!("`mapbox {COMMAND}` has been removed.")).with_remedy(remedy)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE_TOKEN: &str = "sk.eyJ1IjoiZmFrZSIsImEiOiJmYWtlIn0.AAAAAAAAAAAAAAAAAAAAAA";

    fn removed_for(args: &[&str]) -> CliError {
        removed(&args.iter().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn every_command_names_its_replacement() {
        for (name, replacement) in REPLACEMENTS {
            let err = removed_for(&[name, "user.tileset"]);
            assert_eq!(err.code, "usage");
            let fix = err.fix.expect("a fix");
            match replacement {
                Some(replacement) => {
                    assert_eq!(fix, format!("Use `mapbox {replacement}` instead."));
                    assert_eq!(err.next_actions, [format!("mapbox {replacement} --help")]);
                }
                None => {
                    assert!(fix.starts_with(&format!("`{name}` has no `mapbox` command yet.")));
                    assert!(err.next_actions.is_empty());
                }
            }
        }
    }

    /// A flag ahead of the command, such as `--help`, doesn't name it.
    #[test]
    fn the_command_is_the_first_word_that_is_not_a_flag() {
        let generic = "Use `mapbox tilesets` and `mapbox datasources`.";
        assert_eq!(
            removed_for(&["--verbose", "jobs", "user.tileset"])
                .fix
                .as_deref(),
            Some("Use `mapbox tilesets list-jobs` instead.")
        );
        assert_eq!(removed_for(&["--help"]).fix.as_deref(), Some(generic));
        assert_eq!(removed_for(&[]).fix.as_deref(), Some(generic));
    }

    #[test]
    fn an_unknown_word_is_not_echoed() {
        let err = removed_for(&[FAKE_TOKEN, "list"]);
        let text = format!("{} {:?} {:?}", err.message, err.fix, err.next_actions);
        assert!(!text.contains(FAKE_TOKEN), "{text}");
    }
}
