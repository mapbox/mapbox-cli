//! End-to-end tests for the `--output` contract.
//!
//! The unit tests in `src/output/mod.rs` cover mode resolution as a pure
//! function. What they cannot cover is the thing the contract is actually
//! about: which stream each kind of output lands on, in a real process, with
//! a real exit code. Cargo runs a test's child with pipes for stdout and
//! stderr, so every invocation here is a non-terminal one — which is exactly
//! the case `auto` is supposed to resolve to `json`, and the case an agent
//! calling this CLI will be in.
//!
//! Nothing here reaches the network, and nothing touches the developer's own
//! credentials: `HOME` is redirected into this target's temp dir, so the
//! `auth` commands and the credential lock files they create land there.

use std::path::PathBuf;
use std::process::{Command, Output};

/// A home directory of this test binary's own.
///
/// The credential store is `$HOME/.mapbox`, and `--profile` alone is not
/// isolation: resolving credentials for *any* profile creates a lock file next
/// to the real ones, and an `auth` command run against a real path can delete
/// them. Redirecting `HOME` moves the whole store out of harm's way.
///
/// `HOME` alone does not, though — see [`command`].
fn sandbox_home() -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("output-contract-home");
    std::fs::create_dir_all(&home).expect("create sandbox home");
    home
}

/// Runs the real binary with the developer's own environment cleared.
///
/// `MAPBOX_ACCESS_TOKEN`, `MAPBOX_USERNAME` and `MAPBOX_OUTPUT` in the
/// running shell would each change what these assertions see — and a token
/// would turn a local failure into a live API call.
///
/// `MAPBOX_CONFIG_DIR` is what actually does the isolating, and `HOME` backs
/// it up. `config_dir()` reads the variable first and falls back to
/// `dirs::home_dir().join(".mapbox")` — and on Windows `dirs::home_dir()` asks
/// the OS for `FOLDERID_Profile` rather than reading `HOME`, so a `HOME` set
/// here would be ignored and these tests would resolve to the *real*
/// `%USERPROFILE%\.mapbox`. Naming the directory outright is the one form of
/// redirection that holds on every platform.
fn command() -> Command {
    let home = sandbox_home();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mapbox"));
    // Telemetry is not under test here, and would post to Mapbox.
    cmd.env("MAPBOX_CLI_NO_TELEMETRY", "1")
        .env_remove("MAPBOX_CLI_TOKEN")
        .env("MAPBOX_INTERNAL_CLI_TOKEN_URL", "http://127.0.0.1:9/")
        .env("MAPBOX_INTERNAL_TOKENS_URL", "http://127.0.0.1:9/");
    cmd.env_remove("MAPBOX_ACCESS_TOKEN")
        .env_remove("MAPBOX_USERNAME")
        .env_remove("MAPBOX_OUTPUT")
        .env_remove("MAPBOX_YES")
        .env("HOME", &home)
        .env("MAPBOX_CONFIG_DIR", home.join(".mapbox"));
    cmd
}

fn run(args: &[&str]) -> Output {
    command().args(args).output().expect("run mapbox")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

/// Parses one line of JSON, failing with the text itself when it is not JSON
/// — an assertion on a field is useless if the reason it failed is hidden.
fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text.trim())
        .unwrap_or_else(|e| panic!("expected JSON, got {text:?} ({e})"))
}

/// A profile with no credentials file, so nothing reads or writes the
/// developer's real ones.
const UNUSED_PROFILE: [&str; 2] = ["--profile", "mapbox-cli-output-contract-test"];

/// A plain file sitting where the credential directory goes — the shape older
/// Mapbox tooling left behind at `~/.mapbox`.
///
/// `login` has to refuse *before* the browser, and this pins which refusal
/// comes first.
///
/// Originally the subject was the credential store: a plain file where
/// `~/.mapbox` goes, reported with the `mv` that fixes it, before an OAuth
/// round-trip that would have been wasted. The terminal check now runs ahead of
/// even that — `config_dir` *creates* the store, so a run that was never going
/// to finish must not get that far — which is what a test process can see, and
/// what this now asserts. The store's own message is covered by
/// `auth::tests::a_file_where_the_config_directory_belongs_says_so`, and the
/// ordering between the two by `yes_does_not_buy_a_login_a_terminal` in
/// `non_interactive.rs`.
#[test]
fn a_file_where_the_credential_directory_goes_fails_before_the_browser() {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("collision-home");
    std::fs::create_dir_all(&home).expect("create sandbox home");
    std::fs::write(home.join(".mapbox"), "pk.a-legacy-token").expect("write the legacy file");

    let out = Command::new(env!("CARGO_BIN_EXE_mapbox"))
        .env("MAPBOX_CLI_NO_TELEMETRY", "1")
        .env_remove("MAPBOX_CLI_TOKEN")
        .env("MAPBOX_INTERNAL_CLI_TOKEN_URL", "http://127.0.0.1:9/")
        .env("MAPBOX_INTERNAL_TOKENS_URL", "http://127.0.0.1:9/")
        .args(["-o", "text", "auth", "login"])
        .env_remove("MAPBOX_ACCESS_TOKEN")
        .env_remove("MAPBOX_CONFIG_DIR")
        .env("HOME", &home)
        .output()
        .expect("run mapbox");

    let text = stderr(&out);
    assert!(
        text.contains("no terminal"),
        "the terminal check has to be the first refusal: {text}"
    );
    assert!(
        !text.contains("is a file"),
        "the credential store was inspected by a run that could not finish: {text}"
    );
    // The setup wrote it as a file; a run that reached `config_dir` would have
    // failed on it, and a run that somehow got past would have replaced it.
    assert!(
        home.join(".mapbox").is_file(),
        "the credential store was touched by a run that could not finish"
    );
    assert!(!out.status.success());
    assert!(
        !stdout(&out).contains("Registering OAuth client"),
        "login reached the network before noticing it had nowhere to save: {}",
        stdout(&out)
    );
}

/// The same obstruction, seen from a command that is not about credentials.
///
/// It stays a warning rather than becoming an error: a job that authenticates
/// through `MAPBOX_ACCESS_TOKEN` works perfectly well despite the file, and
/// killing it over a directory it never needed would be wrong. But it is one
/// line — the full repair instructions on every invocation would bury the
/// output the user actually ran the command for. No network is reached here:
/// the missing path parameter is caught after credentials resolve.
///
/// Unix only, and it is the redirection that does not port rather than the
/// behavior: this case has to leave `MAPBOX_CONFIG_DIR` unset so the default
/// `~/.mapbox` is what gets probed, and on Windows that default comes from
/// `FOLDERID_Profile` — `HOME` is not read, so there is no way to point the
/// default at a directory where a test may plant a file. Unlike the case
/// above, this command does resolve the store, so the redirection has to work
/// for the assertion to mean anything.
#[cfg(unix)]
#[test]
fn a_command_that_is_not_about_credentials_warns_in_one_line() {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("collision-home-warning");
    std::fs::create_dir_all(&home).expect("create sandbox home");
    std::fs::write(home.join(".mapbox"), "pk.a-legacy-token").expect("write the legacy file");

    let out = Command::new(env!("CARGO_BIN_EXE_mapbox"))
        .env("MAPBOX_CLI_NO_TELEMETRY", "1")
        .env_remove("MAPBOX_CLI_TOKEN")
        .env("MAPBOX_INTERNAL_CLI_TOKEN_URL", "http://127.0.0.1:9/")
        .env("MAPBOX_INTERNAL_TOKENS_URL", "http://127.0.0.1:9/")
        .args(["-o", "text", "styles", "list"])
        .env_remove("MAPBOX_ACCESS_TOKEN")
        .env_remove("MAPBOX_USERNAME")
        .env_remove("MAPBOX_CONFIG_DIR")
        .env("HOME", &home)
        .output()
        .expect("run mapbox");

    let warning = stderr(&out)
        .lines()
        .find(|line| line.starts_with("Warning: "))
        .map(str::to_owned)
        .unwrap_or_else(|| panic!("expected a warning, got {:?}", stderr(&out)));

    assert!(
        warning.contains("not a directory"),
        "the diagnosis has to be the directory, not the lock: {warning}"
    );
    assert!(
        !warning.contains("could not lock"),
        "locking is not what failed: {warning}"
    );
    assert!(
        warning.contains("mv "),
        "one line still has room for the fix itself: {warning}"
    );
}

