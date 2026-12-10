//! What is left of `mapbox tilesets-cli`, which forwarded to the Python
//! Tilesets CLI and was replaced by `mapbox tilesets` and `mapbox datasources`.
//!
//! It is not a command any more, so help, completion and clap's "similar
//! subcommands" never offer it. A command line that names it fails to parse
//! like any unknown command, and [`removed`] turns that failure into one that
//! names the command replacing it.

use crate::output::CliError;
use crate::remedy::Remedy;
use clap::error::{ContextKind, ContextValue, ErrorKind};
use std::ffi::OsString;

/// What users typed: `mapbox tilesets-cli ...`.
pub const COMMAND: &str = "tilesets-cli";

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

/// The error to report in place of `err`, when `err` is clap refusing
/// `tilesets-cli` as a subcommand. Asking clap rather than scanning `argv`
/// keeps a value that happens to be `tilesets-cli` from counting.
pub fn removed(err: &clap::Error, argv: &[OsString]) -> Option<CliError> {
    if err.kind() != ErrorKind::InvalidSubcommand {
        return None;
    }
    match err.get(ContextKind::InvalidSubcommand) {
        Some(ContextValue::String(name)) if name == COMMAND => {}
        _ => return None,
    }
    let after = argv
        .iter()
        .position(|arg| arg == COMMAND)
        .map_or(&[][..], |at| &argv[at + 1..]);
    Some(replacement(after))
}

/// Only a known command name is echoed: the first word can be anything, a
/// token included.
fn replacement(args: &[OsString]) -> CliError {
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
            "`{name}` has no `mapbox` command yet. Other `tilesets` commands moved to \
             `mapbox tilesets` and `mapbox datasources`."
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
        replacement(&args.iter().map(OsString::from).collect::<Vec<_>>())
    }

    fn argv(args: &[&str]) -> Vec<OsString> {
        std::iter::once("mapbox")
            .chain(args.iter().copied())
            .map(OsString::from)
            .collect()
    }

    /// What clap says about this command line, handed to [`removed`].
    fn parsed(args: &[&str]) -> Option<CliError> {
        let argv = argv(args);
        let err = crate::build_app(&[])
            .try_get_matches_from(&argv)
            .expect_err("the line is refused");
        removed(&err, &argv)
    }

    #[test]
    fn only_clap_refusing_the_removed_name_is_answered() {
        let err = parsed(&["--debug", "tilesets-cli", "view-source", "user", "src"])
            .expect("the removed command is recognized");
        assert_eq!(
            err.fix.as_deref(),
            Some("Use `mapbox datasources get` instead.")
        );

        // Anything after the name is the old command's, `--help` included.
        assert!(parsed(&["tilesets-cli", "--help"]).is_some());
        assert!(parsed(&["help", "tilesets-cli"]).is_some());

        assert!(parsed(&["tileset", "list"]).is_none());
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
