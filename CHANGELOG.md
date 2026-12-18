# Changelog

What changed, and what it means for scripts that already use this tool.
Newest first, written by hand — the commit subject rarely explains why a
change matters.

Versions follow [semantic versioning](https://semver.org/): a breaking
change raises the major number (`1.0.0` → `2.0.0`), a new feature the minor,
and a fix the patch. Before 1.0, a breaking change raised the minor number
instead. What counts as breaking is [written down in
CONTRIBUTING.md](CONTRIBUTING.md#compatibility) — briefly, command names,
flags, the two output modes and the exit codes are promises; the Mapbox APIs'
own response bodies, and commands marked beta, are not.

Cutting a release adds a `## <version> - <date>` heading below
`## Unreleased`, which stays in place so the next change has somewhere to go.
`tests/changelog.rs` fails while `Cargo.toml` names a version with no such
heading.

Dev-channel builds (`v0.1.3-dev.<sha>`) are published straight from a branch
that may never merge. They are not releases and are not listed here.

## Unreleased

## 2.2.0 - 2026-12-18

- `db datasources upload` and `tilesets add-layer --file` take files of up
  to 1024 MiB, up from 300 MiB. A file over 100 MiB now goes up as a
  multipart upload: in parts of 100 MiB, four at once, then committed. A
  part or the commit that gets no answer, a 429 or a 5xx is sent again, up
  to three times in all, after the wait the API asks for, as `--wait`
  reads it, or else about 2 seconds, then 4. One told to wait more than a
  minute ends the upload. A file of up to 100 MiB is still sent in one
  request. A script that needs a file of 100–300 MiB sent in one request,
  as before, can add the new `--singlepart` flag. `file_too_large` now
  means over 1024 MiB, or over 300 MiB with `--singlepart`.
- `mapbox config set upload-concurrency <n>` sets how many parts are sent
  at once, from 1 to 16. `config list` lists it, so its output has one more
  entry, and `config`'s line in `mapbox --help` names it. A value a key
  doesn't take is still a usage error, exit 2.
- `--debug` request lines are muted on a terminal, and no longer break
  into an upload's progress line. A wait keeps its live line under
  `--debug` too.

## 2.1.1 - 2026-12-17

- `geocoder forward`, `geocoder reverse` and `geocoder batch --help` now say
  that `--permanent` requests are billed separately and aren't in the free
  tier. `geocoder forward --help` also gives the 30-word limit for Japanese
  search text. No flag is added or removed.
- New `mapbox tilesets add-layer <id> --file <path>`: uploads a local file to
  a new datasource and adds it to a tileset as a new layer, with Data
  Workbench's "Upload data" defaults, without publishing.
  `--datasource <id>` without `--file` adds an existing datasource instead.
  A taken layer name, a tileset with 20 layers, or an existing datasource
  given with `--file` fails before anything is created, with the error codes
  `layer_exists`, `too_many_layers` and `datasource_exists`. The first two
  are checked again after an upload; failing then leaves the new datasource,
  and the error says how to finish.
- `--schema` describes `--limit` of `commands search` and `history list` as
  `"type": "integer"` rather than `"string"`, since that is what they accept.

## 2.0.0 - 2026-12-14

- **Breaking**: `mapbox tilesets-cli` removed, replaced by the native
  `mapbox tilesets` and `mapbox db datasources` commands. Running it fails with
  the `usage` error code and exit code 2, and points to those two commands
  and their `--help`. `--schema` no longer has the `passthrough` kind or the
  `forwards_to` and `note` fields, which only this command used, and
  `auth whoami` no longer notes `MapboxAccessToken`, since nothing reads it.
- **Breaking**: `install.sh` no longer offers to install the Python Tilesets
  CLI, and `install.ps1` no longer mentions it. `MAPBOX_INSTALL_TILESETS` is
  ignored.
- **Breaking**: `--id` on a command that is not an API command
  (`history show`, `auth profiles`, `config list` and the like) is now a
  usage error, exit code 2. It used to be ignored: `history show --id x`
  printed the newest run as if it were `x`.
- **Breaking**: `mapbox styles draft delete <style>` prints
  `Deleted the draft of <style>.` instead of `Deleted <style>.` in text
  output. A delete whose API path ends past the id now names the part it
  removes, so `tilesets delete-recipe` doesn't read as deleting the
  tileset. `-o json` is unchanged.
- The `mapbox · v<version>` banner is no longer printed when stdout is
  captured or redirected, as in `id=$(mapbox …)` or `mapbox … > file`,
  only when both stdout and stderr are a terminal. It is on stderr, so
  scripts are unaffected; a sequence of captured runs no longer leaves a
  row of empty banners on the screen.
- `tilesets quote-publish`, `tilesets publish`, `tilesets get-job`,
  `db datasources upload` and `db datasources upload-status` take `--wait`,
  `--no-wait` and `--wait-timeout` to wait for the server to finish.
  `quote-publish` and `upload` wait by default; the other three don't.
  Only the final state goes to stdout, so `-o json` is still one
  document. stderr gets a timeline of states, and under `-o text` at a
  terminal a line redrawn below it showing how long the current one has
  lasted and when the next check goes out. A wait that runs out exits 1 with the new error code `wait_timeout`, and a waited-on
  job that fails with the new `job_failed`. All five commands are new in
  this release, so no shipped behavior changes.
- `--help` for a command that takes a JSON `--data` body, such as
  `tilesets create`, `tilesets update-recipe` or `db datasources create`, now
  lists the body's fields with their types, whether each is required and
  its limits, followed by the spec's example body when it has one. In
  `--schema`, that command's `data` argument gains `body_schema`, the
  body's JSON Schema, and `example`. Commands without `--data` are
  unchanged.
- New `mapbox db datasources upload <id> <file>` uploads a file to a
  datasource, creating the datasource first if it doesn't exist. The file
  goes up in one request, which commits it, and the upload's state is
  printed. Files up to 300 MiB are accepted; a larger one fails with the
  new error code `file_too_large` before anything is sent. `--operation`
  and `--branch` pass through to the API. An upload the API reports as
  `failed` or `retry` exits with the new error code `upload_failed`, a file
  that changed size while it was sent with `file_changed`, and a 2xx answer
  it can't use with `unexpected_response`.
- New `mapbox db datasources validate-geojson` checks GeoJSON from a file or
  stdin before an upload, against RFC 7946 and the formats the Datasources
  API reads. At the first invalid feature it exits 1 with `invalid_geojson`.
  It runs locally, with no token. No existing command changes.
- New `mapbox db` command group for the Interlaken API, with its
  `datasources` commands: `list`, `get`, `create`, `update-properties`,
  `get-version`, `set-branch`, `delete-branch` and `upload-status`, typed
  `mapbox db datasources <command>`. `mapbox auth login` now also asks for the
  `datasources:list`, `datasources:read` and `datasources:write` scopes they
  need; log in again to get them. Existing logins and commands keep working
  as before.
- `mapbox tilesets` gains 15 commands for Tilesets API v2: `list`, `get`,
  `create`, `update`, `delete`, `get-recipe`, `update-recipe`,
  `delete-recipe`, `validate-recipe`, `quote-publish`, `publish`,
  `list-jobs`, `list-account-jobs`, `get-job` and `get-tilejson`. A
  publish takes the id `quote-publish` returns as `--quote`, sent as the
  `If-Match` header. Most of these calls need the
  `datasources:read` scope `mapbox auth login` now asks for.
- An API parameter the spec places in a header is sent as a request
  header, shown by `--dry-run` and `--debug`, and listed in `--schema` with
  `location: "header"` and the header's name in a new `header` field.
- The Linux binaries use mimalloc instead of musl's allocator, so reading
  and printing a large response takes about half as long (a 40 MB style
  went from about 630 ms to about 300 ms). Output and exit codes are
  unchanged, and the macOS and Windows binaries are not affected.
- `tilesets query --help` now says which values the API rejects. No flag
  is added or removed.
- The telemetry event of a command that uses no token, such as `--version`,
  now reports the token kind and account an API command would use. Output
  and exit codes are unchanged.
- `mapbox usage --dimensions browsers,countries,hosts` asks the Statistics
  API for the per-browser, per-country and per-host breakdown, which it now
  sends only on request. Without the flag the request is unchanged, and each
  product's `dimensions` in `-o json` is `{}`.
- `static get-image`, `static get-tile` and `tilesets get-tile` no longer
  need their trailing optional positionals: `<highRes>`, `<format>` and
  `<quality>` can be left off instead of passed as `""`. Writing `""` still
  works, so existing scripts are unaffected. `--schema` now reports these
  arguments as not required.
- A flag for a true/false API parameter now takes `=false`:
  `--attribution=false` sends `attribution=false`. Alone it still sends
  `true`, as before. Where the API defaults to `true` (`--attribution`,
  `--logo`, `--autocomplete`, `--dedupe`, `--continue-straight` on driving
  profiles), this is the only way to turn the setting off. A workflow
  step's `false` still leaves the flag out, as before.
- `directions --snapping-include-closures` and
  `--snapping-include-static-closures` take a value: `true` or `false` per
  coordinate, semicolon-separated (`true;false`). They were switches that
  sent a single `true`, which the API rejects with a 422 for any route, so
  no working command changes. In `--schema` they change from a boolean
  flag to a string option; this is a fix rather than a breaking change for
  the same reason.
- `--help` shows each parameter's whole description rather than its first
  sentence, so the allowed values and what else a parameter needs
  ("Requires `overview=full`") are no longer cut off.
- An API command's `--help` shows the opening of its description as plain
  text, followed by a `Docs:` link, instead of the whole Markdown page with
  its headings, tables and curl examples (`geocoder batch` was 113 lines).
  `--schema` still carries the full description.
- `--schema`: `env` and `default` are filled for every argument, including
  the ones read by hand (`--timeout`, `--output`, `--no-color`, `--profile`,
  `workflow install --repo`/`--ref`), which only mentioned them in their
  description. A new top-level `groups` list carries what a command group's
  own help says, such as `mapbox history`, which `commands` (leaves only)
  never included.
- `feedback` moved from the Search help group to Maps and data.

## 1.1.1 - 2026-10-22

- The update check now runs in published builds. 0.3.0 through 1.1.0 were
  built with it off, so they never said a newer version existed. At a
  terminal, at most once a day, `mapbox` now prints a notice on stderr when
  one does; `MAPBOX_NO_UPDATE_CHECK=1` or
  `mapbox config set update-check off` turns it off. Nothing reaches stdout,
  and piped or CI runs never check.
- `install.sh`/`install.ps1`: the MCP question no longer waits several
  seconds before it appears. The installer asks whenever it found a coding
  agent or VS Code, and only after a yes does it look for Claude Code, Codex, VS Code
  and Cursor and check what each already has. A reinstall therefore asks
  again even when every server is registered; a yes then reports each one
  as already there.

## 1.1.0 - 2026-10-22

- `mapbox workflow` (beta): install and run workflows, which are named,
  multi-step recipes of
  `mapbox` commands and scripts defined in a `workflow.yaml`. `install` copies one from a local directory or from a
  GitHub repository's `workflow/<name>/` (by default `mapbox/mapbox-cli`;
  `GH_TOKEN`/`GITHUB_TOKEN` for a private one) into `~/.mapbox/workflows/`,
  recording the commit a GitHub ref resolved to,
  and `list`, `show`, `run` and `uninstall` work on what is installed.
  `run` takes each of the workflow's inputs as a flag, as in
  `mapbox workflow run copy-style --style-id <id> --from-profile source
  --to-profile target`. `run --dry-run` runs only the steps a workflow
  marks `dry_run`, which write nothing, so the plan can show real data. At a
  terminal each step shows a spinner, the details its script reports on
  stderr (a `::progress ` line updates the spinner's text, a `::warn ` line
  is a warning, listed again at the end), and `✓` or `✗` with the time it
  took; off a terminal, each step is a plain `[n/total]` line followed by
  its details. `--quiet` drops the details but keeps warnings. A workflow's
  optional `result` template is what text mode prints; `-o json` prints its
  outputs. A command step's `save: <file>` keeps its stdout, such as a
  style's ZIP, as a file for later steps, in an owner-only working directory
  removed when the run ends, Ctrl-C included (the run then fails with
  `cancelled`); a command step may be marked `dry_run` only when its command
  is known to change nothing: an API `GET`, or a local read such as
  `config list`. The
  generated agent skill leaves `workflow` out. A script step needs its interpreter on `PATH`: on Windows,
  `.py` needs a `python3`, which the python.org installer does not add.
  A workflow may name its own `version`, independent of the CLI's, and the
  oldest CLI it `requires`; `install` refuses one that needs a newer CLI.
  `install` lists the scripts a workflow runs, and from a repository other
  than `mapbox/mapbox-cli`, or a `--ref` not on its `main`, asks first,
  refusing with `confirmation_required` where there is no terminal and no
  typed `--yes` (`MAPBOX_YES` does not answer it). A failed command step's
  own error is under `cause` in the run's `workflow_failed`, and on Unix a
  SIGTERM to the run is passed on to the running step.
  The first one published is
  `copy-style`, which copies a style between accounts with its custom fonts
  and icons, and on a partial failure lists what it created and the
  commands that remove it. The command, the `schema: 1` format and the published
  workflows may change or be removed in any release, and every `workflow`
  subcommand says so on stderr. Nothing changes for a script that does not
  use them.

## 1.0.0 - 2026-10-22

- New `mapbox report "<message>"` sends feedback about the CLI itself to
  the Mapbox CLI team, with the CLI's version and OS appended. It is filed
  under Mapbox's account, not yours. It is sent with the CLI's own token,
  so it needs no login and no `user-feedback:write` scope; your token
  stands in while the CLI's can't be used (including when it is
  rate-limited), or when you pass `--token` or `--use-login`, and the
  request then carries your token.
  `--category` is optional and defaults to `general`. Two new error codes
  say why the CLI's token couldn't be used when you have no token either:
  `cli_token_unavailable` and `cli_token_forbidden` (see
  [Errors](docs/commands.md#errors)).

- The CLI's own token, used for telemetry, is now fetched from
  `https://cli.mapbox.com/config/token.json` and kept in
  `~/.mapbox/cli-token.json` instead of being built into the binary,
  so it can be rotated without a release. What changes for an existing
  setup:
  - `MAPBOX_CLI_BUNDLED_TOKEN` is no longer read at build time. A build
    from source fetches the token like a release does.
  - Keeping the token creates `~/.mapbox` if it is missing, even on a run
    whose only network use is telemetry.
  - When an API refuses the token, the Tokens API is asked why and the
    endpoint asked for a new token at once. A revoked, invalid, expired or
    malformed token is replaced; a different token served is used from the
    next run on.
  - Three failures in a row, each a fetch that finds no usable token or a
    refusal with no different token served, stop telemetry sending and
    fetching for an hour. The count is telemetry's own: it never holds
    `mapbox report` or `MAPBOX_CLI_TOKEN`, and the waits an earlier dev
    build kept in `cli-token.json` are ignored. A new token ends it, even
    one `mapbox report` fetched.

- `tilesets query` renders as a numbered list under `-o text` again, as
  documented. It had printed pretty JSON since 0.2.0, when the command moved
  from `tilequery get` and the renderer kept matching the old name.
  `-o json` is unchanged.

- New `mapbox commands search "<task>"` finds the commands that match a
  task, best first, and `mapbox commands list` lists every command with its
  summary. Both are local keyword lookups: no request, no token. `json`
  gives `[{command, summary, score}]`, where `score` (0 to 1) is how much
  of the query the command's own text covers. The query is sent in telemetry as its length
  only. Top-level help now points to `commands search` (agents see it in
  their hint), and an unknown command with no near spelling suggests it in
  the error's `fix`. No existing command or output changes.

- `mapbox usage` reads as a chart: one row per product with no blank
  lines between, every sparkline as wide as the period, bars scaled from
  zero so their height is proportional to the value, and the tallest
  stopping short of the row above. Each row is to its own scale and ends
  with the peak its tallest bar stands for (`peak 407/day`). A day with any
  usage never draws as a day without.
  At a terminal the title and bars are in the accent over a muted
  baseline, and the tips look like every other command's. The footer is
  one line (`31 active days · generated 2026-09-08 09:49 UTC`), and the
  `TOTAL` column lines up under its header. Text output only.

- An API parameter's help line no longer stops at the first dot inside an
  id, a number or "e.g.": `tilesets get-tile` described `<tilesets>` as
  "Tileset ID(s) in the format `username" and now shows the whole first
  sentence. Help text only; `--schema` always had the full description.

- Color reads on light and dark terminal themes alike. Tables, tips, the
  banner and help use a small fixed palette (teal, gray, red) instead of
  the terminal's own bright blue and dim, which fell below 2:1 on some
  light themes; every colored run of text is bold. Help asks the terminal
  for its background and uses a palette made for a dark or a light one;
  everything else, and help where the terminal doesn't answer, uses one
  that reads on both. A terminal not known to show 24-bit color gets bold
  and plain text instead. New `--no-color` flag turns color off, as
  `NO_COLOR` does, and `FORCE_COLOR=1` now keeps color in a pipe; either
  way off wins.

- Top-level `mapbox --help` lists commands in groups (Maps and data,
  Search, Navigation, Account, Coding agents, CLI), each with a line saying
  what it does rather than which API it wraps, and the global options under
  Authentication, Output and Behavior, wrapped to the terminal. At a
  terminal, help — top-level or a command's — opens with the
  `mapbox · v<version>` banner, as a command run does.
  Subcommand help uses clap's compact layout for `--help` as well as
  `-h`, with the command's full description at the top, and points to
  `mapbox --help` for the global options instead of repeating them; they
  still work on every command. Headings are teal; names to type and values
  to fill in are bold in the terminal's own foreground; notes are gray. clap's yellow and green in usage errors
  are bold now too.
  Help text only: no command, flag, exit code or result output changes.

- Top-level `mapbox --help` / `mapbox help` changes. It ends with a
  "Learn more" section linking the CLI docs, the agent-setup prompt,
  Mapbox Agent Skills, the Mapbox MCP server and the API docs. When a
  coding agent runs it (detected the same way as for the `User-Agent`),
  it opens with a two-line hint pointing at `mapbox --schema`. Help also
  wraps to the terminal width (100 columns when piped), and env-backed
  options read `[env: NAME]` without the variable's value. Help text
  only: no flag, exit code or result output changes.

- **Breaking**: `--eta-type`, `--navigation-profile` and `--origin` removed
  from `mapbox search category`. The category endpoint does not currently
  return an ETA, so the flags were accepted but had no effect. A script
  that passes them now fails with an unknown-argument error; drop the
  flags. `mapbox search forward` keeps them. (#76)

- `mapbox places <mapbox-id>...`, full place detail — hours, phone,
  website, photos, address, coordinates, activity data — for one or more
  `mapbox_id`s a Search Box API result already returned, up to 100 in one
  call. Always uses the batch endpoint, even for a single id, so there is
  one command rather than a choice between one id and a hand-typed JSON
  array. Hand-authored into `custom-openapi/` since no upstream spec
  exists yet. Places is Public Preview, with a 1000-records-per-account
  monthly quota.

- `mapbox matrix`, travel time and/or distance between every pair in a set
  of up to 25 coordinates in one call, for driving (with or without live
  traffic), walking, or cycling. No subcommand: like `mapbox directions`
  below, this API has one operation, so there's nothing a second word (the
  old `compute`) would disambiguate; see `spec::FLATTENED_SERVICES`.
  Hand-authored into `custom-openapi/` for the same reason the other
  Navigation commands were: no upstream spec exists yet. Reuses the
  `profile`-vs-`--profile` collision fix (`ARG_NAME_OVERRIDES` gets a
  fourth row) and the free-form (not `enum`) routing profile, for the same
  OEM-account reason. `--sources`/`--destinations` take
  semicolon-separated indices, not comma; verified against production
  after the API answered a comma-separated list with a 422.

- `mapbox map-match`, snapping a noisy GPS trace to the road network and
  returning the route it most likely followed, for driving (with or
  without live traffic), walking, or cycling. No subcommand: like `mapbox
  directions` below, this API has one operation, so there's nothing a
  second word (the old `match`) would disambiguate; see
  `spec::FLATTENED_SERVICES`. Hand-authored into `custom-openapi/` for the
  same reason `mapbox directions` and `mapbox isochrone` were: no upstream
  spec exists yet. Reuses the `profile`-vs-`--profile` collision fix
  (`ARG_NAME_OVERRIDES` gets a third row) and the free-form (not `enum`)
  routing profile, for the same OEM-account reason. Excludes POST, for the
  same reason `directions` does: the API's own POST is for a trace too long
  for a URL, a real gap rather than a design choice.

- `mapbox isochrone`, how far you can get from a point in a given time or
  distance, for driving (with or without live traffic), walking, or
  cycling, returned as GeoJSON polygons or linestrings. No subcommand:
  like `mapbox directions` below, this API has one operation, so there's
  nothing a second word would disambiguate; see `spec::FLATTENED_SERVICES`.
  Hand-authored into `custom-openapi/` for the same reason `mapbox
  directions` was: no upstream spec exists yet. Reuses `directions`'s fix
  for a spec parameter named `profile` colliding with the global
  `--profile` flag (`ARG_NAME_OVERRIDES` already covered the mechanism,
  this is just a second row, not a second fix) and its free-form (not
  `enum`) routing profile, for the same OEM-account reason.

- `mapbox directions`, routes between 2-25 waypoints for driving (with
  or without live traffic), walking, or cycling. No subcommand: this API
  has one operation, so, like `mapbox usage`, there's nothing a second
  word would disambiguate; see `spec::FLATTENED_SERVICES`. Hand-authored
  into `custom-openapi/` rather than waiting on an upstream spec. The
  whole Navigation API category had no CLI coverage before this; excludes
  the ~30 electric-vehicle-routing parameters (`engine=electric` and
  everything under it), which describe one vehicle's charge/discharge
  curve down to the watt and are a poor fit for a hand-typed CLI flag.
  Left for a follow-up.

  The routing profile (`mapbox/driving` etc.) is a free-form value, not a
  fixed set of four: an early version rejected anything else client-side,
  which would have broken this command for exactly the accounts that most
  need it, since some (OEM agreements, mainly) have additional profiles of
  their own never published to docs.mapbox.com. Reported in review before
  this shipped anywhere. Two path-parameter bugs surfaced while wiring the
  original four up and are fixed for every command, not just this one: a
  spec parameter literally named `profile` (the routing profile) silently
  collided with the global `--profile` credentials flag, since clap has one
  namespace of ids per command and a positional of the same name replaced it
  outright; and a path parameter whose every legitimate value contains a
  literal `/` (`mapbox/driving`) was being percent-encoded to `%2F` by the
  same escaping that stops a free-text value from smuggling in extra path
  segments. That's safe to skip for a parameter named in a small table
  (`UNESCAPED_PATH_PARAMS`) whose values are trusted to carry that
  character on purpose.

- **Breaking**: `--exclude-fields` removed from `mapbox search forward`
  and `mapbox search category`. The `photos` and `reviews` fields it
  omitted are only returned for accounts with a specific data provider
  arrangement, so for everyone else it never had an effect. A script that
  passes it now fails with an unknown-argument error; drop the flag.
  (#77)

- `mapbox mcp list`/`mapbox mcp install`: registers a Mapbox MCP server
  (direct tool-calling access to Mapbox's APIs, not just guidance about
  them) with a coding agent's own CLI or config. Claude Code, Codex, VS Code
  and Cursor are supported today, against the hosted Mapbox MCP endpoints.
  An existing server with the same name is left alone rather than replaced.
  VS Code and Cursor currently register for every project regardless of
  `--global`, since neither has a working way to scope it to one project;
  Codex may report a server `installed, login incomplete` when its own
  OAuth step fails against Mapbox's hosted MCP server, a known
  incompatibility between the two rather than something this command
  controls.

- `mapbox feedback create` submits a feedback item, filed under the
  account that owns the token. The required fields are flags
  (`--feedback`, `--lat`, `--lon`, `--category`); the rest go through
  `--data`. `--lat`/`--lon` default to 0 for feedback with no place. `mapbox auth login` now also asks for the
  `user-feedback:write` scope it needs, so log in again to use it.
- `install.sh`/`install.ps1`: when the install finds a coding agent on the
  machine, it now asks, once, whether to write this CLI's own skill and
  install the Mapbox Agent Skills library for it, naming the agent and what
  will be written before doing either. Answered no, or asked somewhere with
  no terminal to answer on (a CI job, a container), it does neither and
  prints the two commands to run by hand instead. On a reinstall, it never
  overwrites a skill file you edited: it checks first, and only replaces
  what is unchanged from what was published, reporting local edits rather
  than discarding them. `MAPBOX_CLI_NO_AGENT_SETUP=1` skips the question
  entirely, same spelling convention as `MAPBOX_CLI_NO_TELEMETRY`.
- `mapbox feedback list`/`get`, reading the feedback end users submit from
  apps built with Mapbox — filterable, sortable, paginated. Each filter
  takes one value for now. Hand-authored into
  `custom-openapi/`, like `search`, because no upstream spec exists yet.
- `mapbox generate-skills`/`agent-skills install`/`agent-skills update`,
  when no coding agent is detected and none was named with `--agent`,
  `--global` or `--dir`: the failure now carries a stable
  `no_agent_detected` error code (previously an unstructured message with
  the generic `error` code, indistinguishable from an unrelated internal
  failure). Same message, same non-zero exit — only the `code` a caller can
  match on is new. Documented in docs/commands.md's "Where they go"
  section.

- `install.sh` now adds its install directory to `PATH` by appending one
  line to your shell profile (`~/.zshrc`, `~/.bash_profile` or `~/.bashrc`,
  fish's `config.fish`, otherwise `~/.profile`), the way `install.ps1`
  already edits the user `PATH` on Windows. It never writes the line twice.
  Set `MAPBOX_NO_MODIFY_PATH=1` to keep the old behavior of only printing
  the line. Both installers' output is also shorter and ends with what to
  run next.

- `install.sh`/`install.ps1`: after the skill question, the install now
  asks whether to add the Mapbox MCP servers to the coding agents it finds,
  the same as `mapbox mcp install --global`. It is asked only at a terminal
  and only when something is not registered yet; the default is no.
  `MAPBOX_CLI_NO_AGENT_SETUP=1` skips it along with the skill question.

- `install.sh` now writes a log of each run to
  `~/.local/state/mapbox-cli/install.log` (`$XDG_STATE_HOME` when set):
  every step, and the full output of each `mapbox` and Tilesets command it
  ran after installing the binary. The previous run's is kept as
  `install.log.1`.

- New command: `mapbox styles download <style-id> > style.zip` saves a
  style as a ZIP with its sprite icons and custom fonts. `mapbox auth login`
  now also asks for the `styles:download` scope it needs, so log in again
  to use it. The account also needs access to this API, which Mapbox grants
  on request; without it the command fails with a 403 saying so.

- A command that returns a file (`styles download`, `static get-image`, a
  tile or glyph range) now confirms it on stderr at a terminal:
  `Wrote application/zip (988165 bytes).` stdout is unchanged, and
  `--quiet`/`-q` hides it.

- A 403 that names a missing scope now says which token lacks it: a login
  is told to run `mapbox auth login` again (also in `next_actions`), and a
  token from `--token` or `MAPBOX_ACCESS_TOKEN` to add the scope to that
  token. A 403 for an API the account has not been given access to says to
  contact Mapbox. Other 403s are unchanged.

- A run at a terminal now opens with a `mapbox · v<version>` banner on
  stderr. stdout is unchanged, and nothing is printed when stderr is not a
  terminal or for `mapbox completion`. `--quiet`/`-q` or `MAPBOX_QUIET=1`
  hides it. Table headers, the labels of key/value lists (`auth whoami`,
  `doctor`, `config list`, a single object's fields), the result lists of
  `geocoder`, `search` and `tilesets query`, and tips are styled at a terminal
  too, and a result written to a file or pipe never is; `NO_COLOR` turns
  color off everywhere.

- `mapbox config list` in text mode now aligns its keys with spaces, like
  every other key/value list, instead of separating them with a tab. A
  script reading it should use `-o json`, which is unchanged.

- Diagnostic logs, off by default: `mapbox config set log on` (or
  `MAPBOX_LOG=1`) keeps, for each run in history, the command line, each
  request and the error message, tokens redacted, on your machine only.
  `mapbox history show` includes the log, or says it was not captured or is
  no longer available (`diagnostics.status`: `captured`, `not_captured`,
  `unavailable`). Kept up to 30 days and 100 MB; needs history on.
  `mapbox config list` now reports a third key, `log`.

- Command history, on by default: each run appends one line to
  `~/.mapbox/history/<date>.jsonl`, kept 30 days and at most 10 MB, with its command path, exit
  code, error code, duration and request ids — never an argument value. It
  stays on your machine. `mapbox history list` and `mapbox history show`
  read it back. Turn it off with `mapbox config set history off` or
  `MAPBOX_HISTORY=0`. A script sees no change on stdout, stderr or the exit
  code; it does find a `~/.mapbox/history` directory it didn't before, and
  `mapbox config list` now reports a second key, `history`.

- `mapbox config set telemetry off` turns telemetry off for good, in every
  shell, the way `MAPBOX_CLI_NO_TELEMETRY=1` does for one: the run's event,
  the `User-Agent` markers and the update notice. The run that turns it off
  records nothing either. `mapbox config list` now also reports `telemetry`,
  and `mapbox doctor` reports it as `telemetry_persisted`; its
  `telemetry_allowed` still means the environment variable alone. Version
  0.3.0 doesn't know this key, and its `mapbox config set` drops it from the
  file, so with two installs, set it again after using the older one.

- Each run sends one `cli.command` telemetry event to Mapbox, from a
  background process the command doesn't wait for. It is only ever sent
  with the CLI's own public token, never yours (`--token`,
  `MAPBOX_ACCESS_TOKEN` or your login), since Mapbox Events keeps the token
  an event was sent with. When the CLI's token can't be used, or the send
  fails, the event is dropped; it is never sent twice. It never touches
  stdout, the exit code or how long a command takes, so a script sees no
  difference; a machine that already has `~/.mapbox` finds a `.telemetry`
  directory in it. `MAPBOX_CLI_NO_TELEMETRY=1` turns it off.

- `MAPBOX_CLI_EXTRA_QUERY` appends raw query parameters to every request, in
  the same `k1=v1&k2=v2` shape as a URL's own query string — for an API
  parameter this CLI's specs don't declare a flag for.

- `mapbox auth profiles` — lists every credential profile stored on disk,
  not just the one `--profile` would select. Read-only, like `whoami`, and
  answers a different question than it does: `whoami` reports which token
  the *next* command will use, this reports what's stored at all, for
  someone who has forgotten which named profiles they've logged into.

- `mapbox doctor` — a read-only snapshot of what the next command would
  see: which token wins and its state, which proxy variables are in effect,
  and where the update-check and telemetry switches currently stand.
  `--verify` additionally checks that `api.mapbox.com` is reachable, the
  only part of this that makes a request — the same precedent
  `auth whoami --verify` sets.

- A native `aarch64-pc-windows-msvc` build. Windows on Arm, including in a
  VM on Apple Silicon, ran the x64 build under emulation before this, which
  `install.ps1` already said out loud and now no longer has reason to.
  `install.ps1` already asked the manifest for this target before falling
  back to the x64 one, and `.cargo/config.toml` already named it, so
  publishing the artifact was the whole client-side change.

- `install.sh`/`install.ps1` now document a convention for `MAPBOX_CLI_INSTALL_SOURCE`
  when a coding agent invokes the installer on someone's behalf: `agent-<name>`
  (`agent-claude-code`, `agent-cursor`), so an access-log query can tell those
  installs apart from a human or CI one. A dash rather than the slash an
  earlier proposal used — `/` is stripped by the installers' own sanitizer,
  which would have collapsed `agent/claude-code` into `agentclaude-code` and
  lost the separator. Comment-only: neither installer's behavior changed.

- `rustls-webpki` moved to 0.103.16 and `webpki-roots` to 1.0.10, fixing
  [RUSTSEC-2026-0382](https://rustsec.org/advisories/RUSTSEC-2026-0382) and
  [RUSTSEC-2026-0381](https://rustsec.org/advisories/RUSTSEC-2026-0381)
  (CVE-2026-111943): certificate verification could accept a path through
  distrusted emSign intermediates, whose private keys are now public. Both
  are reached through `reqwest`, so every HTTPS request this CLI makes used
  the affected versions; nothing in the crate itself had to change. Fixed in
  [mapbox/mapbox-cli#106](https://github.com/mapbox/mapbox-cli/pull/106).

## 0.3.0 - 2026-09-22

### Added

- `mapbox config` — `get`/`set` for settings that persist across shells and
  sessions, written to `~/.mapbox/config.json` (or `$MAPBOX_CONFIG_DIR`)
  rather than an environment variable that only lasts for the session it was
  set in. One setting today: `update-check`, which `mapbox config set
  update-check off` turns off for good, mirroring `MAPBOX_NO_UPDATE_CHECK`.

- `mapbox config list`/`unset`, alongside `get`/`set`. `list` reports every
  setting in one call rather than one key at a time; `unset` clears a
  setting back to "never set" rather than writing its current default value
  explicitly — the difference that lets a later default change reach a
  cleared key but not one a caller pinned to the old default on purpose.

- The README now documents installing without the install script: the
  archives are plain HTTP downloads, `manifest.json` lists every target with
  its checksum, and the commands to verify and extract one are written out.
  Nothing new is published — this is the same channel the install script
  reads, for anyone whose employer does not allow piping a script into a
  shell.

### Changed

- The skill `mapbox generate-skills` writes now tells an agent which of the
  three ways to authenticate it can actually use. It listed all three without
  comment, so an agent with no token would read "credentials stored by
  `mapbox auth login`" as an option and try it — a command that opens a
  browser and waits for a person, which in a coding-agent session can only
  fail. It now says to have `MAPBOX_ACCESS_TOKEN` set, and to ask for one
  rather than reaching for `auth login`. Reported from a real session that hit
  exactly this.

- `mapbox generate-skills` now prints the command that removes what it wrote,
  in both output modes, and the JSON carries it as `remove_with`. The write is
  `generate-skills` and the undo is `agent-skills uninstall`, a differently
  named command belonging to a different feature, so there was no way to get
  from one to the other — a reader of `generate-skills --help` saw no way back.
  Reported after an agent reached for `rm -rf` instead, had it refused by its
  sandbox, and left untracked directories in a git working tree. A dry run does
  not print it, since nothing was written. `--help`, the generated reference
  page and the README say it too.

- Advice that is a command to paste now names every shell instead of guessing
  one. The repair for a file blocking the credential directory offered `mv` and
  `export NAME="$(cat …)"`, which a Windows reader cannot run; it now gives
  `mv`/`Move-Item`/`move` and all four of `export`, fish's `set -gx`,
  PowerShell's `$env: … Get-Content` and `cmd.exe`'s `set /p`, each labeled
  with the shell it belongs to. The tip printed after a successful login no
  longer offers `export MAPBOX_USERNAME=…` either; it says what to set rather
  than how.

  Keying this on the operating system would have been wrong in both
  directions, which is why it does not: PowerShell runs on macOS and Linux and
  Git Bash runs on Windows. Each row also uses the name its shell owns rather
  than one that may be aliased — `Move-Item` and `Get-Content` rather than `mv`
  and `cat`, which resolve differently depending on what is installed.

- The refusal from `mapbox auth login` with no terminal now names both ways
  out. It said "Set MAPBOX_ACCESS_TOKEN for a script or a CI job", which
  describes automation and assumes that is who is asking; a person working
  through a coding agent hits this too, and hits it again when they try the
  command themselves in that agent's shell, which has no terminal either. The
  fix now leads with running it in a terminal window and keeps the token as the
  answer for a script, a CI job or an agent.

- A file sitting where the credential directory belongs now says so when it
  looks like an access token, which the one older Mapbox tools left at
  `~/.mapbox` does. The advice was to move it aside, with nothing to tell the
  reader whether they were moving junk or a working credential; it now says
  the token still works and gives the `MAPBOX_ACCESS_TOKEN` line that keeps
  using it. The token itself is never printed, and a test holds that.

- Code & Command Clean up.

### Fixed

- The README described the published builds as signed. They are not
  code-signed with a Developer ID or an Authenticode certificate; what the
  install script checks is a SHA-256 checksum. The claim is gone, and the new
  section says what a macOS user hits because of it: Gatekeeper refuses an
  unsigned binary carrying a quarantine flag, which a browser download sets
  and `curl` does not.

- The URL printed by `--debug`, and by a text-mode `--dry-run`, is now a URL.
  Query values were concatenated raw, so any value containing a space rendered
  with literal spaces and `curl` refused it outright — which is the one thing
  that line is printed for. Found with `mapbox search forward --q "Dog
  friendly coffee shops near me"`, an ordinary call now that the Search Box
  API takes free text. The request itself was never affected: reqwest encodes
  what it sends, and a JSON dry run keeps `url` and `query` as separate
  fields, so only this rendering was wrong. Values are percent-encoded with
  `%20` rather than form-urlencoding's `+`, and `,` `:` `/` `@` are kept
  literal, so a coordinate or a style URI still reads as one.

  It also stops a value from misrepresenting the request. A value holding `&`
  used to split into another `name=value` pair, so the line claimed a
  parameter the request never carried, and anyone pasting it sent something
  different from what was being debugged.

- `MAPBOX_CLI_VERSION` now accepts a version with or without the leading `v`.
  The channel's directories are named `v0.2.1`, but every place a person reads
  a version from shows it without one — `mapbox --version`, this file,
  `Cargo.toml` — so the spelling somebody would copy was the one that failed,
  and it failed as a bare `403` from S3 on a path that does not exist. That
  reads as "you are not allowed" rather than "no such version". `latest` and
  any other non-numeric channel name are untouched. Both installers, both
  covered by their suites.

- `MAPBOX_CLI_VERSION` and `MAPBOX_INSTALL_DIR` are documented in the README,
  which never mentioned either of them.

## 0.2.2 - 2026-09-15

### Changed

- `mapbox usage` is no longer described as a private preview: the Statistics
  API it calls is generally available, so `mapbox auth login` now requests
  `statistics:read` unconditionally instead of through a feature flag.
  Nothing about who can run the command or what it prints changed — the flag
  it used to go through was already on for everyone.

- The 403 a missing `statistics:read` scope gets back now leads with "run
  `mapbox auth login` again", the fix that actually applies, before falling
  back to "contact Mapbox support" for the rarer case of an account with no
  access at all. It used to jump straight to support, which was written for
  the old private-preview gate and never distinguished the two — the API
  answers both with 403, not the 401/403 split the docs previously assumed.

## 0.2.1 - 2026-09-15

### Fixed

- A path parameter can no longer change the shape of the request URL. Values
  are substituted into a path template, so one carrying URL syntax altered
  where the request went rather than naming a segment in it: `?` appended
  query parameters the caller never asked for, `..` (and its backslash
  spelling) moved the path, and `#` truncated it — each with the caller's
  token and the command's method attached. The host was never reachable, so
  nothing could be directed at another server. `/`, `?`, `#` and `\` are now
  percent-encoded, and a value of `.` or `..` is refused as
  `invalid_path_parameter`. Punctuation these values legitimately carry — a
  static-images overlay, `@2x`, `.png`, a comma-separated coordinate — is
  untouched. See [#15](https://github.com/mapbox/mapbox-cli/pull/15).

## 0.2.0 - 2026-09-14

### Added

- Paginated listings now say when there is more to fetch. A response the API
  paged answers with one page, and the CLI prints the flags that fetch the
  next one — "More results: add `--limit 2 --start …` for the next page" —
  on stderr in both output modes. Before this the extra pages were
  unreachable: the API signals them in a `Link` header, which nothing read,
  so `-o text` and `-o json` both looked complete. `--id` on a paged listing
  now also distinguishes "not on this page" from "does not exist", and says
  how to look further. Following the pages is still the caller's job; there
  is no `--all` yet.

- Failures now carry the response's request id, which is what Mapbox support
  needs to find one request in their logs. In practice that is CloudFront's
  `x-amz-cf-id`, which every Mapbox response carries; a service sending its
  own `x-request-id` is preferred when one does. Present on every failure
  under `-o json` as `request_id`; printed under `-o text` for a 5xx only,
  where the server is at fault and there is nothing the caller can do about
  it. `mapbox agent-skills` is exempt — it fetches from GitHub, whose request
  id Mapbox support cannot look up.

- `--data` can now read the request body instead of carrying it: `@<path>`
  reads a file and `@-` reads stdin, the spelling curl uses. Before this the
  only way to send a style from a file was `--data "$(cat style.json)"`,
  which has no `cmd.exe` equivalent on a platform this CLI ships installers
  for, put the body in the process table where `ps` shows it, and broke at a
  size that failed in the shell before `mapbox` ran — so no error message
  could explain it. Five operations take `--data`. A body read this way also
  gets the 900-second transfer budget rather than the 60-second one, since
  nothing bounds a file the way a command line bounds what can be typed.

### Changed

- **Breaking**: nine more commands renamed, continuing #116's cleanup, and
  two dropped outright:

  | Was | Is now |
  | --- | --- |
  | `mapbox geocoder forward-geocode` | `mapbox geocoder forward` |
  | `mapbox geocoder reverse-geocode` | `mapbox geocoder reverse` |
  | `mapbox geocoder batch-geocode` | `mapbox geocoder batch` |
  | `mapbox tilesets get-rastertile` | `mapbox tilesets get-tile` |
  | `mapbox tilesets get-vectortile` | `mapbox tilesets get-mvt` |
  | `mapbox rasterarrays get-mrt-tile` | `mapbox tilesets get-mrt` |
  | `mapbox tilequery get` | `mapbox tilesets query` |
  | `mapbox static-images get-static-image` | `mapbox static get-image` |
  | `mapbox static-tiles get-static-tile` | `mapbox static get-tile` |

  `mapbox rasterarrays`, `mapbox tilequery`, `mapbox static-images` and
  `mapbox static-tiles` no longer exist: each held exactly one operation,
  and that operation now answers under `tilesets` or `static` instead —
  the same reasoning 0.1.8 gave for `sprites` and `tilesets` appearing
  there. `mapbox static` is new for it.

  `static-images get-static-image-auto` and `get-static-image-bbox` are
  gone, not renamed — the decision record's reason for withholding both is
  that they will merge into `get-image`'s own parameters, but that merge
  hasn't happened yet, so today there is simply no way to ask for an
  auto-fit or bounding-box static image from this CLI.

  Nothing answers to any of the old spellings, the same as 0.1.8's rename:
  no hidden alias, and the two dropped commands are not offered under any
  spelling.

- The advice under a transport failure now names `ALL_PROXY` alongside
  `HTTPS_PROXY` and `NO_PROXY`, and says that a SOCKS proxy is not supported.
  `ALL_PROXY=socks5://…` fails the request rather than being ignored, and
  `unsupported scheme socks5` in the message is the part that distinguishes
  it from the network being down.

- `rand` moved from 0.8 to 0.10. No behavior changes: the two places it is
  used — the PKCE verifier and the OAuth `state` in `mapbox auth login` —
  draw from `ThreadRng` before and after, which `rand` declares a CSPRNG, and
  `thread_rng().gen()` becoming `random()` is a rename. Recorded because it
  is the crate that generates those two values, so a login problem around
  this release should be able to find it. Both are now covered by tests
  against RFC 7636, which they were not before.

- Both installers now honor `MAPBOX_CLI_NO_TELEMETRY`, the name the binary
  reads. They were left on the old `DISABLE_TELEMETRY` when the binary was
  renamed, so neither name silenced both halves: the documented variable
  stopped the CLI's markers but not the installer's, and the old one did the
  reverse. `DISABLE_TELEMETRY` keeps working **in the installers only** — the
  binary's break was announced, and a script fetched and run in one line has
  no release notes in front of the reader, so breaking an opt-out there would
  have happened silently. When both are set the new name wins.

- A usage error under `-o json` now carries clap's own suggestion as `fix`:
  `mapbox styles lst` answers `"fix": "A similar subcommand exists: 'list'"`.
  Clap renders that tip in a paragraph of its own, and `message` is built from
  the first one, so `json` consumers — scripts and agents — were the only ones
  not told what was probably meant. It matters most for the renames above: a
  script pinned to a command that no longer exists now gets a pointer to the
  one that replaced it. `-o text` is unchanged, where clap already printed it.
  Misspelled flags are covered too.

### Security

- `rustls` moved to 0.23.45, fixing
  [RUSTSEC-2026-0285](https://rustsec.org/advisories/RUSTSEC-2026-0285) —
  "TLS 1.3 handshake messages incorrectly accepted across encryption level
  boundaries", medium severity, published 2026-09-14. `rustls` is reached
  through `reqwest`, so every HTTPS request this CLI makes used the affected
  version; nothing in the crate itself had to change. Fixed in
  [mapbox/mapbox-cli#2](https://github.com/mapbox/mapbox-cli/pull/2).

## 0.1.8 - 2026-09-14

Initial beta release. The next release is `0.2.0`.

### Added

- Commands generated from the Mapbox OpenAPI specs, covering `accounts`,
  `fonts`, `geocoder`, `maps`, `rasterarrays`, `search`, `static-images`,
  `static-tiles`, `styles`, `tilequery` and `vectortiles`.
- `mapbox auth login`, `whoami`, `logout` and `refresh`: a browser OAuth
  flow, credentials stored per `--profile`, and `whoami` answering which
  token the next command would actually use.
- `mapbox tilesets-cli …`, forwarding its arguments verbatim to the Python
  Tilesets CLI with the resolved token injected through the child's
  environment rather than its argv.
- `mapbox usage`, showing account or per-token usage by Mapbox product and
  day.
- `mapbox agent-skills list`, `install`, `update` and `uninstall`, installing
  the [Mapbox Agent Skills](https://github.com/mapbox/mapbox-agent-skills)
  for coding agents. `mapbox generate-skills` writes a skill describing this
  CLI's own commands, for fifteen agents with auto-detection.
- `mapbox completion bash|zsh|fish|powershell`, printing a shell completion
  script for commands, subcommands and flag names.
- `mapbox uninstall`, removing the running binary and nothing else.
- `--schema`: what a command takes and what request it would make, as JSON,
  for one command, one service or the whole surface — no token required.
- `--dry-run` on every mutating command.
- `-o json` and `-o text` (also `MAPBOX_OUTPUT`), with stdout carrying the
  result and nothing else, and progress, warnings and errors on stderr.
- A confirmation before a destructive request, asked only at a terminal,
  and `--yes` to answer it in advance.
- `--timeout <SECONDS>` and `MAPBOX_TIMEOUT`, and a distinct
  `request_timed_out` error naming the flag when a request runs out of it.
- `install.sh` and `install.ps1` for macOS, Linux and Windows.
- A background check for a newer release, at most once a day, at a
  terminal. `MAPBOX_NO_UPDATE_CHECK=1` or `MAPBOX_CLI_NO_TELEMETRY=1` turns
  it off.
- Deprecation notices for a retired command or an endpoint its own OpenAPI
  spec marks deprecated.
- Every request identifies itself with `User-Agent: mapbox-cli/<version>`,
  extended with a few non-identifying markers (OS, architecture, CI
  presence, detected coding-agent, TTY state, command group) that
  `MAPBOX_CLI_NO_TELEMETRY=1` drops entirely. See
  [README.md's Privacy section](README.md#privacy).