#[test]
fn a_pipe_gets_json_without_being_asked() {
    let out = run(&["--profile", "nope", "styles", "list"]);

    let error = &json(&stderr(&out));
    assert_eq!(error["code"], "missing_path_parameters");
    assert!(!out.status.success());
}

#[test]
fn an_explicit_text_beats_the_pipe() {
    let out = run(&["-o", "text", "--profile", "nope", "styles", "list"]);

    let text = stderr(&out);
    assert!(
        text.starts_with("Error: Missing required path parameters"),
        "expected prose, got {text:?}"
    );
}

/// `MAPBOX_OUTPUT` covers a whole shell or CI job. No `-o` here on purpose:
/// a value typed on the command line outranks the environment, so passing
/// even `-o auto` would be testing clap's precedence rather than the
/// environment being read at all.
#[test]
fn the_environment_sets_the_mode_too() {
    let out = command()
        .args(["--profile", "nope", "styles", "list"])
        .env("MAPBOX_OUTPUT", "text")
        .output()
        .expect("run mapbox");

    assert!(
        stderr(&out).starts_with("Error: "),
        "MAPBOX_OUTPUT=text should have produced prose, got {:?}",
        stderr(&out)
    );
}

/// The other half of that precedence: a typed value beats the environment.
#[test]
fn the_command_line_outranks_the_environment() {
    let out = command()
        .args(["-o", "json", "--profile", "nope", "styles", "list"])
        .env("MAPBOX_OUTPUT", "text")
        .output()
        .expect("run mapbox");

    assert_eq!(json(&stderr(&out))["code"], "missing_path_parameters");
}

/// The whole point of keeping failures off stdout: a caller redirecting it
/// gets an empty file, not half a result it has to sniff.
#[test]
fn a_failure_writes_nothing_to_stdout() {
    for args in [
        &["--profile", "nope", "styles", "list"][..],
        &["accounts", "create-token"][..],
        &["--nonsense"][..],
    ] {
        let out = run(args);
        assert!(!out.status.success(), "{args:?} should have failed");
        assert_eq!(stdout(&out), "", "{args:?} wrote to stdout");
    }
}

#[test]
fn a_usage_error_is_json_on_a_pipe_and_keeps_claps_exit_code() {
    let out = run(&["geocoder", "forward", "--nonsense"]);

    let error = &json(&stderr(&out));
    assert_eq!(error["code"], "usage");
    assert!(
        error["message"]
            .as_str()
            .expect("a message")
            .contains("--nonsense"),
        "the message should name the offending argument: {error}"
    );
    // Clap distinguishes a usage error (2) from a runtime failure (1);
    // flattening them would cost a caller that distinction.
    assert_eq!(out.status.code(), Some(2));
}

/// `-o text` prints clap's suggestion for a misspelled subcommand; `-o json`
/// used to drop it, because `report_parse_result`'s `message` only ever
/// takes clap's first paragraph and the tip is clap's second. That is
/// exactly backwards for a rename with no alias: the caller a `tip:` line
/// would save is a script or an agent, and that is the caller on `-o json`.
#[test]
fn an_unrecognized_subcommand_carries_claps_suggestion_into_json() {
    let out = run(&["geocoder", "forward-geocode"]);

    let error = &json(&stderr(&out));
    assert_eq!(error["code"], "usage");
    assert!(
        error["message"]
            .as_str()
            .expect("a message")
            .contains("forward-geocode"),
        "{error}"
    );
    assert_eq!(
        error["fix"], "a similar subcommand exists: 'forward'",
        "{error}"
    );
}

/// The other thing clap suggests about. A flag is the likelier typo of the
/// two, and nothing pinned that the same path carries it.
#[test]
fn a_misspelled_flag_also_carries_the_suggestion() {
    let out = run(&["styles", "list", "--usernam", "someone"]);

    let error = &json(&stderr(&out));
    assert!(
        error["fix"]
            .as_str()
            .unwrap_or_default()
            .contains("--username"),
        "the fix should name the flag clap suggested: {error}"
    );
}

/// Absent rather than empty, the rule every other optional key in this error
/// follows: clap had no suggestion, and a `fix` saying nothing would invite a
/// consumer to wonder whether one was computed and came out blank.
#[test]
fn a_usage_error_with_no_suggestion_has_no_fix() {
    let out = run(&["styles", "list", "--zzz"]);

    let error = &json(&stderr(&out));
    assert_eq!(error["code"], "usage");
    assert!(
        error.get("fix").is_none(),
        "no suggestion means no fix key: {error}"
    );
}

/// And the `text` path is untouched — clap still prints its own rendering
/// there, tip included. Worth pinning both ways round: the point of carrying
/// the tip into `json` was that `text` already had it, so a change that
/// silently moved it out of `text` would undo the reasoning.
#[test]
fn text_mode_still_prints_claps_own_tip() {
    let out = run(&["styles", "lst", "-o", "text"]);

    let text = stderr(&out);
    assert!(
        text.contains("tip:") && text.contains("'list'"),
        "text mode should still carry clap's tip: {text:?}"
    );
}

/// `-o` written on a line clap rejects still has to be honored — that is
/// the case `requested_in_argv` exists for.
#[test]
fn an_explicit_mode_survives_a_line_clap_could_not_parse() {
    let out = run(&["-o", "text", "geocoder", "forward", "--nonsense"]);

    let text = stderr(&out);
    assert!(
        text.starts_with("error:") && !text.starts_with('{'),
        "expected clap's own rendering, got {text:?}"
    );
}

/// Help is an error to clap but not a failure, and nobody wants their help
/// text as a JSON string.
#[test]
fn help_is_never_wrapped() {
    let out = run(&["--help"]);

    assert!(out.status.success());
    let text = stdout(&out);
    assert!(!text.starts_with('{'), "help was wrapped: {text:?}");
    assert!(text.contains("--output"), "--output should be documented");
}

/// Top-level help is where an agent that only installed the CLI looks for
/// the rest of Mapbox's agent tooling, so it must list each link — on stdout,
/// with the help — and subcommand help must not repeat them.
#[test]
fn top_level_help_links_to_mapbox_resources() {
    const LINKS: &[&str] = &[
        "https://docs.mapbox.com/cli/",
        "https://cli.mapbox.com/agent-setup/prompt.md",
        "https://github.com/mapbox/mapbox-agent-skills",
        "https://github.com/mapbox/mcp-server",
        "https://docs.mapbox.com/api/overview/",
    ];

    for args in [&["--help"][..], &["-h"][..], &["help"][..]] {
        let out = run(args);
        assert!(out.status.success(), "{args:?} exited non-zero");
        let text = stdout(&out);
        // The heading carries clap's header style, which must not leak
        // into a pipe as raw escape codes.
        assert!(
            !text.contains('\x1b'),
            "{args:?} has escape codes: {text:?}"
        );
        for link in LINKS {
            assert!(text.contains(link), "{args:?} is missing {link}: {text}");
        }
    }

    for args in [&["styles", "--help"][..], &["help", "styles"][..]] {
        let text = stdout(&run(args));
        assert!(
            !text.contains("Learn more:"),
            "{args:?} should not carry the top-level links: {text}"
        );
    }
}

/// Help used to run each option onto one line however long, so an 80-column
/// terminal folded descriptions back to column 0. clap now wraps to the
/// terminal, or to 100 columns when there is none, as here.
#[test]
fn help_lines_fit_the_wrap_width() {
    let text = stdout(&run(&["--help"]));
    for line in text.lines() {
        assert!(
            line.chars().count() <= 100,
            "line over 100 columns: {line:?}"
        );
    }
}

/// An env-backed option names its variable and nothing more: an unset one
/// used to read `[env: MAPBOX_USERNAME=]`, and a set one printed its value.
#[test]
fn help_names_env_variables_without_their_values() {
    let out = command()
        .env("MAPBOX_USERNAME", "someone-in-particular")
        .arg("--help")
        .output()
        .expect("run mapbox");
    let text = stdout(&out);

    assert!(text.contains("[env: MAPBOX_USERNAME]"), "{text}");
    assert!(!text.contains("someone-in-particular"), "{text}");
    assert!(!text.contains("=]"), "an env note still shows `=`: {text}");
}

const AGENT_HINT: &str = "Agents: `mapbox commands search";

/// An agent reading top-level help is pointed at `commands search` and
/// `--schema` rather than left to chain `--help` calls. Only there:
/// subcommand help stays as it was.
#[test]
fn an_agent_is_pointed_at_search_and_the_schema() {
    let out = command()
        .env("CLAUDECODE", "1")
        .arg("--help")
        .output()
        .expect("run mapbox");
    assert!(out.status.success());
    assert!(stdout(&out).contains(AGENT_HINT), "{}", stdout(&out));
    assert!(
        stdout(&out).contains("`mapbox --schema`"),
        "{}",
        stdout(&out)
    );

    let sub = command()
        .env("CLAUDECODE", "1")
        .args(["styles", "--help"])
        .output()
        .expect("run mapbox");
    assert!(!stdout(&sub).contains(AGENT_HINT), "{}", stdout(&sub));
}

/// A person gets the help they always did. The environment is cleared rather
/// than having agent variables removed one by one: the suite itself often
/// runs under an agent, and `agent_detect` knows more variables than this
/// file should have to list.
#[test]
fn without_an_agent_the_help_has_no_hint() {
    let home = sandbox_home();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mapbox"));
    // Telemetry is not under test here, and would post to Mapbox. Set after
    // `env_clear`, which would otherwise clear it too.
    cmd.env_clear()
        .env("MAPBOX_CLI_NO_TELEMETRY", "1")
        .env("MAPBOX_INTERNAL_CLI_TOKEN_URL", "http://127.0.0.1:9/")
        .env("MAPBOX_INTERNAL_TOKENS_URL", "http://127.0.0.1:9/")
        .env("HOME", &home)
        .env("MAPBOX_CONFIG_DIR", home.join(".mapbox"));
    // Windows processes expect this one; nothing reads it as an agent.
    if let Some(root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root);
    }
    let out = cmd.arg("--help").output().expect("run mapbox");

    assert!(out.status.success());
    assert!(!stdout(&out).contains(AGENT_HINT), "{}", stdout(&out));
}

/// Top-level help lists commands under named groups rather than clap's one
/// "Commands:" list, and the global options under their own headings. The
/// table behind the groups is checked against the command tree in
/// `src/help_layout.rs`; this checks what a reader actually sees.
#[test]
fn top_level_help_groups_commands_and_options() {
    let text = stdout(&run(&["--help"]));

    let headings = [
        "Maps and data:",
        "Search:",
        "Navigation:",
        "Account:",
        "Coding agents:",
        "CLI:",
        "Authentication:",
        "Output:",
        "Behavior:",
        "Learn more:",
    ];
    let mut last = 0;
    for heading in headings {
        let at = text
            .find(&format!("\n{heading}\n"))
            .unwrap_or_else(|| panic!("no {heading:?} heading: {text}"));
        assert!(at > last, "{heading:?} is out of order: {text}");
        last = at;
    }
    assert!(
        !text.contains("\nCommands:\n"),
        "clap's flat list is back: {text}"
    );
    assert!(
        !text.contains("Other:"),
        "a command fell through to Other: {text}"
    );
    assert!(
        text.lines().any(|line| line.starts_with("  accounts ")
            && line.ends_with(" List access tokens and their scopes")),
        "an API command should describe what it does, not its spec title: {text}"
    );
    // The commands that install the linked skills and MCP server are listed
    // with the rest, which is why the links themselves don't repeat them.
    for command in ["agent-skills", "mcp"] {
        assert!(
            text.lines()
                .any(|line| line.starts_with(&format!("  {command} "))),
            "`{command}` is not listed: {text}"
        );
    }
}

/// Command sections share one description column and option sections
/// another, wrapped lines continue on their column, and nothing passes the
/// terminal's width — the page is rendered here rather than by clap, so none
/// of that comes for free.
#[test]
fn top_level_help_aligns_and_wraps_to_the_terminal() {
    const OPTION_SECTIONS: &[&str] = &["Authentication:", "Output:", "Behavior:"];

    let out = command()
        .env("COLUMNS", "80")
        .env_remove("CLAUDECODE")
        .arg("--help")
        .output()
        .expect("run mapbox");
    let text = stdout(&out);
    let page = &text[text.find("Usage:").expect("a usage line")..];

    // Where a row's description starts: past its name and the gap after it.
    let column = |line: &str| {
        let indent = line.len() - line.trim_start().len();
        let gap = indent + line.trim_start().find("  ")?;
        Some(gap + line[gap..].len() - line[gap..].trim_start().len())
    };
    let row_column = |prefix: &str| {
        page.lines()
            .find(|line| line.starts_with(prefix))
            .and_then(column)
            .unwrap_or_else(|| panic!("no {prefix:?} row: {page}"))
    };
    let names = row_column("  styles ");
    let options = row_column("  -t, --token ");
    assert!(
        names < options,
        "commands should not wait on the longest option"
    );

    let mut expected = names;
    for line in page.lines() {
        assert!(line.chars().count() <= 80, "over 80 columns: {line:?}");
        if !line.starts_with(' ') && line.ends_with(':') {
            expected = if OPTION_SECTIONS.contains(&line) {
                options
            } else {
                names
            };
        } else if line.starts_with("  ") && !line.trim().is_empty() {
            // A wrapped line starts on the column; a row reaches it after
            // its name.
            let indent = line.len() - line.trim_start().len();
            let at = if indent == expected {
                Some(indent)
            } else {
                column(line)
            };
            assert_eq!(at, Some(expected), "off its section's column: {line:?}");
        }
    }
    assert!(
        !page.contains('`'),
        "code spans should show without backticks: {page}"
    );
}

/// clap's long layout — every description on a line of its own, a blank
/// line between options, notes as paragraphs — made a subcommand's `--help`
/// mostly white space, and the eleven global options repeated on every page
/// outweighed the command's own. Now: the compact layout, the command's long
/// description at the top, and one line standing in for the global options,
/// whichever way help is asked for.
#[test]
fn subcommand_help_is_compact_and_about_the_command() {
    for args in [
        &["tilesets", "query", "--help"][..],
        &["help", "tilesets", "query"][..],
    ] {
        let out = run(args);
        assert!(out.status.success(), "{args:?} failed");
        let text = stdout(&out);

        assert!(
            text.starts_with("Query one or more tilesets at a coordinate"),
            "{args:?} lost its long description: {text}"
        );
        // The option's row is its line plus the lines its description wraps
        // onto. The long layout put the notes after a blank line instead.
        let mut lines = text.lines().skip_while(|line| !line.contains("--geometry"));
        let first = lines.next().unwrap_or_default();
        let row: Vec<&str> =
            std::iter::once(first)
                .chain(lines.take_while(|line| {
                    !line.trim().is_empty() && !line.trim_start().starts_with('-')
                }))
                .collect();
        assert!(
            row.join(" ").contains("[possible values:"),
            "{args:?} should keep notes in the option's row: {text}"
        );
        assert!(
            !text.contains("--token <TOKEN>") && !text.contains("Authentication:"),
            "{args:?} spells out the global options again: {text}"
        );
        assert!(
            text.contains("Run mapbox --help for the global options"),
            "{args:?} should still point at the global options: {text}"
        );
        assert!(!text.contains('`'), "{args:?} shows backticks: {text}");
    }
}

/// Hidden from a subcommand's help, a global option still parses there and
/// is still offered for a typo; and the top-level usage line still says the
/// command takes options.
#[test]
fn hidden_global_options_still_work_and_are_suggested() {
    let typo = run(&["-o", "text", "styles", "list", "--outptu", "json"]);
    assert!(
        stderr(&typo).contains("a similar argument exists: '--output'"),
        "{}",
        stderr(&typo)
    );

    let dry = run(&[
        "styles",
        "delete",
        "some-style",
        "--username",
        "someone",
        "--dry-run",
    ]);
    assert!(
        !stderr(&dry).contains("unexpected argument"),
        "a global option was refused on a subcommand: {}",
        stderr(&dry)
    );

    let help = stdout(&run(&["--help"]));
    assert!(help.contains("Usage: mapbox [OPTIONS] <COMMAND>"), "{help}");
}

/// The compact help is made on the copy of the tree that parses; `--schema`
/// still publishes the spec's own text, markup included.
#[test]
fn the_schema_keeps_the_text_help_simplifies() {
    let out = run(&["tilesets", "query", "--schema"]);
    assert!(out.status.success());
    assert!(
        stdout(&out).contains("`{owner}.{tileset}`"),
        "--schema should keep the spec's wording: {}",
        stdout(&out)
    );
}

/// Color follows the order `cf` uses: `NO_COLOR` wins, then `FORCE_COLOR`
/// (`0` meaning off), then whether the stream is a terminal — which here it
/// never is. The palette's 24-bit colors appear only where the terminal is
/// known to render them; elsewhere styling is bold alone.
#[test]
fn color_follows_no_color_then_force_color() {
    let help = |vars: &[(&str, &str)]| {
        let mut cmd = command();
        for var in [
            "NO_COLOR",
            "FORCE_COLOR",
            "COLORTERM",
            "TERM_PROGRAM",
            "WT_SESSION",
            "TERM",
        ] {
            cmd.env_remove(var);
        }
        cmd.envs(vars.iter().copied());
        stdout(&cmd.arg("--help").output().expect("run mapbox"))
    };
    const MUTED: &str = "\x1b[38;2;127;127;127m";

    assert!(!help(&[]).contains('\x1b'), "a pipe gets plain text");

    let forced = help(&[("FORCE_COLOR", "1")]);
    assert!(
        forced.contains("\x1b[1m"),
        "FORCE_COLOR should style a pipe: {forced:?}"
    );
    assert!(
        !forced.contains("\x1b[38;2;"),
        "no 24-bit color where the terminal is not known to render it: {forced:?}"
    );

    // Notes are the one color help uses; headings take the theme's own.
    let truecolor = help(&[("FORCE_COLOR", "1"), ("COLORTERM", "truecolor")]);
    assert!(truecolor.contains(MUTED), "{truecolor:?}");

    let both = help(&[("FORCE_COLOR", "1"), ("NO_COLOR", "1")]);
    assert!(!both.contains('\x1b'), "NO_COLOR wins: {both:?}");
    assert!(!help(&[("FORCE_COLOR", "0")]).contains('\x1b'));
}

/// `--no-color` does what `NO_COLOR` does, wherever it is on the line, and
/// wins over `FORCE_COLOR` — including in help, which clap renders before
/// the matches that would say so exist.
#[test]
fn the_no_color_flag_turns_color_off() {
    let run_with = |args: &[&str]| {
        command()
            .env("FORCE_COLOR", "1")
            .env("COLORTERM", "truecolor")
            .env_remove("NO_COLOR")
            .args(args)
            .output()
            .expect("run mapbox")
    };

    for args in [
        &["--no-color", "--help"][..],
        &["tilesets", "query", "--help", "--no-color"],
    ] {
        let text = stdout(&run_with(args));
        assert!(!text.contains('\x1b'), "{args:?} kept color: {text:?}");
    }

    let typo = run_with(&["-o", "text", "--no-color", "--versiomn"]);
    assert!(!stderr(&typo).contains('\x1b'), "{:?}", stderr(&typo));

    let parsed = run_with(&[
        "--no-color",
        "styles",
        "delete",
        "some-style",
        "--username",
        "someone",
        "--dry-run",
    ]);
    assert!(
        !stderr(&parsed).contains("unexpected argument"),
        "{}",
        stderr(&parsed)
    );
}

/// Forced color is for a person reading a pipe through a pager; a JSON error
/// is for a program, and must not carry escapes inside its strings.
#[test]
fn forced_color_never_reaches_json() {
    let out = command()
        .env("FORCE_COLOR", "1")
        .env("COLORTERM", "truecolor")
        .args(["-o", "json", "--versiomn"])
        .output()
        .expect("run mapbox");
    let err = stderr(&out);
    assert!(!err.contains('\x1b'), "{err:?}");
    assert_eq!(json(&err)["code"], "usage");
}

/// An operation that can never succeed is not in the command surface, so it
/// answers exactly as a mistyped name does — same code, same shape, same
/// exit. Anything else would tell a caller which scopes exist while still
/// refusing to do the work.
#[test]
fn a_disabled_operation_is_indistinguishable_from_a_typo() {
    let disabled = run(&["accounts", "create-token"]);
    let typo = run(&["accounts", "create-tokn"]);

    assert_eq!(disabled.status.code(), typo.status.code());

    let d = json(&stderr(&disabled)).clone();
    let t = json(&stderr(&typo)).clone();
    assert_eq!(d["code"], "usage");
    assert_eq!(d["code"], t["code"]);
    // The names differ; nothing else may.
    assert_eq!(
        d.as_object().map(|o| o.len()),
        t.as_object().map(|o| o.len())
    );
    assert!(
        !stderr(&disabled).to_lowercase().contains("scope"),
        "the reply named a scope: {}",
        stderr(&disabled)
    );
}

#[test]
fn a_result_goes_to_stdout_in_both_shapes() {
    let piped = run(&[&UNUSED_PROFILE[..], &["auth", "logout"][..]].concat());
    assert!(piped.status.success());
    assert_eq!(json(&stdout(&piped))["logged_out"], false);
    assert_eq!(stderr(&piped), "", "a result should not touch stderr");

    let prose = run(&[&UNUSED_PROFILE[..], &["-o", "text", "auth", "logout"][..]].concat());
    assert!(prose.status.success());
    assert_eq!(stdout(&prose).trim(), "Not currently logged in.");
}

/// One JSON document per invocation, so a consumer can read a line and parse
/// it without accumulating.
#[test]
fn json_mode_emits_exactly_one_line() {
    let out = run(&[&UNUSED_PROFILE[..], &["-o", "json", "auth", "logout"][..]].concat());

    assert_eq!(stdout(&out).lines().count(), 1, "{:?}", stdout(&out));
}

/// The same promise, across the whole surface rather than one command.
///
/// `-o json` promises that everything on stdout is JSON. It does not promise
/// how many documents: a command that streams will emit one per line, and
/// that is a property of the command rather than of the flag. What must not
/// move is the other side of that: **a command that does not stream emits
/// exactly one document, before the first streaming command lands and after
/// it.**
///
/// Piped — which every test process is — `json` is compact, so "one document"
/// and "one line" are the same assertion, and it is exactly the property that
/// separates one document from JSON Lines. Checking the line count is
/// therefore stronger than parsing: `serde_json` would accept a pretty
/// document spread over forty lines, and a caller reading a line at a time
/// would not.
///
/// Every command here is one the suite can run with no network and no token.
/// That is most of what can be checked without a live account, and the
/// commands that are missing — the API operations — all leave through the
/// same `output::emit`.
#[test]
fn every_json_result_is_one_document() {
    let skills = sandbox_home().join("skills-out");
    let dir = skills.display().to_string();

    // (what it is, the arguments after `-o json`)
    let cases: [(&str, Vec<&str>); 7] = [
        ("a result", vec!["auth", "logout"]),
        (
            "a report",
            vec!["--token", TOKEN_FOR_SOMEONE, "auth", "whoami"],
        ),
        ("the whole schema", vec!["--schema"]),
        ("one command's schema", vec!["styles", "get", "--schema"]),
        (
            "a dry-run plan",
            vec![
                "--token",
                TOKEN_FOR_SOMEONE,
                "--username",
                "someone",
                "styles",
                "delete",
                "an-id",
                "--dry-run",
            ],
        ),
        (
            "a file listing",
            vec![
                "generate-skills",
                "--dry-run",
                "--service",
                "geocoder",
                "--dir",
                &dir,
            ],
        ),
        ("a local plan", vec!["uninstall", "--dry-run"]),
    ];

    for (what, args) in cases {
        let out = run(&[&UNUSED_PROFILE[..], &["-o", "json"][..], &args[..]].concat());
        let printed = stdout(&out);
        assert!(
            out.status.success(),
            "{what} ({args:?}) failed: {}",
            stderr(&out)
        );
        assert_eq!(
            printed.lines().count(),
            1,
            "{what} ({args:?}) put {} lines on stdout, and a caller reading one \
             line and parsing it would get a fragment:\n{printed}",
            printed.lines().count()
        );
        // And it really is JSON, not one long line of something else.
        let _ = json(&printed);
    }
}

/// A failure is one document too, on stderr, for the same reason: a caller
/// branching on `code` reads a line and parses it.
#[test]
fn a_json_failure_is_one_document_too() {
    let out = run(&["-o", "json", "styles"]);

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "", "a failure wrote to stdout");
    let printed = stderr(&out);
    assert_eq!(
        printed.lines().count(),
        1,
        "the error envelope spans several lines:\n{printed}"
    );
    assert_eq!(json(&printed)["code"], "missing_subcommand");
}

/// A missing subcommand used to parse cleanly once any global was present,
/// so `mapbox -o json` — the exact line the contract tells an agent to use —
/// exited 0 with nothing on either stream.
#[test]
fn a_command_with_no_subcommand_fails_loudly() {
    for args in [&["-o", "json"][..], &["styles", "-o", "json"][..]] {
        let out = run(args);
        assert!(!out.status.success(), "{args:?} exited 0");
        assert_eq!(stdout(&out), "", "{args:?} wrote to stdout");
        assert_eq!(
            json(&stderr(&out))["code"],
            "missing_subcommand",
            "{args:?}"
        );
    }
}

/// Text mode used to fall through to clap's raw rendering for a missing
/// subcommand — the error paragraph, then a repeated usage line and a
/// `--help` hint that says nothing the message above it didn't. It should get
/// the same one-line message and `--help` suggestion `json` already does.
#[test]
fn a_missing_subcommand_gets_a_short_message_in_text_mode_too() {
    for args in [&["-o", "text"][..], &["styles", "-o", "text"][..]] {
        let out = run(args);
        assert!(!out.status.success(), "{args:?} exited 0");
        assert_eq!(stdout(&out), "", "{args:?} wrote to stdout");

        let text = stderr(&out);
        assert!(
            text.starts_with("Error: "),
            "{args:?} should get the short message, not clap's dump: {text:?}"
        );
        assert!(
            !text.contains("Usage:"),
            "{args:?} should not repeat clap's usage line: {text:?}"
        );
        assert!(
            text.contains("Next: mapbox"),
            "{args:?} should suggest --help: {text:?}"
        );
    }
}

/// A bare `mapbox styles` used to render clap's *whole help text* as the
/// error, whose first line is the service's own about — so the error
/// "message" once read as "Mapbox Styles API". It also used to depend on
/// whether `MAPBOX_TOKEN`/`MAPBOX_ACCESS_TOKEN` happened to be set: clap
/// counts an env-populated global arg as "present", so the exact same
/// command line showed full help with no token in the environment and this
/// error with one set. Neither variant is a result to report as one: it
/// should always be the same `missing_subcommand` error, regardless of the
/// environment.
#[test]
fn a_bare_service_always_errors_regardless_of_the_token_environment() {
    for token_env in [None, Some("x")] {
        let mut cmd = command();
        cmd.args(["styles", "-o", "json"]);
        if let Some(token) = token_env {
            // The var `--token` actually binds to (`command()` clears it by
            // default, so it must be set back here to exercise this case).
            cmd.env("MAPBOX_ACCESS_TOKEN", token);
        }
        let out = cmd.output().expect("run mapbox");

        assert!(!out.status.success(), "{token_env:?} exited 0");
        assert_eq!(stdout(&out), "", "{token_env:?} wrote to stdout");
        assert_eq!(
            json(&stderr(&out))["code"],
            "missing_subcommand",
            "{token_env:?}"
        );
    }
}

/// `export MAPBOX_OUTPUT=` is a common way to clear a variable. Under clap's
/// `.env()` it failed every command, including the ones needed to recover.
#[test]
fn an_unusable_environment_value_does_not_brick_the_cli() {
    for value in ["", "  ", "bogus"] {
        let out = command()
            .args(["--profile", "nope", "styles", "list"])
            .env("MAPBOX_OUTPUT", value)
            .output()
            .expect("run mapbox");

        // Still the command's own failure, not a usage error about --output.
        assert_eq!(
            json(stderr(&out).lines().last().unwrap_or_default())["code"],
            "missing_path_parameters",
            "MAPBOX_OUTPUT={value:?}"
        );
    }
}

/// Clap puts "the following required arguments were not provided:" on one
/// line and the arguments themselves on the lines after it. A message taken
/// from the first line alone names none of them.
#[test]
fn a_missing_argument_error_names_the_arguments() {
    let out = run(&["static", "get-image", "mapbox", "streets-v12"]);

    let message = json(&stderr(&out))["message"]
        .as_str()
        .expect("a message")
        .to_string();

    assert!(message.contains("<lon>"), "{message}");
    assert!(message.contains("<height>"), "{message}");
}

/// A parameter's help is its whole description: the sentences after the
/// first are where a spec lists the values and what else the parameter
/// needs. Whitespace is folded, since clap wraps the text at its own width.
#[test]
fn help_shows_a_parameter_s_whole_description() {
    let help = |args: &[&str]| {
        let out = run(args);
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
        stdout(&out)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };

    let matrix = help(&["matrix", "--help"]);
    assert!(
        matrix.contains("Options are duration (the default) and distance"),
        "{matrix}"
    );
    let directions = help(&["directions", "--help"]);
    assert!(
        directions.contains("Requires overview=full"),
        "{directions}"
    );
    let feedback = help(&["feedback", "create", "--help"]);
    assert!(
        feedback.contains("Required, here or in --data"),
        "{feedback}"
    );
}

/// A spec's description stops at its reference material, keeps a list its
/// opening introduces, and ends with the page that has the rest.
#[test]
fn help_keeps_a_spec_description_s_opening_prose() {
    let forward = stdout(&run(&["geocoder", "forward", "--help"]));
    assert!(!forward.contains("Structured Input"), "{forward}");
    assert!(
        forward.contains("Docs: https://docs.mapbox.com/api/search/geocoding-v6/"),
        "{forward}"
    );

    let accounts = stdout(&run(&["accounts", "--help"]));
    assert!(accounts.contains("- Temporary tokens (tk)"), "{accounts}");
}

/// Only the executor reads `--id`, so any other command refuses it rather
/// than printing everything as if it had matched.
#[test]
fn id_is_refused_where_nothing_reads_it() {
    for args in [
        &["-o", "json", "history", "show", "--id", "nope"][..],
        &["-o", "json", "config", "list", "--id", "nope"],
        &[
            "-o",
            "json",
            "db",
            "datasources",
            "upload",
            "ds",
            "data.geojson",
            "--id",
            "nope",
        ],
        &[
            "-o",
            "json",
            "db",
            "datasources",
            "validate-geojson",
            "--id",
            "nope",
        ],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
        assert!(stdout(&out).is_empty(), "{args:?}: {}", stdout(&out));
        assert_eq!(json(&stderr(&out))["code"], "usage", "{args:?}");
    }
}

/// The URL a command would request, read off `--debug`. The proxy is a dead
/// port, so nothing reaches Mapbox.
fn debug_url(args: &[&str]) -> String {
    let out = command()
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env_remove("https_proxy")
        .env_remove("ALL_PROXY")
        .env_remove("all_proxy")
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .args(["--debug", "--token", "pk.test", "-u", "mapbox"])
        .args(args)
        .output()
        .expect("run mapbox");
    let err = stderr(&out);
    err.lines()
        .find_map(|line| line.strip_prefix("[debug] GET "))
        .unwrap_or_else(|| panic!("no request in {err}"))
        .to_string()
}

const STATIC_IMAGE: &[&str] = &[
    "static",
    "get-image",
    "streets-v12",
    "",
    "24.94",
    "60.17",
    "12",
    "0",
    "0",
    "600",
    "400",
];

/// A spec-optional positional at the end of the line can be left off, and
/// goes out the way `""` would: no placeholder and no stray separator.
#[test]
fn a_trailing_optional_positional_can_be_left_off() {
    let url = debug_url(STATIC_IMAGE);
    assert!(url.contains("/static/24.94,60.17,12,0,0/600x400?"), "{url}");
}

/// `attribution` and `logo` default to true at the API, so a flag that could
/// only send `true` could never take them off the image.
#[test]
fn a_boolean_flag_sends_false_when_told_to() {
    let url = debug_url(&[STATIC_IMAGE, &["--attribution=false", "--logo"]].concat());
    assert!(url.contains("attribution=false"), "{url}");
    assert!(url.contains("logo=true"), "{url}");
}

/// With the `=` required, `false` after a space is not the flag's value, so
/// the optional value cannot swallow the next positional either.
#[test]
fn a_boolean_flag_value_needs_the_equals_sign() {
    let out = command()
        .args(["geocoder", "forward", "--q", "x", "--autocomplete", "false"])
        .output()
        .expect("run mapbox");
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
}

/// One value per coordinate: a single switch is a 422 at the API.
#[test]
fn directions_snapping_takes_a_list_per_coordinate() {
    let url = debug_url(&[
        "directions",
        "mapbox/driving-traffic",
        "24.94,60.17;24.95,60.18",
        "--snapping-include-closures",
        "true;true",
    ]);
    assert!(
        url.contains("snapping_include_closures=true%3Btrue"),
        "{url}"
    );
}

/// A live 401, carrying the advice a caller acts on: what to do, a command
/// to run, and both pages that bear on it — as fields, not buried in the
/// message, so nothing has to parse prose to use them.
///
/// The token here is typed with `--token`, which is the case the advice used
/// to get wrong: it read the environment rather than the resolved source,
/// blamed `MAPBOX_ACCESS_TOKEN` for a failure that flag caused, and answered
/// with `--use-login` — which re-sends the same typed token and produces
/// this identical error again. So what this pins is not just that a fix
/// exists but that it names the thing that actually failed.
///
/// This is the one test here that reaches the network: only the API can
/// produce a real 401, and `remedy`'s own tests cover the table it comes
/// from.
#[test]
fn an_unauthorized_response_carries_advice_a_caller_can_act_on() {
    let out = run(&[
        "--profile",
        "nope",
        "--token",
        "pk.bogus",
        "geocoder",
        "forward",
        "--q",
        "Helsinki",
    ]);

    let error = &json(&stderr(&out));
    assert_eq!(error["code"], "http_401");

    let fix = error["fix"].as_str().expect("a 401 should carry a fix");
    assert!(fix.contains("--token"), "{fix}");
    assert!(
        !fix.contains("--use-login"),
        "`--use-login` re-sends a typed token: following this would loop: {fix}"
    );

    // `whoami`, not `login`: a login cannot outrank the flag that failed, so
    // the only useful command is the one that says which token wins.
    assert_eq!(
        error["next_actions"]
            .as_array()
            .expect("a 401 should carry a command to run")
            .iter()
            .filter_map(|action| action.as_str())
            .collect::<Vec<_>>(),
        ["mapbox auth whoami"]
    );

    // The service's page and the tokens page: the failure is about the
    // credential, but the caller is still trying to geocode.
    let docs = error["docs"].as_array().expect("a 401 should carry pages");
    assert_eq!(
        docs.iter()
            .filter_map(|url| url.as_str())
            .collect::<Vec<_>>(),
        [
            "https://docs.mapbox.com/api/search/geocoding-v6/",
            "https://docs.mapbox.com/api/accounts/tokens/"
        ]
    );
}

/// The error contract end to end, in both renderings, without a network:
/// what went wrong, what to do about it, a command to run, and where it is
/// documented.
#[test]
fn a_failure_carries_a_fix_a_command_and_a_page() {
    let out = command()
        .args(UNUSED_PROFILE)
        .args(["auth", "whoami"])
        .output()
        .expect("run mapbox");

    let error = &json(&stderr(&out));
    assert_eq!(error["code"], "not_authenticated");
    assert!(error["fix"]
        .as_str()
        .expect("a fix")
        .contains("mapbox auth login"));
    assert_eq!(
        error["next_actions"]
            .as_array()
            .expect("a command to run")
            .iter()
            .filter_map(|action| action.as_str())
            .collect::<Vec<_>>(),
        ["mapbox auth login"]
    );
    assert_eq!(
        error["docs"]
            .as_array()
            .expect("a page")
            .iter()
            .filter_map(|url| url.as_str())
            .collect::<Vec<_>>(),
        ["https://docs.mapbox.com/api/accounts/tokens/"]
    );

    // The same three, labeled, for the person at a terminal.
    let text = command()
        .args(UNUSED_PROFILE)
        .args(["-o", "text", "auth", "whoami"])
        .output()
        .expect("run mapbox");
    let rendered = stderr(&text);
    assert!(rendered.contains("Fix: "), "{rendered}");
    assert!(rendered.contains("Next: mapbox auth login"), "{rendered}");
    assert!(
        rendered.contains("Docs: https://docs.mapbox.com/api/accounts/tokens/"),
        "{rendered}"
    );
}

/// A command that stopped short offers the help for the level that was
/// typed, not for the CLI as a whole — that is the level with something left
/// to show. The two argument shapes are the ones `missing_subcommand`
/// actually arrives from; see `a_command_with_no_subcommand_fails_loudly`.
#[test]
fn a_command_with_no_operation_offers_its_own_help() {
    // Clap names the program as it was invoked, and the suggestion follows
    // it: `mapbox.exe` on Windows. Writing `mapbox` here is what made this
    // test the one that caught that.
    let program = PathBuf::from(env!("CARGO_BIN_EXE_mapbox"))
        .file_name()
        .expect("the test binary has a name")
        .to_string_lossy()
        .into_owned();

    for (args, expected) in [
        (&["-o", "json"][..], format!("{program} --help")),
        (
            &["styles", "-o", "json"][..],
            format!("{program} styles --help"),
        ),
    ] {
        let out = run(args);
        let error = &json(&stderr(&out));

        assert_eq!(error["code"], "missing_subcommand", "{args:?}");
        assert_eq!(
            error["next_actions"]
                .as_array()
                .unwrap_or_else(|| panic!("{args:?} offered no command to run: {error}"))
                .iter()
                .filter_map(|action| action.as_str())
                .collect::<Vec<_>>(),
            [expected.as_str()],
            "{args:?}"
        );
    }
}

/// Nothing invented where there is nothing to say. A misspelled flag has no
/// command that answers it, and the fields are absent rather than empty: an
/// empty list invites a consumer to wonder whether it was computed.
#[test]
fn a_failure_with_no_advice_carries_no_empty_fields() {
    let out = run(&["styles", "list", "--nonsense"]);
    let error = &json(&stderr(&out));

    assert_eq!(error["code"], "usage");
    assert!(error.get("fix").is_none(), "{error}");
    assert!(error.get("next_actions").is_none(), "{error}");
    assert!(error.get("docs").is_none(), "{error}");
}

/// A Mapbox token whose payload decodes to an account and nothing else. The
/// signature is not one — nothing here checks it, and `--verify` is the only
/// thing that would, which is why no test in this file passes that flag.
const TOKEN_FOR_SOMEONE: &str = "pk.eyJ1Ijoic29tZW9uZSJ9.signature";

/// The wiring `auth`'s own unit tests cannot reach: the subcommand, its
/// alias, and the exit code.
///
/// The exit code is the part that only a real process can prove.
/// `mapbox auth whoami && ...` is the contract, and a status command that
/// exits 0 with nothing to report breaks it silently.
#[test]
fn whoami_reports_its_source_and_fails_when_there_is_nothing_to_report() {
    let bare = run(&[UNUSED_PROFILE[0], UNUSED_PROFILE[1], "auth", "whoami"]);
    assert!(!bare.status.success(), "nothing to report is a failure");
    assert_eq!(stdout(&bare), "", "a failure writes nothing to stdout");
    assert_eq!(json(&stderr(&bare))["code"], "not_authenticated");

    // The alias has to be the same command, not a second one that drifts.
    let aliased = run(&[UNUSED_PROFILE[0], UNUSED_PROFILE[1], "auth", "status"]);
    assert_eq!(json(&stderr(&aliased))["code"], "not_authenticated");

    // A token in the environment and no login is what a CI job looks like,
    // and naming that source is the whole reason this command exists.
    let out = command()
        .args(UNUSED_PROFILE)
        .args(["auth", "whoami"])
        .env("MAPBOX_ACCESS_TOKEN", TOKEN_FOR_SOMEONE)
        .output()
        .expect("run mapbox");
    assert!(out.status.success(), "{}", stderr(&out));

    let reported = json(&stdout(&out));
    assert_eq!(reported["account"], "someone");
    assert_eq!(reported["source"], "environment");
    assert_eq!(reported["env_var"], "MAPBOX_ACCESS_TOKEN");
    assert_eq!(reported["usage"], "pk");
    assert_eq!(
        reported["verified"],
        serde_json::Value::Null,
        "null is the shape of a check nobody asked for — and nothing here \
         reaches the network"
    );

    // `--token` outranks that environment, and the report has to say so
    // rather than reporting whichever it happened to read.
    let typed = command()
        .args(UNUSED_PROFILE)
        .args(["--token", TOKEN_FOR_SOMEONE, "auth", "whoami"])
        .env("MAPBOX_ACCESS_TOKEN", "pk.something-else.signature")
        .output()
        .expect("run mapbox");
    assert_eq!(json(&stdout(&typed))["source"], "flag");
}

/// Color and the banner are for a terminal, and a test process has none: with
/// `-o text` forcing the human rendering into a pipe, neither stream may carry
/// an escape or the banner. `NO_COLOR` is cleared and `TERM` set so that
/// nothing but the missing terminal is what keeps them out.
#[test]
fn text_into_a_pipe_carries_no_color_and_no_banner() {
    let runs: [&[&str]; 3] = [
        &["-o", "text", "auth", "whoami"],
        &["-o", "text", "doctor"],
        &["-o", "text", "config", "list"],
    ];
    for args in runs {
        let out = command()
            .args(UNUSED_PROFILE)
            .args(args)
            .env("MAPBOX_ACCESS_TOKEN", TOKEN_FOR_SOMEONE)
            .env_remove("NO_COLOR")
            .env_remove("MAPBOX_QUIET")
            .env("TERM", "xterm-256color")
            .output()
            .expect("run mapbox");
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
        for (stream, text) in [("stdout", stdout(&out)), ("stderr", stderr(&out))] {
            assert!(!text.contains('\x1b'), "{args:?} {stream}: {text:?}");
            assert!(!text.contains("mapbox · v"), "{args:?} {stream}: {text:?}");
        }
    }
}

/// `commands search` answers on stdout under `json`: the matches as
/// `[{command, summary, score}]`, best first. A match leaves stderr empty;
/// no match adds a hint there (below).
#[test]
fn commands_search_prints_its_matches_as_json() {
    let out = run(&["-o", "json", "commands", "search", "upload", "a", "font"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stderr(&out), "");
    let matches = json(&stdout(&out));
    let matches = matches.as_array().expect("an array");
    assert_eq!(matches[0]["command"], "mapbox fonts upload");
    assert!(matches.len() <= 5, "{matches:?}");
    for entry in matches {
        let keys: Vec<&String> = entry.as_object().expect("an object").keys().collect();
        assert_eq!(keys, ["command", "score", "summary"], "{entry}");
    }
    let scores: Vec<f64> = matches
        .iter()
        .map(|entry| entry["score"].as_f64().expect("a number"))
        .collect();
    assert_eq!(scores[0], 1.0, "{scores:?}");
    assert!(
        scores.windows(2).all(|pair| pair[0] >= pair[1]) && scores.iter().all(|s| *s > 0.0),
        "{scores:?}"
    );
}

/// An empty query is most likely a script's empty variable, so it fails as
/// a usage error rather than answering like a query that found nothing.
#[test]
fn commands_search_refuses_a_query_with_no_words() {
    for query in ["", "  ", "?!"] {
        let out = run(&["-o", "json", "commands", "search", query]);
        assert_eq!(out.status.code(), Some(2), "{query:?}: {}", stderr(&out));
        assert_eq!(json(&stderr(&out))["code"], "usage", "{query:?}");
        assert_eq!(stdout(&out), "", "{query:?}");
    }
}

/// The check is on the whole query: an empty variable beside real words
/// still leaves something to search for.
#[test]
fn commands_search_accepts_an_empty_part_beside_words() {
    let out = run(&[
        "-o", "json", "commands", "search", "upload", "a", "font", "", "?",
    ]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(json(&stdout(&out))[0]["command"], "mapbox fonts upload");
}

/// A person gets a table on stdout and the next step on stderr, so
/// `> file` keeps the table alone.
#[test]
fn commands_search_prints_a_table_and_a_tip_as_text() {
    let out = run(&["-o", "text", "commands", "search", "upload a font"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.starts_with("COMMAND"), "{text}");
    assert!(text.contains("mapbox fonts upload"), "{text}");
    assert!(stderr(&out).contains("Tip:"), "{}", stderr(&out));
}

/// No match is an empty answer, not a failure: the query was fine, the CLI
/// just has nothing for it.
#[test]
fn commands_search_with_no_match_is_an_empty_list() {
    let out = run(&["-o", "json", "commands", "search", "xyzzy"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(json(&stdout(&out)), serde_json::json!([]));
}

/// Under `text` the empty answer is no output at all, not a blank line, so
/// `> file` leaves an empty file. Where to look instead goes to stderr, and
/// the `--help` tip, which is about a match, does not.
#[test]
fn commands_search_with_no_match_prints_nothing_as_text() {
    let out = run(&["-o", "text", "commands", "search", "xyzzy"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
    assert!(
        stderr(&out).contains("mapbox commands list"),
        "{}",
        stderr(&out)
    );
    assert!(!stderr(&out).contains("Tip:"), "{}", stderr(&out));
}

/// `--limit` caps the matches at its value, five by default, and `0`
/// lifts the cap. "style" matches more than five commands.
#[test]
fn commands_search_limit_caps_the_matches() {
    let count = |extra: &[&str]| {
        let mut args = vec!["-o", "json", "commands", "search", "style"];
        args.extend_from_slice(extra);
        let out = run(&args);
        assert!(out.status.success(), "{}", stderr(&out));
        json(&stdout(&out)).as_array().expect("an array").len()
    };
    assert_eq!(count(&[]), 5);
    assert_eq!(count(&["--limit", "1"]), 1);
    assert!(count(&["--limit", "0"]) > 5);
}

#[test]
fn commands_list_names_every_command_once() {
    let out = run(&["-o", "json", "commands", "list"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let listed = json(&stdout(&out));
    let listed: Vec<&str> = listed
        .as_array()
        .expect("an array")
        .iter()
        .map(|entry| entry["command"].as_str().expect("a command"))
        .collect();
    let schema = json(&stdout(&run(&["--schema"])));
    let mut described: Vec<&str> = schema["commands"]
        .as_array()
        .expect("commands")
        .iter()
        .map(|entry| entry["command"].as_str().expect("a command"))
        .collect();
    described.sort_unstable();
    assert_eq!(listed, described);
    let mut unique = listed.clone();
    unique.dedup();
    assert_eq!(unique, listed, "a command is listed twice");
}

/// A command name nothing resembles is pointed at `commands search`, in
/// both modes. One clap has a near spelling for keeps clap's suggestion,
/// which is the better answer.
#[test]
fn an_unknown_command_is_pointed_at_search() {
    let out = run(&["-o", "json", "upload-font"]);
    assert_eq!(out.status.code(), Some(2));
    let error = json(&stderr(&out));
    assert!(
        error["fix"]
            .as_str()
            .is_some_and(|fix| fix.contains("mapbox commands search")),
        "{error}"
    );

    let out = run(&["-o", "text", "upload-font"]);
    assert!(
        stderr(&out).contains("mapbox commands search"),
        "{}",
        stderr(&out)
    );

    let out = run(&["-o", "json", "styles", "lst"]);
    let error = json(&stderr(&out));
    assert!(
        error["fix"]
            .as_str()
            .is_some_and(|fix| fix.contains("'list'")),
        "{error}"
    );
    assert!(
        !error["fix"]
            .as_str()
            .is_some_and(|fix| fix.contains("commands search")),
        "{error}"
    );

    let out = run(&["-o", "text", "styles", "lst"]);
    assert!(stderr(&out).contains("'list'"), "{}", stderr(&out));
    assert!(
        !stderr(&out).contains("commands search"),
        "{}",
        stderr(&out)
    );
}

/// The closing line of top-level help points a person at `commands search`
/// too, not only an agent reading the hint above it.
#[test]
fn top_level_help_points_a_person_at_search() {
    let out = run(&["--help"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(
        text.lines()
            .any(|line| line.starts_with("Run mapbox commands search \"<task>\"")),
        "{text}"
    );
}

/// Each command's row in top-level help fits one line at 80 columns: a
/// summary that wraps reads as two rows at a glance. The options may wrap,
/// since their environment notes are long by nature.
#[test]
fn every_command_fits_one_help_line_at_80_columns() {
    let out = command()
        .env("COLUMNS", "80")
        .env("CLAUDECODE", "1")
        .arg("--help")
        .output()
        .expect("run mapbox");
    let text = stdout(&out);
    let (hint, page) = text.split_at(text.find("Usage:").expect("a usage line"));
    for line in hint.lines() {
        assert!(line.chars().count() <= 80, "over 80 columns: {line:?}");
    }
    let commands = &page[..page.find("Authentication:").expect("an options section")];
    for line in commands.lines() {
        assert!(
            !line.starts_with("   "),
            "a command's summary wraps: {line:?}\n{commands}"
        );
    }
}
