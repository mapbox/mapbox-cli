# Implemented commands

Every command the CLI ships, including five auth commands, 41 API operations (35 across 9
command groups, plus `directions`, `isochrone`, `map-match`, `matrix`,
`places` and `report`), `completion` and `generate-skills`. Each is
shown in both of its renderings. Which one you get is decided by `--output`, whose default
(`auto`) reads stdout: a terminal gets the left column, a pipe or redirect
gets the right one. See
[README's output section](../README.md#output-format) for the rules.

Account names, style ids and tokens in the examples are replaced; everything
else is as the API sent it.

**36 of the 40 were run against the live API and show what came back:** 24
on 2026-09-01, `styles download` by 2026-10-01, `fonts list`, `fonts upload` and `fonts delete` on
2026-09-08, once `fonts:list`/`fonts:write` became registrable,
`directions`, `isochrone` and `map-match` on 2026-09-23, `matrix` and
`feedback list`/`feedback get` on 2026-09-24, `feedback create` on
2026-10-02, and `places` on 2026-10-09.
The write operations were exercised as round trips on throwaway objects —
a style created, updated, drafted and deleted; icons uploaded to a sprite
and taken out again; a font uploaded and deleted — leaving the account as
it was found.

Every API command's **Outputs** block below is that snapshot rather than a
live reading, and is re-taken by hand — nothing schedules it and nothing
enforces it. The auth, `completion`, `generate-skills` and `mcp` blocks
are not captures: those are the CLI's own rendering,
which the test suite does cover.
Nothing re-checks the captures in between, because what
the Mapbox APIs return is not this repo's to monitor. What *is* ours — the
commands and the flags they take — is held to `mapbox --schema` on every
`cargo test` run by `tests/docs_contract.rs`, so the half of this page that
can be checked cannot fall behind the binary.

The remaining 4 give the response shape from the spec or the docs instead
of a live capture. All four are `search`'s, marked as no-access when this
page was first written — no longer true, discovered while writing
`places`'s example above, which needed a real `search forward` result to
test against and got one. `search`'s own four sections below haven't been
re-captured with this pass, since that's a different command group's page
to touch; a worthwhile follow-up, not done here.

Each **Parameters** section lists only what is specific to its command. The
globals every API command takes are
[in one table](#what-every-api-command-takes).

## Contents

Every command, as `group.command`. Some nest: `styles.draft.get` is typed
`mapbox styles draft get`, and `db.datasources.list` is typed
`mapbox db datasources list`.

**[Auth](#auth)** — [auth.login](#mapbox-auth-login) ·
[auth.logout](#mapbox-auth-logout) · [auth.refresh](#mapbox-auth-refresh) ·
[auth.whoami](#mapbox-auth-whoami) · [auth.profiles](#mapbox-auth-profiles)

**[Accounts](#accounts)** —
[accounts.list-tokens](#mapbox-accounts-list-tokens) ·
[accounts.retrieve-token](#mapbox-accounts-retrieve-token) ·
[accounts.list-scopes](#mapbox-accounts-list-scopes)

**[DB](#db)** —
[db.datasources.list](#mapbox-db-datasources-list) ·
[db.datasources.get](#mapbox-db-datasources-get) ·
[db.datasources.create](#mapbox-db-datasources-create) ·
[db.datasources.update-properties](#mapbox-db-datasources-update-properties) ·
[db.datasources.get-version](#mapbox-db-datasources-get-version) ·
[db.datasources.set-branch](#mapbox-db-datasources-set-branch) ·
[db.datasources.delete-branch](#mapbox-db-datasources-delete-branch) ·
[db.datasources.upload-status](#mapbox-db-datasources-upload-status) ·
[db.datasources.upload](#mapbox-db-datasources-upload) ·
[db.datasources.validate-geojson](#mapbox-db-datasources-validate-geojson)

**[Directions](#directions)** — [directions](#mapbox-directions)

**[Feedback](#feedback)** — [feedback.list](#mapbox-feedback-list) ·
[feedback.get](#mapbox-feedback-get) ·
[feedback.create](#mapbox-feedback-create)

**[Fonts](#fonts)** — [fonts.list](#mapbox-fonts-list) ·
[fonts.upload](#mapbox-fonts-upload) · [fonts.delete](#mapbox-fonts-delete)

**[Geocoder](#geocoder)** —
[geocoder.forward](#mapbox-geocoder-forward) ·
[geocoder.reverse](#mapbox-geocoder-reverse) ·
[geocoder.batch](#mapbox-geocoder-batch)

**[Isochrone](#isochrone)** — [isochrone](#mapbox-isochrone)

**[Map Match](#map-match)** — [map-match](#mapbox-map-match)

**[Matrix](#matrix)** — [matrix](#mapbox-matrix)

**[Places](#places)** — [places](#mapbox-places)

**[Report](#report)** — [report](#mapbox-report)

**[Search](#search)** — [search.forward](#mapbox-search-forward) ·
[search.reverse](#mapbox-search-reverse) ·
[search.category](#mapbox-search-category) ·
[search.list-category](#mapbox-search-list-category)

**[Sprites](#sprites)** — [sprites.get-json](#mapbox-sprites-get-json) ·
[sprites.upload](#mapbox-sprites-upload) ·
[sprites.upload-batch](#mapbox-sprites-upload-batch) ·
[sprites.delete](#mapbox-sprites-delete) ·
[sprites.delete-batch](#mapbox-sprites-delete-batch)

**[Static](#static)** — [static.get-image](#mapbox-static-get-image) ·
[static.get-tile](#mapbox-static-get-tile)

**[Styles](#styles)** — [styles.list](#mapbox-styles-list) ·
[styles.get](#mapbox-styles-get) · [styles.create](#mapbox-styles-create) ·
[styles.update](#mapbox-styles-update) ·
[styles.delete](#mapbox-styles-delete) ·
[styles.download](#mapbox-styles-download) ·
[styles.draft.get](#mapbox-styles-draft-get) ·
[styles.draft.update](#mapbox-styles-draft-update) ·
[styles.draft.delete](#mapbox-styles-draft-delete)

**[Tilesets](#tilesets)** —
[tilesets.list](#mapbox-tilesets-list) ·
[tilesets.get](#mapbox-tilesets-get) ·
[tilesets.create](#mapbox-tilesets-create) ·
[tilesets.update](#mapbox-tilesets-update) ·
[tilesets.delete](#mapbox-tilesets-delete) ·
[tilesets.get-recipe](#mapbox-tilesets-get-recipe) ·
[tilesets.update-recipe](#mapbox-tilesets-update-recipe) ·
[tilesets.delete-recipe](#mapbox-tilesets-delete-recipe) ·
[tilesets.validate-recipe](#mapbox-tilesets-validate-recipe) ·
[tilesets.quote-publish](#mapbox-tilesets-quote-publish) ·
[tilesets.publish](#mapbox-tilesets-publish) ·
[tilesets.list-jobs](#mapbox-tilesets-list-jobs) ·
[tilesets.list-account-jobs](#mapbox-tilesets-list-account-jobs) ·
[tilesets.get-job](#mapbox-tilesets-get-job) ·
[tilesets.get-tilejson](#mapbox-tilesets-get-tilejson) ·
[tilesets.get-tile](#mapbox-tilesets-get-tile) ·
[tilesets.get-mvt](#mapbox-tilesets-get-mvt) ·
[tilesets.query](#mapbox-tilesets-query)

**[Agent skills](#agent-skills)** —
[agent-skills.list](#mapbox-agent-skills-list) ·
[agent-skills.install](#mapbox-agent-skills-install) ·
[agent-skills.update](#mapbox-agent-skills-update) ·
[agent-skills.uninstall](#mapbox-agent-skills-uninstall)

**[Completion](#completion)** — [completion](#mapbox-completion)

**[Generate skills](#generate-skills)** —
[generate-skills](#mapbox-generate-skills)

**[MCP servers](#mcp-servers)** — [mcp.list](#mapbox-mcp-list) ·
[mcp.install](#mapbox-mcp-install)

**[Uninstall](#uninstall)** — [uninstall](#mapbox-uninstall)

**[Config](#config)** — [config.get](#mapbox-config-get) ·
[config.set](#mapbox-config-set) · [config.list](#mapbox-config-list) ·
[config.unset](#mapbox-config-unset)

**[History](#history)** — [history.list](#mapbox-history-list) ·
[history.show](#mapbox-history-show)

**[Commands](#commands)** — [commands.search](#mapbox-commands-search) ·
[commands.list](#mapbox-commands-list)

**[Doctor](#doctor)** — [doctor](#mapbox-doctor)

**[Usage](#usage)** — [usage](#mapbox-usage)

**[Workflows](#workflows)** — [workflow.list](#mapbox-workflow-list) ·
[workflow.show](#mapbox-workflow-show) ·
[workflow.install](#mapbox-workflow-install) ·
[workflow.uninstall](#mapbox-workflow-uninstall) ·
[workflow.run](#mapbox-workflow-run)

Then [Errors](#errors) — the shape a failure takes in each mode.

---

## Auth

Credentials live in `~/.mapbox`, one file per profile — or in whatever
directory `MAPBOX_CONFIG_DIR` names, when it is set.

All five commands take:

| Parameter | Effect |
| --- | --- |
| `--profile <name>` | Which credential file to act on. Default `default`. |
| `--output`, `-o` | `auto` \| `text` \| `json`. |

`login`, `logout` and `refresh` take `--dry-run` as well. `whoami` does not,
for the reason its own section gives. `profiles` takes `--profile` too, in
the sense that it parses — but doesn't honor it, since that command's whole
point is every stored profile at once; see its own section for why.

### `mapbox auth login`

Registers an OAuth client, opens the browser for the authorization code, and
exchanges it for a token.

#### Examples

```sh
mapbox auth login                    # default profile
mapbox auth login --profile work     # a second account, side by side
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Logged in as user.
Tip: export MAPBOX_USERNAME=user to skip
--username on each command.
```

</td><td>

```json
{"logged_in":true,"username":"user","profile":"default"}
```

</td></tr>
</table>

Progress, including the URL to visit if the browser does not open, goes to
stderr in both modes.

### `mapbox auth logout`

Deletes the stored credentials file for the profile.

#### Examples

```sh
mapbox auth logout
mapbox auth logout --profile work -o json
```

#### Outputs

Succeeds either way; the boolean says whether there was anything to delete.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Logged out successfully.
```

</td><td>

```json
{"logged_out":true,"profile":"default"}
```

</td></tr>
<tr><td>

```
Not currently logged in.
```

</td><td>

```json
{"logged_out":false,"profile":"scratch"}
```

</td></tr>
</table>

### `mapbox auth refresh`

Forces a token refresh regardless of expiry, under the per-profile credential
lock.

#### Examples

```sh
mapbox auth refresh
mapbox auth refresh --profile work --debug
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Token refreshed. The new token expires in 59 minutes.
```

</td><td>

```json
{"expires_at":1788276540,"profile":"default","refreshed":true}
```

</td></tr>
</table>

### `mapbox auth whoami`

Reports the token the *next* command will use and whose it is, which is not
always the login you remember making.

It reads the stored credentials without refreshing them, so asking who you
are cannot spend the single-use refresh token or wait on another
invocation's lock. A stored token already inside the five-minute refresh
window is therefore reported as expiring — the next real command is what
refreshes it.

#### Parameters

Everything reported below is read out of the token locally, and reading a
token cannot tell a revoked one from a live one: a revoked token still
carries a readable account and a future expiry.

| Parameter | Effect |
| --- | --- |
| `--verify` | Ask Mapbox about the token instead of only reading it. |

`--verify` adds a `Verified: TokenValid` line, and turns every other verdict
into a failure with a code of its own — `token_expired`, `token_revoked`,
`token_invalid`, `token_malformed` — so a script can tell a token that needs
re-issuing from one that was never a token at all. It is the only part of
this command that makes a request.

There is no `--dry-run`: the command reads the store and reports, and
`--verify` asks about a token rather than changing one.

#### Examples

```sh
mapbox auth whoami
mapbox auth whoami --profile work
mapbox auth whoami --verify
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Account:  user
Source:   mapbox auth login (profile `default`)
Token:    temporary (tk), expires in 59 minutes
```

</td><td>

```json
{"account":"user","env_var":null,"expires_at":1788276540,"profile":"default","source":"login","stored_login":"user","usage":"tk","verified":null}
```

</td></tr>
</table>

`MAPBOX_ACCESS_TOKEN` outranks a login, and the report names the source it
resolved rather than whichever it happened to read first. A `Login:` line
appears when there is a stored login that is not the one in use, and the
mismatch is warned about on stderr in both modes:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Account:  someone-else
Source:   MAPBOX_ACCESS_TOKEN (environment)
Token:    public (pk), no expiry
Login:    `user` stored under profile `default`, not in use
```

</td><td>

```json
{"account":"someone-else","env_var":"MAPBOX_ACCESS_TOKEN","expires_at":null,"profile":"default","source":"environment","stored_login":"user","usage":"pk","verified":null}
```

</td></tr>
</table>

With nothing to report it exits non-zero under the code
`not_authenticated`, so `mapbox auth whoami && …` means what it looks like:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: No Mapbox token available.
Fix: Run `mapbox auth login`, export MAPBOX_ACCESS_TOKEN, or pass `--token`.
Next: mapbox auth login
Docs: https://docs.mapbox.com/api/accounts/tokens/
```

</td><td>

```json
{"code":"not_authenticated","docs":["https://docs.mapbox.com/api/accounts/tokens/"],"fix":"Run `mapbox auth login`, export MAPBOX_ACCESS_TOKEN, or pass `--token`.","message":"No Mapbox token available.","next_actions":["mapbox auth login"]}
```

</td></tr>
</table>

### `mapbox auth profiles`

Lists every profile with credentials stored on disk — not just the one
`--profile` would select. `whoami` answers which token the *next* command
will use; this answers what is stored at all, for someone who has forgotten
which named profiles they have logged into.

Read-only, like `whoami`: it reads the stored credentials without
refreshing, so listing profiles cannot spend a single-use refresh token —
and it reads each one through a path that never creates or hardens the
config directory, so listing what exists is never the reason a directory
starts to exist or its permissions change. Unlike `whoami`, it never
resolves `--token` or the environment — a typed flag or
`MAPBOX_ACCESS_TOKEN` would outrank every stored profile for the *next*
command, but neither has anything to do with what is on disk.

**`--profile` from [the table above](#what-every-api-command-takes) is the
one exception on this page: this command does not honor it.** That table's
`--profile <name>` selects which single stored profile a command reads —
the opposite of this command's whole point, which is every one of them at
once. Typing it anyway parses (it is declared globally) but changes
nothing, so it is warned about on stderr rather than silently ignored.

An expired token reads as `expired`, not with the "check this machine's
clock" phrasing `whoami` uses for a token about to be used right now — a
stored profile may have been sitting untouched for weeks, where that
clock-skew guess would be wrong far more often than right.

#### Parameters

None. There is no `--dry-run`: the command only reads the store.

#### Examples

```sh
mapbox auth profiles

# --profile is warned about, not honored — see above
mapbox auth profiles --profile work
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
default  user       expires in 58 minutes
work     work-user
```

</td><td>

```json
[{"account":"user","expires_at":1790172530,"profile":"default"},{"account":"work-user","expires_at":null,"profile":"work"}]
```

</td></tr>
</table>

With nothing stored:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
No stored profiles. Run `mapbox auth login` to create one.
```

</td><td>

```json
[]
```

</td></tr>
</table>

---

## API command groups

55 operations across 10 command groups, plus six single-operation commands
with no group: `directions`, `isochrone`, `map-match`, `matrix`, `places`
and `report`.
Eight groups are generated from the OpenAPI specs vendored in `openapi/`;
`search`, `feedback` and the six single commands are the exceptions —
hand-authored specs versioned in this repo's own `custom-openapi/`, see
`custom-openapi/README.md`.

**A command group is not a spec file.** Which command group an operation belongs to is
decided per operation, by an `x-mapbox-cli-command` extension the sync
writes onto it, not by which file it was parsed from — so `sprites` is
five operations out of the styles spec, and `tilesets` is Tilesets API
v2's fifteen plus one each out of the raster-tiles, vector-tiles and
tilequery specs. Names that
used to be command groups — `maps`, `vectortiles`, `tilequery`,
`static-images` and `static-tiles` — are gone because their last operation
moved to `tilesets` or `static`.

| Command group | Operations |
| --- | --- |
| [`accounts`](#accounts) | **3** |
| [`db`](#db) | **8** |
| [`feedback`](#feedback) | **3** |
| [`fonts`](#fonts) | **3** |
| [`geocoder`](#geocoder) | **3** |
| [`search`](#search) | **4** |
| [`sprites`](#sprites) | **5** |
| [`static`](#static) | **2** |
| [`styles`](#styles) | **9** |
| [`tilesets`](#tilesets) | **18** |

The [Contents](#contents) list above names every one of the 64.

**Everything else the Mapbox specs describe is not here at all.** Not
hidden, not shipped as a command that refuses: absent from the spec content
this binary compiles against, or, for the datasources upload steps, filtered
out of it before any command is built (see below).
A maintainer-only decision record tracks which operations are enabled, and
the vendoring step that derives `openapi/` strips everything it does not
mark `enabled`. So an operation left out answers exactly as a mistyped
name does, and there is nothing in `--help`, `--schema` or this page to
suggest otherwise.

Three kinds of reason sit behind those decisions, and they are worth
telling apart:

- **No token can carry the scope.** `POST /oauth/register` refuses
  `fonts:metadata` and `tokens:write`, so a login can never obtain them.
  `src/spec.rs`'s `UNSUPPORTED_OPERATIONS` records which operations need
  one, and an entry comes off that list once the scope becomes
  registrable — nothing here can force that. `fonts:list` and
  `fonts:write` became registrable on 2026-09-08, which shipped
  `fonts list`, `fonts upload` and `fonts delete`; `styles:download`
  followed on 2026-09-30 and shipped `styles download`, and
  `user-feedback:write` on 2026-10-06 shipped `feedback create`.
- **Withheld deliberately.** `styles set-style-protected` unlocks a style
  for deletion — a live token holding `styles:protect` (which *is*
  registrable) can call it successfully, this CLI just declines to offer a
  one-line command with no confirmation for something that dangerous;
  a couple of `styles` operations are admin-only and gated by role rather
  than by scope — a normal login gets a bare 403 with no scope named, even
  for an account that belongs to Mapbox; `fonts get-model-asset` only needs `fonts:read`, already
  granted, but reaches a product surface nothing here can exercise — no
  reachable account has a model to fetch; the raster-tiles spec's
  `get-legacy-grid` and `get-legacy-tile` are the retired v1–v3 API, which
  cannot succeed with any token this CLI can hold; `db datasources`' three
  upload steps (start, send a part, commit) only work in order, with the
  upload id carried between them, so none is a command of its own;
  `db datasources upload` sends the start step with the whole file, which
  needs neither of the others. `WITHHELD_OPERATIONS` in
  `src/spec.rs` keeps the reasons next to the names.
- **Curated out of the spec itself.** `search`'s `suggest` and
  `retrieve/{id}` are in neither list — they were never written into
  `custom-openapi/search/openapi/search.yaml` to begin with, since both need
  a caller-managed `session_token` for a client-side autocomplete flow this
  CLI has no one-shot equivalent of. A reader following
  `UNSUPPORTED_OPERATIONS` or `WITHHELD_OPERATIONS` into `src/spec.rs` to
  ask why finds nothing about either name; the answer is in the spec file
  itself.

Both `src/spec.rs` lists still filter what reaches the command tree. For
most of what they name, the sync that derives `openapi/` already took the
operation out, so the list removes nothing. The datasources upload steps are
the exception: they stay in `openapi/` for their request shape, and
`WITHHELD_OPERATIONS` is what keeps them from being commands. The lists stay
because a later sync can re-enable an operation, and because the reason an
endpoint is unusable belongs beside the endpoint.

Several command groups also define a liveness probe, at the group's root or a
conventional health-check path. Those are for whatever monitors it
rather than for a caller, so none is a command — and none is in `openapi/`
either.

### What every API command takes

| Parameter | Effect |
| --- | --- |
| `--token`, `-t` | Access token. Falls back to `MAPBOX_ACCESS_TOKEN`, then stored credentials. |
| `--username`, `-u` | Fills `{username}`/`{owner}`/`{account}` path placeholders. Falls back to `MAPBOX_USERNAME`, then to the logged-in user — so it can be left off entirely once you are signed in. Examples below pass it anyway, to show where it lands. |
| `--use-login` | Ignore `MAPBOX_ACCESS_TOKEN`; use stored credentials. |
| `--profile <name>` | Which stored credentials to use. |
| `--output`, `-o` | `auto` \| `text` \| `json`. |
| `--id <value>` | On an API command that returns a list, print just the row with that `id` or `name`. Any other command rejects it. |
| `--quiet`, `-q` | Don't print the `mapbox · v<version>` banner, which goes to stderr and only when both stderr and stdout are a terminal, the note after a download, or a workflow step's details. Also `MAPBOX_QUIET`. |
| `--no-color` | Turn off color in help, errors and text output. Same as `NO_COLOR`; wins over `FORCE_COLOR`. |
| `--timeout <seconds>` | How long one request may take, connection included. Defaults to 60 seconds, or 900 for a body read from `--file` or from a `--data @<path>`/`@-`. Also `MAPBOX_TIMEOUT`. |

An operation with a request body takes `--data`/`-d` when that body is text
the caller types — JSON for most, a bare `true`/`false` for `star-file` —
and `--file <PATH>` when it is bytes: raw for `application/octet-stream` and
`image/svg+xml`, one repeatable part for `multipart/form-data`. Two
operations declare both and reject having both passed. Each command's own
**Parameters** below lists only what is specific to it.

`--data` does not have to carry the body itself. Following curl,
**`@<path>` reads a file and `@-` reads stdin**:

```sh
mapbox styles create --data @style.json
jq '.name = "Renamed"' style.json | mapbox styles update STYLE_ID --data @-
```

Only the first character decides, so `--data '{"contact":"a@b.example"}'` is
still the body it looks like. A body whose *first* character is a literal `@`
cannot be passed this way — curl has the same limitation, and it costs
nothing here because every operation that takes `--data` sends JSON, and `@`
is not valid JSON.

Three things worth knowing about the read forms:

- **The body is sent byte for byte.** The trailing newline a text editor
  leaves is insignificant to a JSON parser and is not stripped, because
  trimming a body the caller supplied would be the CLI editing what it was
  asked to send.
- **The timeout changes with it.** A typed `--data` is capped by the command
  line at a megabyte or so and gets the 60-second budget; `@<path>` and `@-`
  are unbounded and get the same 900 seconds `--file` does.
- **`@-` suppresses the confirmation on a delete.** Of the operations that
  take `--data`, only `mapbox sprites delete-batch` is a `DELETE`, and
  a question needs stdin to be a terminal — which a pipe is not. So piping a
  body into it sends it unasked, exactly as `< file` always did. Use
  `@<path>` rather than `@-` to keep the prompt, or pass `--yes` to say the
  answer deliberately.

A flag that stands for a true/false API parameter, such as `--steps` or
`--attribution`, sends `true` when given alone. Write `--flag=false` to send
`false`, which matters where the API defaults to `true` (`--attribution`,
`--logo`, `--autocomplete`, `--dedupe`, `--continue-straight` on driving
profiles). The `=` is required: `--flag false` leaves `false` as a separate
argument.

A command that changes something takes `--dry-run`, which prints the request
it would send, on stdout, and sends nothing. Which commands those are is not
a list anyone keeps: it is every `POST`, `PUT`, `PATCH` and `DELETE` — 15 of
the 41 operations — plus `auth login`, `auth logout`, `auth refresh` and
`generate-skills`. A read-only `GET` does not take it, so `mapbox styles
list --dry-run` is a usage error rather than a no-op. It rehearses
rather than describes: `--data` is parsed and every `--file` is read, so a
body that will not parse or a path that cannot be read fails under it too.
Like `--data`, it goes after the operation name.

Two shapes, one with almost nothing and one with most of it:

```sh
mapbox geocoder forward --q Helsinki

mapbox --use-login --profile work styles create --username user \
  --data '{"name":"My Style","version":8,"sources":{},"layers":[]}'
```

### How a response is rendered

Under `json` a response goes out as one compact line, untouched — indented
instead when `-o json` is asked for at a terminal, since then a person is
reading it.

`-o json` promises that everything on stdout is JSON. It does not promise how
many documents: a command with one result emits one, and a command that
*streams* emits one per line — JSON Lines. Which one you get is a property of
the command, not of the flag, the same way a command that answers with a PNG
answers with a PNG in every mode. There is no `-o jsonl`. No command streams
today; when one exists it will say so in its own section here, and every
command that does not stream will keep emitting exactly one document, which
the test suite checks on every run.

Under `text` it is rendered by shape, decided from the response itself
rather than from the spec:

| Response | Rendered as |
| --- | --- |
| An array of like objects | A table, one row each |
| One key holding an array of like objects | The same table — `{"icons":[…]}` is still a listing |
| A single object | A field list, one level of nesting flattened onto dotted keys |
| No body at all | A confirmation naming what happened — `Deleted <id>.`, or `{"ok":true,…}` |
| A `search`, `geocoder` or `tilesets query` `FeatureCollection` | A numbered list, one entry per feature — see the paragraph below |
| Anything else | Pretty-printed JSON — every other command group's GeoJSON, style documents and bare values lose their meaning in a table |

A table shows the columns most rows have, that vary, and that do not repeat
another column; identifiers keep their full width and everything else narrows
to fit. Underneath it says what it clipped and how to see one row whole.

`search`'s GeoJSON `FeatureCollection` is a deliberate exception to
"anything else": `forward`, `reverse` and `category` each return a list of
POIs meant to be scanned, so it renders — rather than staying JSON the way
most other command groups' GeoJSON does. Not as a table, though: a table's
column is one fixed width for every row, and a street address is exactly
the field that width can't be chosen for without clipping almost every one
of them to a few characters and an ellipsis. So it's a numbered list
instead — name, its POI category (or `feature_type` for a result with
none, e.g. an address) and distance on one line, the whole address on the
next, `longitude,latitude` on the one after that (the next thing a caller
usually wants a result for), never clipped:

```
1. Golden Gate Bridge (bridge, landmark) — 8710.3 km
   Golden Gate Bridge, Sausalito, California, United States
   -122.4783,37.8199

2. Kalve Coffee Golden Gate (café, coffee, coffee shop) — 91.3 km
   Ahtri tn 6, 10151 Tallinn, Estonia
   24.7454,59.437
```

`geocoder`'s and `tilesets query`'s `FeatureCollection`s render as a numbered list
for the same reason — see their own sections for the shape. The match is on
those three command-group names exactly, so another command group that answers with
GeoJSON keeps falling to pretty-printed JSON; its nesting is the information
a list or table would throw away. A feature whose properties give it nothing
to show falls the whole collection back to JSON rather than print a blank
numbered entry — a feature that also carries a geometry still keeps its
coordinate line, since the guard checks what the row ended up with, not the
properties directly. A conforming response never reaches that case:
`geocoder` requires `name`/`feature_type` on every feature, `tilesets query`
requires `tilequery.layer`.

Three of the nine command groups can answer with bytes — `static`,
`styles` (`download`) and `tilesets`. Those bypass `--output` in both modes:

<table>
<tr><th width="50%">Terminal — refuses</th><th width="50%">Redirected — raw bytes</th></tr>
<tr><td>

```
Error: Response is image/png (48213 bytes).
Refusing to write it to the terminal — redirect
it to a file, e.g. `... > out.png`.
```

</td><td>

```
$ mapbox static get-image … > map.png
$ file map.png
map.png: PNG image data, 600 x 400
```

</td></tr>
</table>

#### One page at a time

Several listings are paginated by the API, which returns one page and a
`Link` header naming the next. **The CLI says so rather than leaving the
result looking complete**, and names the flags that fetch the next page:

```
$ mapbox accounts list-tokens --username user --limit 2
ID                         NOTE            CREATED     USAGE
cmtoken00000000000000001a  CI deploy key   2026-09-04  sk
cmtoken00000000000000002b  Local dev       2026-09-03  pk

Tips:
  `-o json` for the response as the API sent it.
  To see one row: add `--id cmtoken00000000000000001a`
  More results: add `--limit 2 --start cmtoken00000000000000002b` for the next page.
```

Under `-o json` the same note is the only thing printed to stderr on a
success, and as the lone tip it takes the singular form:

```
$ mapbox accounts list-tokens --username user --limit 2 -o json > page1.json
Tip: More results: add `--limit 2 --start cmtoken00000000000000002b` for the next page.
```

The flags are derived from the response, not hardcoded: whatever the spec
calls an operation's paging parameters is what the line names. The access
token is never among them, even though the API echoes it back in that header.

Two details worth knowing:

- **The note goes to stderr in both modes**, including `-o json`. The result
  is just as partial there, and the API's own document cannot carry the fact
  without an envelope this CLI has promised not to add — so a `-o json`
  consumer reading stdout alone is unaffected, and one watching stderr is
  told. There is no `--all` yet; following the pages is the caller's job.
- **`--id` searches the page it was given.** On a paginated listing a miss
  means "not on this page", which is not the same as "does not exist", so
  the error says which and how to look further:

  ```
  Error: No row has the id `cmtoken00000000000000009z`.
  Fix: This is one page of results, so the id may be on a later one. Add
  `--start cmtoken00000000000000002b --limit 2` to search the next page.
  ```

### Waiting on the server

Five commands start or show work the server finishes after it answers.
Each can wait for that work to end, and each has its own default:

| Command | Default | Waits until |
| --- | --- | --- |
| `tilesets quote-publish` | waits | the quote is no longer `planning` |
| `tilesets publish` | doesn't wait | the job it started has `completed` set |
| `tilesets get-job` | doesn't wait | the job has `completed` set |
| `db datasources upload` | waits | the upload is `completed`, `failed` or `retry` |
| `db datasources upload-status` | doesn't wait | the upload is `completed`, `failed` or `retry` |

`--wait` waits, `--no-wait` doesn't, and `--wait-timeout <duration>` sets
how long to wait and implies `--wait`. A duration is seconds, like
`--timeout` takes, or a number with `s`, `m` or `h`: `90`, `90s`, `30m`,
`2h`. It defaults to 30m and can be at most 24h. `--no-wait` with either
of the others is a usage error. `--no-wait` still sends the whole file of
an upload; only the wait is skipped.

The wait starts once the server has answered the command's own request,
so an upload's transfer doesn't count against it. Between checks the CLI
waits as long as the server asks, through `retry_after_ms` in the answer
or else `Retry-After`, even when that is shorter than its own delays.
Without either, it waits 5s, then 10s, 20s, 40s and 60s from then on. Each
delay gets up to 20% more at random. One check is in flight at a time.
When the next delay would run past the time, a last check goes out 10s
before it ends, or at once with less left; not when the server asked for
that delay.

No answer, a 429 or a 5xx is checked again; after 5 such failures in a
row the wait stops with the last one's error. Any other failure ends the
wait at once. Either way the error's `next_actions` includes the command
that waits again, and when the work was already under way (an upload
committed, a job started), the message says so: running the command again
would repeat it.

Only the final state goes to stdout, so `-o json` prints one document
however many checks the wait took. Progress goes to stderr in both modes:
a line for each new state, with how long into the wait it came; the last
one is marked `✓`, or `✗` for a failed job or upload. Under `-o text` at a
terminal, a line below them is redrawn with how long the current state has
lasted and when the next check goes out; it is cleared when the wait ends
or is interrupted, and not drawn under an agent or with `--debug`. The
final state then goes to stdout, under `-o text` as a field list. A field
too nested for one, such as a finished job's `recipe` and `layer_stats`,
is named in a tip instead; `-o json` prints it. A command that doesn't
wait, or whose work had already ended, prints its one document as any
other command does.

```text
Waiting up to 30m for job ef3cny5rutnantsp4yomb5yl4. Stopping the wait leaves it running.
     5s  · queued
    39s  · processing
 1m 22s  ✓ success
```

When the time runs out, the command exits 1 with `wait_timeout`. Only the
wait has stopped: the server carries on. `next_actions` names the command
that checks on the work and waits again. Interrupting a wait leaves the
work running too.

A waited-on job that ends as `failed` or `superseded` exits 1 with
`job_failed`, and an upload that ends as `failed` or `retry` with
`upload_failed`. After a wait, the final state is printed first. Without a
wait, `get-job` and `upload-status` only report the state.

---

## Accounts

Mapbox Tokens API. Three operations; the three that write tokens need
`tokens:write`, which is not registrable.

### `mapbox accounts list-tokens`

Lists the access tokens for an account. Secret (`sk`) entries omit the
`token` string. Needs `tokens:read`.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--limit <n>` | How many to return. |
| `--start <id>` | Continue after this token id — the paging cursor. |
| `--sortby <created\|modified>` | Sort order. |
| `--usage <pk\|sk\|tk>` | Only tokens of that kind. |
| `--default` | Only the account's default token. |

Results are paginated. When more exist the CLI prints the `--start` value to
continue from — see [One page at a time](#one-page-at-a-time).

#### Examples

```sh
mapbox accounts list-tokens --username user
mapbox accounts list-tokens --username user --limit 2
mapbox accounts list-tokens --username user --usage sk --sortby created
mapbox accounts list-tokens --username user --id cmtoken00000000000000001a
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
ID                         CLIENT  CREATED     NOTE
cmtoken00000000000000001a  api     2026-06-10  CI token
cmtoken00000000000000002b  api     2026-06-05  Studio-crea…

Tips:
  Values are shortened to fit; `-o json` prints each row whole.
  To see one row: add --id cmtoken00000000000000001a
```

</td><td>

```json
[{"client":"api","created":"2026-06-10T09:10:53.850Z","default":false,"id":"cmtoken00000000000000001a","note":"CI token","scopes":["styles:read","fonts:read"],"usage":"pk"}]
```

</td></tr>
</table>

The API omits the `token` string from `sk` rows, so a secret token's string
never comes back at all. `pk` and `tk` rows do carry it, and a listing where
most rows have one — `--usage pk`, say — gets a `TOKEN` column, clipped to
the column width like any other value.

`--usage` and `--limit` together return an empty list from the API,
whatever the limit is:

```sh
mapbox accounts list-tokens --username user --usage pk            # 3 rows
mapbox accounts list-tokens --username user --usage pk --limit 10 # 0 rows
```

Same from `curl`, so it is the Tokens API rather than the CLI. Use one or
the other.

### `mapbox accounts retrieve-token`

Checks whether a token is valid and reports what it carries. The token being
checked is the one the command authenticates with, so this is "what am I
holding" rather than a lookup by id.

#### Examples

```sh
mapbox accounts retrieve-token
mapbox accounts retrieve-token --token pk.eyJ1Ijoi…
mapbox accounts retrieve-token --profile work -o json
```

#### Outputs

Always HTTP 200 — `code` carries the verdict: `TokenValid`,
`TokenMalformed`, `TokenInvalid`, `TokenExpired` or `TokenRevoked`.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
code           TokenValid
token.client   9f3c1ab2…7d40e6c8
token.created  2026-09-01T15:50:16.000Z
token.expires  2026-09-01T23:50:16.000Z
token.scopes   styles:tiles, styles:read, styles:write,
               styles:list, fonts:read, datasets:read…
               (+7 more)
token.usage    tk
token.user     user

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"code":"TokenValid","token":{"client":"9f3c1ab2…7d40e6c8","created":"2026-09-01T15:50:16.000Z","expires":"2026-09-01T23:50:16.000Z","scopes":["styles:tiles","styles:read","styles:write"],"usage":"tk","user":"user"}}
```

</td></tr>
</table>

The scope list is the thing worth reading here: a 403 from any other command
is usually a scope missing from this list.

### `mapbox accounts list-scopes`

Lists the token scopes the account may request. Needs `scopes:list`.

#### Examples

```sh
mapbox accounts list-scopes --username user
mapbox accounts list-scopes --username user --id styles:download
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
ID             DESCRIPTION
scopes:list    List all available scopes.
map:read       Read tilesets, tilestats, legac…
user:read      Read user profile information.
styles:read    Read styles.
styles:list    List styles.
```

</td><td>

```json
[{"description":"List all available scopes.","id":"scopes:list"},{"description":"Read styles.","id":"styles:read"}]
```

</td></tr>
</table>

What this lists is what the account is *allowed* to hold, which is not the
same as what the current token holds — `retrieve-token` answers that.

---
## DB

Commands for the
[Interlaken API](https://docs.mapbox.com/api/maps/interlaken/), under
`/db/v1/`. Today that is `datasources`, the data tilesets are built from,
typed `mapbox db datasources <command>`. Each upload
to a datasource makes a numbered version, and named branches point at
versions. A new datasource has no versions and no branches; an upload
writes to `main` unless it names another branch. Eight operations, and
`upload`, which sends the start step that is withheld as a command of its
own, see [above](#api-command-groups). `validate-geojson` is not an
operation: it checks a file before an upload, locally.

`list` needs `datasources:list`; `get`, `get-version` and `upload-status`
need `datasources:read`; `create`, `update-properties`, `set-branch` and
`delete-branch` need `datasources:write`; `upload` needs `datasources:read` and
`datasources:write`. `mapbox auth login` asks for all three, so anyone who
logged in before it did needs to run it again: the scope set is fixed when
the login client registers.

Unless a section says otherwise, the captures below were run live on
2026-12-08, with the account and ids replaced: `list`, `get` and
`get-version` with a token from `mapbox auth login`, the others with a secret token that has
`datasources:write`. They predate the move under `db`: the command names
the CLI prints in them were updated by hand, not re-captured.

### `mapbox db datasources list`

The datasources an account owns, one page at a time (see
[One page at a time](#one-page-at-a-time)).

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--limit <n>` | How many to return on this page. |
| `--start <cursor>` | The cursor the previous page's `More results` tip names. |

#### Examples

```sh
mapbox db datasources list --username user
mapbox db datasources list --username user --limit 1
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
ID
earthquakes
my-source

Tips:
  `-o json` for the response as the API sent it.
  To see one row: mapbox db datasources get <id>
```

</td><td>

```json
{"datasources":[{"id":"earthquakes","owner":"user"},{"id":"my-source","owner":"user"}]}
```

</td></tr>
</table>

With `--limit 1`, the page says there is more:

```
ID           OWNER
earthquakes  user

Tips:
  `-o json` for the response as the API sent it.
  To see one row: mapbox db datasources get <id>
  More results: add `--limit 1 --start OikKAfqAcMKAdvqAdEBlgGklARIidBE9Uhd00000` for the next page.
```

### `mapbox db datasources get`

A datasource, with the version each of its branches points at.

#### Parameters

`<id>` is the datasource's id, as `list` reports it.

#### Examples

```sh
mapbox db datasources get earthquakes --username user
```

#### Outputs

JSON, `-o text` pretty-printed and `-o json` on one line:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
{
  "branches": [
    {
      "name": "7n1k0nijxvqa",
      "version": "5321189478896780330"
    },
    {
      "name": "main",
      "version": "5321189478896780330"
    }
  ],
  "display_name": "earthquakes",
  "id": "earthquakes",
  "initial_version": "5321189478896780330",
  "owner": "user"
}
```

</td><td>

```json
{"branches":[{"name":"7n1k0nijxvqa","version":"5321189478896780330"},{"name":"main","version":"5321189478896780330"}],"display_name":"earthquakes","id":"earthquakes","initial_version":"5321189478896780330","owner":"user"}
```

</td></tr>
</table>

A datasource with no versions yet has no branches, and renders as a field
list instead:

```
branches         (none)
display_name     -
id               my-source
initial_version  -
owner            user

Tip: `-o json` for the response as the API sent it.
```

### `mapbox db datasources create`

Create an empty datasource. Requires `datasources:write`. Creating one at an
id that is already taken fails with 409.

#### Parameters

`<id>` is the new datasource's id.

`--data` is optional, a JSON object with any of these fields:

| Field | Effect |
| --- | --- |
| `fields` | Typed property columns, as `[{"name": "magnitude", "type": "double"}]`. |
| `display_name` | The name people see. |
| `detail_strategy` | Which features show at which zooms. Can only be set here, at creation. |

`--dry-run` prints the request without sending it.

#### Examples

```sh
mapbox db datasources create volcanoes --username user
mapbox db datasources create volcanoes --username user \
  --data '{"display_name": "Volcanoes", "fields": [{"name": "elevation", "type": "double"}]}'
```

#### Outputs

The second example with `-o json`; `-o text` renders it as a field list:

```json
{"display_name":"Volcanoes","id":"volcanoes","owner":"user"}
```

### `mapbox db datasources update-properties`

Set or clear a datasource's display name. It applies to the datasource as a
whole, not to a version, and changes no data. Requires `datasources:write`.

#### Parameters

`<id>` is the datasource's id.

`--data` is required: `{"display_name": "<name>"}` to set the name, 1 to 255
characters, or `{"display_name": null}` to clear it. Any other field is
rejected with 400.

`--dry-run` prints the request without sending it.

#### Examples

```sh
mapbox db datasources update-properties earthquakes --username user \
  --data '{"display_name": "Global earthquakes"}'
mapbox db datasources update-properties earthquakes --username user \
  --data '{"display_name": null}'
```

#### Outputs

The first example. Not captured live: the response is the API's documented
example.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
display_name  Global earthquakes
id            earthquakes
owner         user

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"display_name":"Global earthquakes","id":"earthquakes","owner":"user"}
```

</td></tr>
</table>

### `mapbox db datasources get-version`

One version of a datasource: its size, bounding box, geometry types, and
each field's type and value statistics.

#### Parameters

`<id>` is the datasource's id. `<version>` is the version's numeric id, as
`get` reports it for each branch.

#### Examples

```sh
mapbox db datasources get-version earthquakes 5321189478896780330 --username user
```

#### Outputs

JSON, `-o text` pretty-printed and `-o json` on one line. Trimmed to one of
the five fields, and that field's `values` to two of 100:

```json
{"bbox":[-179.94760131835938,-60.09590148925781,179.97779846191406,79.56510162353516],"created_at":"2026-10-27T09:03:07Z","detail_strategy":{"default":{"maxzoom":255,"minzoom":0},"rules":[]},"display_name":"earthquakes","feature_count":6107,"fields":[{"filterable":true,"max":8.1,"min":0.95,"name":"mag","null_count":0,"type":"double","values":[{"count":263,"value":1.1},{"count":245,"value":1.4}],"values_truncated":true}],"geometry_types":{"Point":6107},"id":"earthquakes","memo":"Uploaded 6107 features","owner":"user","parent_version":null,"total_size":1612404,"user_metadata":{},"version":"5321189478896780330"}
```

### `mapbox db datasources set-branch`

Point a branch at a version, creating the branch if it doesn't exist.
Requires `datasources:write`.

#### Parameters

`<id>` is the datasource's id. `<branch>` is the branch name: 1-64 lowercase
letters, digits, hyphens or underscores, with at least one non-digit.

`--data` names the version, as `{"version": "<version id>"}`.

`--dry-run` prints the request without sending it.

#### Examples

```sh
mapbox db datasources set-branch earthquakes staging --username user \
  --data '{"version": "5321189478896780330"}'
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
branch   staging
id       earthquakes
owner    user
version  5321189478896780330

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"branch":"staging","id":"earthquakes","owner":"user","version":"5321189478896780330"}
```

</td></tr>
</table>

Running it again with the same version changes nothing and answers the
same.

### `mapbox db datasources delete-branch`

Delete a branch. Requires `datasources:write`. Asks for confirmation at a
terminal, like every `DELETE`; `--yes` skips it.

#### Parameters

`<id>` is the datasource's id and `<branch>` the branch to delete. `main`
can't be deleted: the API answers 409 and leaves it in place.

`--dry-run` prints the request without sending it and without asking.

#### Examples

```sh
mapbox db datasources delete-branch earthquakes staging --username user
```

#### Outputs

The API answers 204 with no body, which the CLI reports as:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Deleted staging.
```

</td><td>

```json
{"command":"db datasources delete-branch","ok":true,"status":204}
```

</td></tr>
</table>

### `mapbox db datasources upload-status`

The state of one upload to a datasource. An upload is asynchronous: its
`status` moves on after the upload request has returned, and `version` is
there only once it is `completed`.

#### Parameters

`<id>` is the datasource's id. `<upload-id>` is the upload's id, returned
when the upload started.

`--wait` follows the upload until it is `completed`, `failed` or `retry`,
and `--wait-timeout <duration>` sets how long to, implying `--wait`.
`--no-wait`, the default, shows the upload as it is. Waited on, an upload
that ends as `failed` or `retry` exits with `upload_failed`. See
[Waiting on the server](#waiting-on-the-server).

#### Examples

```sh
mapbox db datasources upload-status volcanoes 3fa85f64-5717-4562-b3fc-2c963f66afa6 --username user
mapbox db datasources upload-status volcanoes 3fa85f64-5717-4562-b3fc-2c963f66afa6 --username user --wait
```

#### Outputs

The upload read here was started with the API directly: a two-point
GeoJSON file, sent in one request. Once `completed`:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
branch           main
created_at       2026-12-08T14:55:01.948Z
id               volcanoes
ingested_chunks  1
operation        append
owner            user
status           completed
total_chunks     1
updated_at       2026-12-08T14:55:04.956Z
upload_id        3fa85f64-5717-4562-b3fc-2c963f66afa6
upload_type      singlepart
version          6055659217625658335

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"branch":"main","created_at":"2026-12-08T14:55:01.948Z","id":"volcanoes","ingested_chunks":1,"operation":"append","owner":"user","status":"completed","total_chunks":1,"updated_at":"2026-12-08T14:55:04.956Z","upload_id":"3fa85f64-5717-4562-b3fc-2c963f66afa6","upload_type":"singlepart","version":"6055659217625658335"}
```

</td></tr>
</table>

Read straight after the upload started, `status` was `committed`,
`ingested_chunks` was 0, and there was no `version`.

### `mapbox db datasources upload`

Upload a file to a datasource, creating the datasource first if it doesn't
exist. Requires `datasources:read` and `datasources:write`.

A file of up to 100 MiB is sent in one request, which also commits the
upload. A larger one, up to 1024 MiB, goes up as a multipart upload: the
command starts it, sends the file in parts of 100 MiB, four at once, and
commits the parts once every one has arrived. `mapbox config set
upload-concurrency <n>` changes how many are sent at once, from 1 to 16.
`--singlepart` sends a file of up to 300 MiB in one request instead. A
file over 1024 MiB, or over 300 MiB with `--singlepart`, fails with
`file_too_large` before anything is sent.

The datasource itself has no such limit, so larger data can go up in
pieces of up to 1024 MiB:

- Split it between features. Line-delimited GeoJSON splits at any line
  break; a GeoJSON `FeatureCollection` has to become several, each whole.
  Compress each piece on its own.
- Upload each piece. `append`, the default operation, adds it to the
  branch. To replace the data, upload the first with
  `--operation overwrite`.
- Each upload moves the branch to a new version once it is ingested, which
  the command waits for unless given `--no-wait`. Until the last one is
  in, the branch holds part of the data.
- `append` doesn't skip features already there. If a piece fails, wait
  until `upload-status` says the pieces before it are `completed`, then
  wait longer, since the failed one may still have been committed and a
  large piece can take a while to ingest.
  Then compare the `feature_count` that `get-version` reports for the
  branch's version with the features sent, before sending anything again.

An upload the API refuses with a `4xx`, such as a `422` for a format it
can't ingest, ingested nothing. One that times out, loses its connection,
or gets a `5xx` or `409` may still have been committed, and without its
upload id there is no looking it up. With `append`, a second upload adds
the data twice, so its error says to check the datasource's branches with
`get` before running again; a new version appears only once the upload is
ingested, which can take a while for a large file. With `overwrite`,
running again is safe. If the file changes size while it is sent, the
command exits with the error code `file_changed`: a file that ran out
before all of it was sent ingested nothing; otherwise the upload was
committed with the bytes there were at the start.

A multipart upload ingests nothing until its commit, so any failure before
then leaves nothing to clean up, and running the command again starts a new
upload. A part that times out, loses its connection, or gets a `429` or
`5xx` is sent again, up to three times in all; a part refused with another
`4xx`, such as a `422` for a format the API can't read, ends the upload.
Before it is sent again, a part waits as long as the API asks, through
`retry_after_ms` in the answer or else `Retry-After`, as a wait's checks
do; without either, about 2 seconds, then 4. The other parts go on
meanwhile, though a waiting part keeps its place among those sent at once.
A part or commit told to wait more than a minute ends the upload, and the
error says how long the API asked for. A file that changes size while its
parts are sent is not committed. A commit that gets no answer is sent again
too; if it went through the first time, the API answers the second with a
`409`, and the command reads the upload's state instead. A commit that
still gets no answer may have gone through, so its error names the
`upload-status` command to check before running again.

Once the upload is committed, the command waits until the API has
ingested it: until its status is `completed`, `failed` or `retry`. An
upload that ends as `failed` or `retry`, whether at once or after the
wait, exits with the error code `upload_failed`. `--no-wait` returns once
the upload is committed, and `upload-status` reports on the ingestion.
See [Waiting on the server](#waiting-on-the-server).

The upload has 15 minutes, or longer for a file over about 110 MB: its
size at 1 Mbit/s. Each part of a multipart upload gets the time the parts
in flight together need at that rate, since they share the bandwidth. The
other requests have 60 seconds. `--timeout` sets all of them.

A login's token is refreshed during a long upload when it is about to
expire. A token from `--token` or `MAPBOX_ACCESS_TOKEN` is used as given.

#### Parameters

`<id>` is the datasource's id. `<file>` is the file to upload, up to
1024 MiB. Its format
is read from the file itself: GeoJSON or line-delimited GeoJSON,
gzip-compressed or not, or another common geospatial format such as KML,
GPX or FlatGeobuf.

| Parameter | Effect |
| --- | --- |
| `--operation <operation>` | `append`, the default, adds the data to the branch. `overwrite` replaces the branch's contents. |
| `--branch <branch>` | The branch to write to. Defaults to `main`. |
| `--singlepart` | Send the file in one request even if it is over 100 MiB, up to 300 MiB. |
| `--wait` | Wait until the upload is ingested. The default. |
| `--no-wait` | Return once the upload is committed. |
| `--wait-timeout <duration>` | How long to wait for the ingestion: `90`, `90s`, `30m`, `2h`. Default 30m, at most 24h. The file transfer doesn't count. |

`--dry-run` prints every request the upload would send without sending
any, up to the upload itself: for a multipart upload, its start, each part
with the bytes it carries, and the commit, with `UPLOAD_ID` in place of the
id the start would return. The status checks of the wait after it are not
listed.

#### Examples

```sh
mapbox db datasources upload earthquakes earthquakes.geojson --username user
mapbox db datasources upload earthquakes earthquakes.geojson.gz --username user \
  --operation overwrite --branch staging
```

#### Outputs

Not captured live. Progress goes to stderr, after a line saying the
datasource was created if it was:

```text
Created datasource earthquakes.
Uploading earthquakes.geojson (0.3 MiB)
Uploaded 0.3 MiB in 0.0s
```

A multipart upload's line also says how many parts it is sent in, and how
many at once. On a terminal, a line below it is redrawn with how much has
been sent, then how long the API has been committing it, and cleared when
the request ends. Not when the command runs in the background or under an
AI coding agent, nor in an editor's terminal it can't tell apart from one.

The `Uploaded` line is always printed. An upload that took a second or
more also gets its average rate, such as
`Uploaded 1000.0 MiB in 25.0s · 40.0 MiB/s`.

The upload's last state goes to stdout: the ingested upload, or with
`--no-wait` the upload's answer. Progress goes to stderr, and `-o text`
renders the state as a field list. In the API's documented shapes:

```json
{"upload_id":"3fa85f64-5717-4562-b3fc-2c963f66afa6","owner":"user","id":"earthquakes","branch":"main","version":"799472732836488995","status":"completed"}
```

With `--no-wait`:

```json
{"upload_id":"3fa85f64-5717-4562-b3fc-2c963f66afa6","owner":"user","id":"earthquakes","upload_type":"singlepart","operation":"append","branch":"main","status":"committed"}
```

### `mapbox db datasources validate-geojson`

Check GeoJSON before uploading it, and stop at the first invalid feature.
It runs locally: no token, no request.

An upload does not fail on a feature the API cannot ingest: the API drops it
and adds a `DW1xx` warning to the upload. This tells you before you upload.
It does not predict the features the API repairs (`DW2xx`) or the
properties it changes (`DW3xx`).

The input is what the API reads as GeoJSON: one GeoJSON text (a
FeatureCollection, a Feature or a geometry), or line-delimited GeoJSON,
with one per line. Either may be gzip-compressed. Gzip is detected from the
data, as the API detects it. Empty input, and gzip that does not
decompress, are invalid, because the API rejects them. Data after the last
gzip member counts as gzip that does not decompress.

Line-delimited input is read a line at a time, but one GeoJSON text is held
in memory whole, as parsed JSON, which takes many times its size: a 99 MB
FeatureCollection of a million points peaked at 1.7 GB, and the same
features one per line at 19 MB. To check a large FeatureCollection, stream
its features to stdin one per line; only the features are checked then, not
the FeatureCollection around them. `jq -c '.features[]'` holds the whole
file too; its `--stream` form does not:

```sh
jq -cn --stream 'fromstream(2|truncate_stream(inputs | select(.[0][0] == "features")))' big.geojson \
  | mapbox db datasources validate-geojson
```

If the first line is not JSON on its own, the whole input is read as one
text, so line-delimited input with a broken first line is held whole too. A
path has to be a regular file: to check a stream, pipe it to stdin.

Each feature is checked against [RFC 7946](https://www.rfc-editor.org/rfc/rfc7946):
- its `type` is `"Feature"`;
- its `geometry` is a geometry or `null`;
- its `properties` is an object or `null`;
- its `id`, if it has one, is a string or a number.

Each geometry is checked too:
- a position has 2 or more numbers;
- a LineString has 2 or more positions;
- a Polygon's linear rings have 4 or more positions, and the last is the
  same as the first, compared as parsed numbers with no tolerance;
- a GeometryCollection has a `geometries` array.

It does not check winding order, which RFC 7946 says a parser SHOULD NOT
reject on, coordinate ranges, `bbox`, the members RFC 7946 §7.1 rules out
(such as `coordinates` on a Feature), anything inside `properties`, or
members RFC 7946 does not define.

Where neither RFC 7946 nor the API says, nothing is reported:
- a geometry on its own is a GeoJSON text, and counts as one feature;
- empty `coordinates` pass, since RFC 7946 lets a reader take them as a
  null geometry. That is a geometry's own `coordinates`: a position, line
  or linear ring inside them is held to the rules above, but a polygon in a
  MultiPolygon may have no rings, since RFC 7946 sets no minimum for them;
- blank lines pass;
- any line may be any GeoJSON text, a FeatureCollection included;
- the input may be an RFC 8142 sequence, with a record separator before
  each text;
- a byte order mark is ignored.

A lone `\r` does not end a line. JSON past the parser's limits cannot be
read, and is invalid: a number out of a 64-bit float's range, nesting 128 or
more levels deep, or a lone surrogate in a `\u` escape. RFC 8259 lets a
parser limit numbers and nesting, and leaves lone surrogates to it.

#### Parameters

`[FILE]` is the GeoJSON to check, plain or gzip-compressed. Leave it out, or
pass `-`, to read stdin.

#### Examples

```sh
mapbox db datasources validate-geojson earthquakes.geojson
mapbox db datasources validate-geojson earthquakes.geojson.gz
jq -c '.features[]' earthquakes.geojson | mapbox db datasources validate-geojson
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Valid: 2 features.
```

</td><td>

```json
{"feature_count":2,"valid":true}
```

</td></tr>
</table>

An invalid feature fails with `invalid_geojson` and exit code 1. Its index
counts from 0 across the whole input, and line-delimited input also names
the line:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: Feature 2 (line 3) is invalid: Polygon: a linear ring does not end where it starts (RFC 7946 §3.1.6).
```

</td><td>

```json
{"code":"invalid_geojson","message":"Feature 2 (line 3) is invalid: Polygon: a linear ring does not end where it starts (RFC 7946 §3.1.6)."}
```

</td></tr>
</table>

Malformed JSON has no feature index. It is reported by line and column;
in line-delimited input, by line and the column within it; and in an
RFC 8142 sequence, by record and the line and column within it.

---
## Directions

Turn-by-turn routes between 2-25 waypoints, for driving (with or without
live traffic), walking, or cycling. Curated by hand down to the parameters
documented at docs.mapbox.com/api/navigation/directions — see
`custom-openapi/README.md` for why this command group doesn't come from the
vendored specs the way most others do. The ~30 electric-vehicle-routing
parameters (`engine=electric` and everything under it) are deliberately not
here: those describe a vehicle's charging curve down to the watt, which is
data an integration passes in from a vehicle profile, not something to
hand-type as CLI flags.

### `mapbox directions`

A route between 2-25 waypoints, in the order given — a route through fixed
stops, not a traveling-salesman solve. No subcommand: this API has one
operation, so there's nothing a second word would disambiguate — the same
reason `mapbox usage` has none either.

#### Parameters

`<routing-profile>` and `<coordinates>` (both positional) are required.
`<routing-profile>` is sent exactly as typed, not checked against a fixed
list: `mapbox/driving-traffic`, `mapbox/driving`, `mapbox/walking` and
`mapbox/cycling` are documented, but some accounts (OEM agreements, mainly)
have additional profiles of their own that were never published — the API
is the authority on whether a value is valid, not this page. `<coordinates>`
is 2-25 `{longitude},{latitude}` pairs, semicolon-separated.

| Parameter | Effect |
| --- | --- |
| `--alternatives` | Return up to 2 alternative routes alongside the primary one. |
| `--annotations <fields>` | Segment-level metadata per leg, comma-separated (`distance`, `duration`, `speed`, `congestion`, `congestion_numeric`, `maxspeed`, `closure`, `state_of_charge`). Requires `--overview full`. |
| `--avoid-maneuver-radius <1-1000>` | Meters around the start to avoid a significant maneuver within. |
| `--bearings <angle,degrees;...>` | Filter road segments by direction of travel, one entry per coordinate. |
| `--layers <int;...>` | A road layer (Z-order) per waypoint, for multi-level roads. |
| `--continue-straight` | Keep going straight at an intermediate waypoint rather than u-turning back to it. Already the default on `mapbox/driving` and `mapbox/driving-traffic`; `--continue-straight=false` turns it off there. |
| `--exclude <types>` | Road types or `point(lon lat)` values to route around, comma-separated (`motorway`, `toll`, `ferry`, `unpaved`, `cash_only_tolls`, `country_border`, `state_border`, `tunnel`). |
| `--geometries <geojson\|polyline\|polyline6>` | Route geometry format. Defaults to `polyline`. |
| `--include <types>` | Special road types to allow, comma-separated (`hov2`, `hov3`, `hot`). |
| `--overview <full\|simplified\|false>` | Geometry detail level. Defaults to `simplified`. |
| `--radiuses <meters\|unlimited;...>` | Max snap distance to the road network, one per coordinate. |
| `--approaches <unrestricted\|curb;...>` | Which side of the road to approach each waypoint from. |
| `--steps` | Return turn-by-turn instructions. Several flags below only take effect with this set. |
| `--banner-instructions` | Return banner objects for display. Requires `--steps`. |
| `--language <tag>` | Instruction language. Defaults to `en`. Requires `--steps`. |
| `--roundabout-exits` | Separate entry/exit instructions for a roundabout. Requires `--steps`. |
| `--voice-instructions` | Return SSML-marked voice guidance. Requires `--steps`. |
| `--voice-units <imperial\|british_imperial\|metric>` | Requires `--steps` and `--voice-instructions`. |
| `--waypoints <indices>` | Which coordinates get their own arrival instruction — must include `0` and the last index. Requires `--steps`. |
| `--waypoints-per-route` | Nest each route's waypoints under that route object instead of once at the top level. |
| `--waypoint-names <names;...>` | A name per waypoint for its arrival instruction. Requires `--steps`. |
| `--waypoint-targets <lon,lat;...>` | A drop-off point per waypoint, when it differs from the routed-to coordinate. Requires `--steps`. |
| `--notifications <all\|none>` | Whether to return route notification/warning metadata. |
| `--alley-bias <-1..1>` | `mapbox/driving` only. |
| `--arrive-by <ISO 8601>` | `mapbox/driving` only. |
| `--depart-at <ISO 8601>` | `mapbox/driving` and `mapbox/driving-traffic`. |
| `--max-height <0-10>` / `--max-width <0-10>` / `--max-weight <0-100>` | `mapbox/driving` and `mapbox/driving-traffic`. Meters, meters, metric tons. |
| `--snapping-include-closures <bool;...>` / `--snapping-include-static-closures <bool;...>` | `true` or `false` per coordinate, semicolon-separated; an empty entry skips one. `mapbox/driving-traffic` only. |
| `--walking-speed <0.14-6.94>` / `--walkway-bias <-1..1>` | `mapbox/walking` only. |

#### Examples

```sh
mapbox directions mapbox/driving "-122.42,37.78;-122.45,37.91"
mapbox directions mapbox/walking "-122.42,37.78;-122.43,37.79" \
  --steps --geometries geojson --overview full --annotations distance,duration
```

The negative longitude is not treated as a flag here, even without `--`
before it — `coordinates` is one of the parameters this CLI recognizes a
leading `-` on and lets through, the same way `search`'s `--proximity` and
`--bbox` already do (see `HYPHEN_LEADING_VALUE_PARAMS` in `src/main.rs`).

#### Outputs

Captured live against `mapbox/driving` between two San Francisco points.
`routes`/`legs`/`waypoints` are nested arrays of objects, which
`output::emit`'s text mode has no bespoke summary for (unlike the GeoJSON
`FeatureCollection` responses `search` and `geocoder` return) — both modes
print the same JSON, `-o text` pretty-printed and `-o json` on one line:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```json
{
  "code": "Ok",
  "routes": [
    {
      "distance": 26966.74,
      "duration": 2552.258,
      "geometry": "{{qeFvdejVqdChZ…",
      "legs": [
        {
          "distance": 26966.74,
          "duration": 2552.258,
          "steps": [],
          "summary": "US 101 North, Paradise Drive",
          "weight": 3068.861
        }
      ],
      "weight": 3068.861,
      "weight_name": "auto"
    }
  ],
  "uuid": "…",
  "waypoints": [
    { "distance": 11.034, "location": [-122.420122, 37.779978], "name": "US 101 North" },
    { "distance": 1820.457, "location": [-122.453429, 37.893872], "name": "" }
  ]
}
```

</td><td>

```json
{"code":"Ok","routes":[{"distance":26966.74,"duration":2552.258,"geometry":"{{qeFvdejVqdChZ…","legs":[{"distance":26966.74,"duration":2552.258,"steps":[],"summary":"US 101 North, Paradise Drive","weight":3068.861}],"weight":3068.861,"weight_name":"auto"}],"uuid":"…","waypoints":[{"distance":11.034,"location":[-122.420122,37.779978],"name":"US 101 North"},{"distance":1820.457,"location":[-122.453429,37.893872],"name":""}]}
```

</td></tr>
</table>

Both trimmed to one leg for length — the real response also carries
`admins` (administrative boundaries traversed) and `notifications` (three
tunnel alerts, on this particular route) per leg.

---
## Feedback

Feedback that end users submit from apps built with Mapbox, through the
Feedback Agent — filterable, sortable, and paginated. Curated by
hand down to the parameters documented at docs.mapbox.com/api/feedback —
see `custom-openapi/README.md` for why this command group doesn't come from
the vendored specs the way most others do.

`list` and `get` need `user-feedback:read` and `create` needs
`user-feedback:write`; `mapbox auth login` asks for both. A login from
before `create` shipped lacks the write scope, so log in again to use it.

### `mapbox feedback list`

Every feedback item on the account, oldest received first by default.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--feedback-id <id>` | Limit to one feedback id. |
| `--after <cursor>` | Page forward from a previous response's `end_cursor`. |
| `--limit <n>` | Maximum items to return, up to 1000. |
| `--sort-by <received_at\|created_at\|updated_at>` | Which timestamp to sort by. Defaults to `received_at`. |
| `--order <asc\|desc>` | Sort direction. Defaults to `asc`. |
| `--status <status>` | Limit to one status: `received`, `fixed`, `reviewed` or `out_of_scope`. |
| `--category <category>` | Limit to one feedback category. Account-specific, no fixed list. |
| `--search <text>` | A phrase to match against feedback text. |
| `--trace-id <id>` | Limit to one trace id, as provided by the app that submitted the feedback. |
| `--created-before` / `--created-after <ISO 8601>` | Window on when the end user created the item. |
| `--received-before` / `--received-after <ISO 8601>` | Window on when Mapbox received it. |
| `--updated-before` / `--updated-after <ISO 8601>` | Window on when it was last updated. |

#### Examples

```sh
mapbox feedback list --limit 5
mapbox feedback list --status received --category positioning_issue
```

#### Outputs

Captured live, two items:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```json
{
  "items": [
    {
      "id": "01a06d61-17e4-74aa-b824-13baaf272670",
      "status": "received",
      "category": "positioning_issue",
      "feedback": "This is a test feedback. …",
      "location": { "lat": 0, "lon": 0 },
      "received_at": "2026-09-04T17:04:34.818Z"
    },
    {
      "id": "01a06d61-77cc-7649-8db6-5beb2de0278d",
      "status": "received",
      "category": "application_issue",
      "feedback": "This is a test feedback. …",
      "location": {
        "lat": 37.779238,
        "lon": -122.419359,
        "place_name": "400 Van Ness Avenue, San Francisco, California 94103, United States"
      },
      "received_at": "2026-09-04T17:04:59.466Z"
    }
  ],
  "has_after": true,
  "has_before": false,
  "start_cursor": "…",
  "end_cursor": "…"
}
```

</td><td>

```json
{"items":[{"id":"01a06d61-17e4-74aa-b824-13baaf272670","status":"received","category":"positioning_issue","feedback":"This is a test feedback. …","location":{"lat":0,"lon":0},"received_at":"2026-09-04T17:04:34.818Z"},{"id":"01a06d61-77cc-7649-8db6-5beb2de0278d","status":"received","category":"application_issue","feedback":"This is a test feedback. …","location":{"lat":37.779238,"lon":-122.419359,"place_name":"400 Van Ness Avenue, San Francisco, California 94103, United States"},"received_at":"2026-09-04T17:04:59.466Z"}],"has_after":true,"has_before":false,"start_cursor":"…","end_cursor":"…"}
```

</td></tr>
</table>

Neither output mode has a bespoke rendering for this response — it isn't
GeoJSON — so both print the same JSON, `-o text` pretty-printed and `-o
json` on one line. Feedback text trimmed and `created_at`/`updated_at`/
`has_screenshot` dropped per item, for length; the real response carries
them too.

### `mapbox feedback get`

One feedback item by id.

#### Parameters

`<feedback-id>` (positional) is required.

#### Examples

```sh
mapbox feedback get 01a06d61-17e4-74aa-b824-13baaf272670
```

#### Outputs

Captured live, the same item `list` returned above — a single object this
time, not wrapped in `items`:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```json
{
  "id": "01a06d61-17e4-74aa-b824-13baaf272670",
  "status": "received",
  "category": "positioning_issue",
  "feedback": "This is a test feedback. …",
  "location": { "lat": 0, "lon": 0 },
  "received_at": "2026-09-04T17:04:34.818Z"
}
```

</td><td>

```json
{"id":"01a06d61-17e4-74aa-b824-13baaf272670","status":"received","category":"positioning_issue","feedback":"This is a test feedback. …","location":{"lat":0,"lon":0},"received_at":"2026-09-04T17:04:34.818Z"}
```

</td></tr>
</table>

Same trimming as `list` above.

### `mapbox feedback create`

Submits one feedback item, filed under the account that owns the token.
It goes to Mapbox's review queue, and the API has no way to delete it, so
check the body with `--dry-run` first.

#### Parameters

The body is JSON. The four required fields are also flags; everything
else goes through `--data` (a string, `@<path>` or `@-`). Flags and
`--data` combine, and a flag wins over the same field in `--data`.

| Field | Effect |
| --- | --- |
| `--feedback` (required) | The text of the feedback. |
| `--lat`, `--lon` | The place the feedback is about. The API requires both, so each defaults to `0` when neither the flag nor `--data` sets it — the Feedback API team's advice for feedback with no place, until the pair becomes optional. |
| `--category` (required) | Any string. It isn't checked against a list; `feedback list` shows the ones already in use. |
| `id` | A UUID. Generated when omitted. Send your own to make a retry safe: a second request with the same id gets a 400 `Feedback with id … already exists.` rather than a duplicate. |
| `feature` | A GeoJSON Feature the feedback is about, coordinates in `[lon, lat]` order. |
| `screenshot` | A PNG or JPEG as a data URI (`data:image/png;base64,…`), not bare base64. |

`trace_id` can't be set here: the API drops it, and an item created this
way has `trace_id: null`. The new item is readable with `get` at once; it
can take a minute or so to show up in `list`.

#### Examples

```sh
mapbox feedback create --dry-run --data @feedback.json
mapbox feedback create --feedback "Test from mapbox-cli development (feedback create). Please ignore." --lat 60.1699 --lon 24.9384 --category general
mapbox feedback create --data '{"id":"77bf502a-026a-460b-a3d1-56a604465a7d"}' --feedback "…" --lat 60.1699 --lon 24.9384 --category general
```

#### Outputs

Captured live on 2026-10-02. `place_name` is filled in by the API from
`lat`/`lon`:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```text
category             general
created_at           2026-10-02T11:59:35.969Z
feedback             Test from mapbox-cli development (feedback create). Please ignore.
has_screenshot       no
id                   77bf502a-026a-460b-a3d1-56a604465a7d
location.lat         60.1699
location.lon         24.9384
location.place_name  Mannerheimintie 20b, 00100 Helsinki, Finland
received_at          2026-10-02T11:59:35.969Z
status               received
updated_at           2026-10-02T11:59:35.969Z
```

</td><td>

```json
{"category":"general","created_at":"2026-10-02T11:59:35.969Z","feedback":"Test from mapbox-cli development (feedback create). Please ignore.","has_screenshot":false,"id":"77bf502a-026a-460b-a3d1-56a604465a7d","location":{"lat":60.1699,"lon":24.9384,"place_name":"Mannerheimintie 20b, 00100 Helsinki, Finland"},"received_at":"2026-10-02T11:59:35.969Z","status":"received","updated_at":"2026-10-02T11:59:35.969Z"}
```

</td></tr>
</table>

A token without `user-feedback:write` gets a 403 naming the scope. For a
login, the fix is `mapbox auth login` again; for a token passed with
`--token` or `MAPBOX_ACCESS_TOKEN`, it is adding the scope to that token.

---
## Fonts

The fonts an account owns. Three operations.

All three need `fonts:list` or `fonts:write`, which became registrable
on 2026-09-08. All three were run live on 2026-09-08 with a token
from `mapbox auth login` — a round trip: uploaded, listed, deleted — and
this page's captures below are that run. Anyone who ran `mapbox auth login`
before this release needs to run it again: the scope set is fixed when the
login client registers, so a refreshed token cannot pick up a scope added
afterward.

### `mapbox fonts list`

The font faces an account owns. Cached: a font just uploaded may not appear
for some window afterward, per the API's own `Cache-Control`.

#### Examples

```sh
mapbox fonts list --username user
mapbox fonts list --username user -o json
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
[
  "Open Sans Regular"
]
```

</td><td>

```json
["Open Sans Regular"]
```

</td></tr>
</table>

An account with nothing uploaded:

```
(none)

Tip: `-o json` for the response as the API sent it.
```

### `mapbox fonts upload`

Upload a font face. Requires `fonts:write`.

#### Parameters

`--file` is the font's own bytes (`.ttf`, `.otf`, or similar), sent raw —
not JSON, not multipart. Roughly 30MB is the API's own limit.

`--dry-run` reads the file to confirm it exists and is readable, and prints
the request it would send, without uploading anything.

#### Examples

```sh
mapbox fonts upload --file "./Open Sans Regular.ttf" --username user
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
family_name  Open Sans
hash         0000000000000000000000000000000000000a
owner        user
style_name   Regular
visibility   private
```

</td><td>

```json
{"family_name":"Open Sans","hash":"0000000000000000000000000000000000000a","owner":"user","style_name":"Regular","visibility":"private"}
```

</td></tr>
</table>

Uploading again — same account, same face — succeeds the same way rather
than conflicting; the second upload replaces the first.

### `mapbox fonts delete`

Delete a font face. Requires `fonts:write`. Asks for confirmation at a
terminal, like every `DELETE`; `--yes` skips it.

#### Parameters

`<face>` is the full face name, family and style together — the same
spelling `fonts list` reports.

`--dry-run` prints the request without sending it and without asking.

#### Examples

```sh
mapbox fonts delete "Open Sans Regular" --username user
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Deleted Open Sans Regular.
```

</td><td>

```json
{"command":"fonts delete","ok":true,"status":204}
```

</td></tr>
</table>

Returns 204 whether or not the font existed, so a second delete of the same
face answers exactly the same way — there is nothing in the response body
to tell the two apart.

## Geocoder

Places to coordinates and back. Geocoding v6.

All three return GeoJSON, rendered as a numbered list under `-o text` —
name and feature type on one line, the full address on the next,
`longitude,latitude` on the one after that (the next thing a caller
usually wants a result for), never clipped. The response's `attribution`,
the terms the results come under, follows the list — once under `batch`'s
whole result rather than once under each of up to fifty identical copies.
`batch` gets one such list per query, under a `Query N:` header — omitted
when the batch held a single query, since there is nothing to tell it apart
from.

### `mapbox geocoder forward`

Looks up a location from search text, and returns its standardized address,
geographic context and coordinates.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--q <text>` | The search string. |
| `--limit <n>` | How many results. Default 5, max 10. |
| `--country <codes>` | ISO 3166-1 alpha-2, comma-separated. |
| `--types <types>` | `address`, `place`, `postcode`, `poi`, … |
| `--proximity <lon,lat>` | Bias results towards a point. |
| `--bbox <minlon,minlat,maxlon,maxlat>` | Restrict to a box. |
| `--language <tag>` | IETF language tag. |
| `--autocomplete` | Partial-input matching. On by default; `--autocomplete=false` turns it off. |
| `--worldview <code>` | Which country's view of disputed borders. |
| `--permanent` | The result may be stored. Billed differently. |
| `--format <format>` | `geojson` (default), or `v5` for the older response shape. |
| `--entrances` | Include the building entrances of address features. Public Preview. |

Structured input is an alternative to `--q`: `--address-number`,
`--street`, `--place`, `--region`, `--postcode`, `--locality`,
`--neighborhood`, `--address-line1`, `--block`. Do not combine them with
`--q`.

#### Examples

```sh
mapbox geocoder forward --q Helsinki --limit 1
mapbox geocoder forward --q "1600 Pennsylvania Ave" --country us --types address
mapbox geocoder forward --street "Kaivokatu" --place Helsinki --country fi
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
1. Helsinki (place)
   Helsinki, Uusimaa, Finland
   24.941822,60.167507

NOTICE: © 2026 Mapbox and its suppliers. All rights reserved. This response and the information it contains may not be retained.

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"type":"FeatureCollection","attribution":"NOTICE: © 2026 Mapbox and its suppliers. All rights reserved. This response and the information it contains may not be retained.","features":[{"geometry":{"coordinates":[24.941822,60.167507],"type":"Point"},"properties":{"name":"Helsinki","feature_type":"place","full_address":"Helsinki, Uusimaa, Finland"}}]}
```

</td></tr>
</table>

### `mapbox geocoder reverse`

Looks up the features at a pair of coordinates.

#### Parameters

`--longitude` and `--latitude` are required. `--limit`, `--types`,
`--country`, `--language`, `--worldview` and `--permanent` narrow the result
the same way they do for forward geocoding.

#### Examples

```sh
mapbox geocoder reverse --longitude 24.94 --latitude 60.16
mapbox geocoder reverse --longitude -74.0 --latitude 40.7 --types address
```

A negative coordinate is a value, not a flag. That took a fix — clap read
`-74.0` as a cluster of short options and rejected the command, which made
every coordinate west of Greenwich unusable.

#### Outputs

The same numbered list as forward geocoding.

### `mapbox geocoder batch`

Up to 50 forward or reverse queries in one request. Each query is an object
in a JSON array, with what would have been query parameters as its fields.

#### Parameters

`--data`/`-d` carries the array. `--permanent` applies to the whole batch.

#### Examples

```sh
mapbox geocoder batch -d '[
  {"types":["place"],"q":"Helsinki"},
  {"types":["place"],"q":"Tampere"},
  {"longitude":24.94,"latitude":60.16}
]'
```

#### Outputs

A `batch` array, one entry per query, in the order sent. Under `-o text`
each query's results render as their own numbered list, same as
`forward`/`reverse`, under a `Query N:` header — dropped
when there is only one query, where the header names the only thing on
screen:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Query 1:
1. Helsinki (place)
   Helsinki, Uusimaa, Finland
   24.941822,60.167507

Query 2:
1. Tampere (place)
   Tampere, Pirkanmaa, Finland
   23.757025,61.4981

NOTICE: © 2026 Mapbox and its suppliers. All rights reserved. This response and the information it contains may not be retained.

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"batch":[{"type":"FeatureCollection","features":[…],"attribution":"NOTICE: …"},{"type":"FeatureCollection","features":[…],"attribution":"NOTICE: …"}]}
```

</td></tr>
</table>

Every entry carries its own `attribution` and it is always the same notice,
so it is printed once under the whole batch. Two that genuinely differed
would both be shown.

A query malformed enough that its own list can't be built falls the whole
batch back to pretty-printed JSON, same as one broken feature does for a
single query.

---
## Isochrone

How far you can get from a point in a given time or distance, for driving
(with or without live traffic), walking, or cycling. Curated by hand down to
the parameters documented at docs.mapbox.com/api/navigation/isochrone — see
`custom-openapi/README.md` for why this command group doesn't come from the
vendored specs the way most others do.

### `mapbox isochrone`

One contour per value in `--contours-minutes` or `--contours-meters`, as
GeoJSON around the given center point. No subcommand: this API has one
operation, so there's nothing a second word would disambiguate, the same
reason `mapbox directions` has none either.

#### Parameters

`<routing-profile>` and `<coordinates>` (both positional) are required.
`<routing-profile>` is sent exactly as typed, not checked against a fixed
list: `mapbox/driving-traffic`, `mapbox/driving`, `mapbox/walking` and
`mapbox/cycling` are documented, but some accounts (OEM agreements, mainly)
have additional profiles of their own that were never published, the API
is the authority on whether a value is valid, not this page. `<coordinates>`
is one `{longitude},{latitude}` pair, unlike `mapbox directions`, this
command takes a single center point, not a list of waypoints.

Exactly one of `--contours-minutes` or `--contours-meters` is required by
the API, though nothing here enforces it before the request goes out.

| Parameter | Effect |
| --- | --- |
| `--contours-minutes <mins>` | Up to 4 times in minutes, 1-60, comma-separated and increasing. One contour per value. |
| `--contours-meters <meters>` | Up to 4 distances in meters, 1-100000, comma-separated and increasing. One contour per value. |
| `--contours-colors <hex,...>` | A hex color per contour (no `#`), comma-separated — must match the contour count. |
| `--polygons` | Return each contour that forms a ring as a GeoJSON polygon instead of a linestring — one that doesn't form a ring stays a linestring either way. |
| `--denoise <0-1>` | A larger value removes more of the smaller contours: 1 keeps only the largest contour for each level, 0.5 drops any contour under half the largest's area. Defaults to 1. |
| `--generalize <meters>` | Douglas-Peucker simplification tolerance — a higher value gives a coarser contour. |
| `--exclude <types>` | Road types to route around, comma-separated (`motorway`, `toll`, `ferry`, `unpaved`, `cash_only_tolls`) — all five only available for `mapbox/driving` and `mapbox/driving-traffic`. |
| `--depart-at <ISO 8601>` | Defaults to now in the coordinates' own timezone — the contours reflect traffic conditions at this time. |

#### Examples

```sh
mapbox isochrone mapbox/driving "-122.42,37.78" --contours-minutes 5,10,15
mapbox isochrone mapbox/walking "-122.42,37.78" --contours-minutes 5,10 --polygons
```

#### Outputs

Captured live against `mapbox/walking`, two 5- and 10-minute contours as
polygons. This response is a real GeoJSON `FeatureCollection`, unlike
`mapbox directions`'s response, but isochrone isn't one of the three
services (`search`, `geocoder`, `tilesets`) this CLI has a bespoke
list-per-feature rendering for yet (`output/render.rs`'s `list_rendering` is an
exact service allow-list, not a "looks like GeoJSON" test), so both output
modes print the same JSON, `-o text` pretty-printed and `-o json` on one
line, same shape as `mapbox directions`'s Outputs section above:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```json
{
  "type": "FeatureCollection",
  "features": [
    {
      "type": "Feature",
      "properties": {
        "color": "#bf4040",
        "contour": 10,
        "fill": "#bf4040",
        "fill-opacity": 0.33,
        "fillColor": "#bf4040",
        "fillOpacity": 0.33,
        "metric": "time",
        "opacity": 0.33
      },
      "geometry": { "type": "Polygon", "coordinates": "…" }
    }
  ]
}
```

</td><td>

```json
{"type":"FeatureCollection","features":[{"type":"Feature","properties":{"color":"#bf4040","contour":10,"fill":"#bf4040","fill-opacity":0.33,"fillColor":"#bf4040","fillOpacity":0.33,"metric":"time","opacity":0.33},"geometry":{"type":"Polygon","coordinates":"…"}}]}
```

</td></tr>
</table>

Trimmed to one of the two features (the response has one per
`--contours-minutes` value) and the polygon's coordinates, for length.

---
## Map Match

Snaps a noisy GPS trace to the road network and returns the route it most
likely followed, for driving (with or without live traffic), walking, or
cycling. Curated by hand down to the parameters documented at
docs.mapbox.com/api/navigation/map-matching — see `custom-openapi/README.md`
for why this command group doesn't come from the vendored specs the way
most others do. Excludes POST, which this CLI's spec format has no way to
express alongside GET for the same operation — the API's own POST is for a
trace too long for a URL (~8100 bytes), a real gap rather than a design
choice.

### `mapbox map-match`

One or more matched routes — more than one where the trace is ambiguous
enough to split — each carrying a `confidence` the API assigns itself, plus
one tracepoint per input coordinate (`null` for one too far from any
candidate to match at all). No subcommand: this API has one operation, so
there's nothing a second word would disambiguate, the same reason `mapbox
directions` has none either.

#### Parameters

`<routing-profile>` and `<coordinates>` (both positional) are required.
`<routing-profile>` is sent exactly as typed, not checked against a fixed
list: `mapbox/driving-traffic`, `mapbox/driving`, `mapbox/walking` and
`mapbox/cycling` are documented, but some accounts (OEM agreements, mainly)
have additional profiles of their own that were never published, the API
is the authority on whether a value is valid, not this page. `<coordinates>`
is 2-100 `{longitude},{latitude}` trace points, semicolon-separated, or an
OpenLR-encoded string of up to 50 points (pair with `--openlr-spec`/
`--openlr-format`).

| Parameter | Effect |
| --- | --- |
| `--annotations <fields>` | Segment-level metadata per leg, comma-separated (`distance`, `duration`, `speed`, `congestion`, `congestion_numeric` (both `mapbox/driving-traffic` only), `maxspeed` (`mapbox/driving` and `mapbox/driving-traffic` only)). Requires `--overview full`. |
| `--approaches <unrestricted\|curb;...>` | Which side of the road to approach each waypoint from. Requires `--steps`. |
| `--geometries <geojson\|polyline\|polyline6>` | Route geometry format. Defaults to `polyline`. |
| `--overview <full\|simplified\|false>` | Geometry detail level. Defaults to `simplified`. |
| `--radiuses <meters;...>` | Max snap distance, 0-50, one per coordinate. Defaults to 5. |
| `--steps` | Return turn-by-turn instructions. Several flags below only take effect with this set. |
| `--banner-instructions` | Return banner objects for display. Requires `--steps`. |
| `--language <tag>` | Instruction language. Defaults to `en`. Requires `--steps`. |
| `--roundabout-exits` | Separate entry/exit instructions for a roundabout. Requires `--steps`. |
| `--voice-instructions` | Return SSML-marked voice guidance. Requires `--steps`. |
| `--voice-units <imperial\|british_imperial\|metric>` | Requires `--steps` and `--voice-instructions`. |
| `--tidy` | Remove clusters and resample the trace before matching — for a trace recorded at an inconsistent sample rate. |
| `--timestamps <unix;...>` | When the trace was recorded, per coordinate, ascending — rather than assumed from even spacing. |
| `--waypoint-names <names;...>` | A name per waypoint for its arrival instruction. Requires `--steps`. |
| `--waypoints <indices;...>` | Which coordinates get their own arrival instruction, semicolon-separated — must include `0` and the last index. Most useful with `--steps`, which it does not require. |
| `--ignore <types>` | Restrictions to ignore, comma-separated (`access`, `oneways`, `restrictions`). `mapbox/driving` only. |
| `--linear-references` | Return an OpenLR reference (base64) per matched leg, alongside the ordinary geometry. `mapbox/driving` and `mapbox/driving-traffic` only. |
| `--openlr-spec <tomtom\|here>` | Which OpenLR spec `coordinates` is encoded with, if it's an OpenLR string. Defaults to `tomtom`. |
| `--openlr-format tomtom` | The OpenLR binary format `coordinates` is encoded in, if it's an OpenLR string. |
| `--depart-at <time>` | Departure time from the first coordinate, one of `YYYY-MM-DDThh:mm`, `YYYY-MM-DDThh:mm:ssZ` or `YYYY-MM-DDThh:mm:ss±hh:mm` — not open ISO 8601, the API rejects other valid ISO 8601 shapes. |

#### Examples

```sh
mapbox map-match mapbox/driving "-122.42,37.78;-122.421,37.781;-122.422,37.782"
mapbox map-match mapbox/driving "-122.42,37.78;-122.421,37.781;-122.422,37.782" \
  --steps --geometries geojson
```

#### Outputs

Captured live: three trace points in San Francisco, one deliberately far
enough off the road network to leave its tracepoint `null`.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```json
{
  "code": "Ok",
  "matchings": [
    {
      "confidence": 0,
      "distance": 353.157,
      "duration": 92.702,
      "geometry": "q|qeFndejVf@lJyDd@Y_E",
      "legs": [
        {
          "distance": 353.157,
          "duration": 92.702,
          "steps": [],
          "summary": "McAllister Street, Franklin Street",
          "weight": 126.614
        }
      ],
      "weight": 126.614,
      "weight_name": "auto"
    }
  ],
  "tracepoints": [
    { "name": "McAllister Street", "location": [-122.420084, 37.780093], "waypoint_index": 0 },
    { "name": "Golden Gate Avenue", "location": [-122.421141, 37.780946], "waypoint_index": 1 },
    null
  ]
}
```

</td><td>

```json
{"code":"Ok","matchings":[{"confidence":0,"distance":353.157,"duration":92.702,"geometry":"q|qeFndejVf@lJyDd@Y_E","legs":[{"distance":353.157,"duration":92.702,"steps":[],"summary":"McAllister Street, Franklin Street","weight":126.614}],"weight":126.614,"weight_name":"auto"}],"tracepoints":[{"name":"McAllister Street","location":[-122.420084,37.780093],"waypoint_index":0},{"name":"Golden Gate Avenue","location":[-122.421141,37.780946],"waypoint_index":1},null]}
```

</td></tr>
</table>

Like `mapbox directions`, neither output mode has a bespoke rendering for
this response — it isn't GeoJSON at the top level — so both print the same
JSON, `-o text` pretty-printed and `-o json` on one line. Trimmed to one
matching and dropped `admins`/`via_waypoints`/`alternatives_count`/`uuid`
for length; the real response carries them too.

---
## Matrix

Travel time and distance between every pair in a set of up to 25
coordinates, in one call, for driving (with or without live traffic),
walking, or cycling. Curated by hand down to the parameters documented at
docs.mapbox.com/api/navigation/matrix — see `custom-openapi/README.md` for
why this command group doesn't come from the vendored specs the way most
others do.

**vs. `mapbox directions`**: this answers "how far/long between every pair",
not a route through all of them in order — `mapbox directions` is a route
through fixed stops; this is an N×N table, useful for ranking or filtering
many candidates by reachability before committing to a route through any of
them.

### `mapbox matrix`

A `durations` and/or `distances` matrix in row-major order —
`durations[i][j]` is the time from the ith source to the jth destination —
across every source/destination pair, or a subset of either side. No
subcommand: this API has one operation, so there's nothing a second word
would disambiguate, the same reason `mapbox directions` has none either.

#### Parameters

`<routing-profile>` and `<coordinates>` (both positional) are required.
`<routing-profile>` is sent exactly as typed, not checked against a fixed
list: `mapbox/driving-traffic`, `mapbox/driving`, `mapbox/walking` and
`mapbox/cycling` are documented, but some accounts (OEM agreements, mainly)
have additional profiles of their own that were never published, the API
is the authority on whether a value is valid, not this page.
`<coordinates>` is 2-25 `{longitude},{latitude}` pairs, semicolon-separated,
10 max for `mapbox/driving-traffic`.

| Parameter | Effect |
| --- | --- |
| `--annotations <duration\|distance>` | Which matrix or matrices to return, comma-separated. `duration` alone is the default; both together returns both. |
| `--approaches <unrestricted\|curb;...>` | Which side of the road to approach each coordinate from. |
| `--bearings <angle,degrees;...>` | Filter road segments by direction of travel, one entry per coordinate. |
| `--sources <indices>` | Which coordinates are matrix rows — `all` (the default) or zero-based indices, **semicolon**-separated. Verified against production: comma-separated is a 422 here, unlike most other index lists on these commands. |
| `--destinations <indices>` | Which coordinates are matrix columns — same rules as `--sources`. |
| `--fallback-speed <km/h>` | Replaces a `null` (unreachable) cell with a straight-line estimate at this speed, rather than leaving it `null`. Legacy. |
| `--depart-at <ISO 8601>` | For future traffic conditions and time-dependent road restrictions. |
#### Examples

```sh
mapbox matrix mapbox/driving "-122.42,37.78;-122.45,37.91;-122.41,37.80"
mapbox matrix mapbox/driving "-122.42,37.78;-122.45,37.91;-122.41,37.80" \
  --sources 0 --destinations "1;2"
```

#### Outputs

Captured live: a full 3×3 matrix between three San Francisco points, both
`durations` (seconds) and `distances` (meters).

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```json
{
  "code": "Ok",
  "durations": [
    [0, 2381.5, 790.1],
    [2593.8, 0, 2272.5],
    [994.8, 2269.7, 0]
  ],
  "distances": [
    [0, 25766, 3348.3],
    [26960.4, 0, 25382],
    [3781.3, 25174.1, 0]
  ],
  "sources": [
    { "name": "Van Ness Avenue", "location": [-122.420122, 37.779978] },
    { "name": "Playa Verde", "location": [-122.461997, 37.89621] },
    { "name": "Columbus Avenue", "location": [-122.409926, 37.800067] }
  ],
  "destinations": [
    { "name": "Van Ness Avenue", "location": [-122.420122, 37.779978] },
    { "name": "Playa Verde", "location": [-122.461997, 37.89621] },
    { "name": "Columbus Avenue", "location": [-122.409926, 37.800067] }
  ]
}
```

</td><td>

```json
{"code":"Ok","durations":[[0,2381.5,790.1],[2593.8,0,2272.5],[994.8,2269.7,0]],"distances":[[0,25766,3348.3],[26960.4,0,25382],[3781.3,25174.1,0]],"sources":[{"name":"Van Ness Avenue","location":[-122.420122,37.779978]},{"name":"Playa Verde","location":[-122.461997,37.89621]},{"name":"Columbus Avenue","location":[-122.409926,37.800067]}],"destinations":[{"name":"Van Ness Avenue","location":[-122.420122,37.779978]},{"name":"Playa Verde","location":[-122.461997,37.89621]},{"name":"Columbus Avenue","location":[-122.409926,37.800067]}]}
```

</td></tr>
</table>

Neither output mode has a bespoke rendering for this response, same as
`mapbox directions` and `mapbox map-match` — both print the same JSON,
`-o text` pretty-printed and `-o json` on one line.

---

## Places

Full detail for one or more places — hours, phone, website, photos,
address, coordinates, activity data — by the `mapbox_id`s a Search Box
API result already returned. Curated by hand down to the parameters
documented at docs.mapbox.com/api/search/places — see
`custom-openapi/README.md` for why this command group doesn't come from
the vendored specs the way most others do. Public Preview, with a
1000-records-per-account monthly quota.

**This API has no search or suggest of its own.** It only resolves ids
`search forward`/`reverse`/`category` already returned — the detail-view
follow-up to a search result, not a way to find places by name or location.

### `mapbox places`

One or more full place records. No subcommand: the API has a single-id
GET and a batch POST of the same thing, and `mapbox places` always sends
the batch request, one id or many, so there is one command and one
response shape whether given a single id or several.

#### Parameters

`<mapbox-id>...` (positional, one or more, up to 100) — each from a
Search Box API result. More than 100 is a usage error before the request
goes out.

#### Examples

```sh
mapbox places dXJuOm1ieHBvaTpmYTE5Y2NhMC0yZmQ3LTQwMzgtYTEzNy02MzFmNGEwZDI5ODA
mapbox places dXJuOm1ieHBvaTpmYTE5Y2NhMC0yZmQ3LTQwMzgtYTEzNy02MzFmNGEwZDI5ODA \
  dXJuOm1ieHBvaTo1NTM4ZTE2OC0yMDM1LTRjODItODBkOC01NjY2YWM0MzhkYmE
```

#### Outputs

The response is always `{"results": [<place record>, ...]}`, one entry
per id, each carrying `name`, `full_address`, `primary_category`/
`categories`, `coordinates` (with `routable_points`), structured
`address`, `score` (`closed`/`reality`/`popularity`, each 0-1), and where
available `brand`, `opening_hours`, `phone`, `photos`, `website`,
`building`, and `telemetry` (hourly activity by day of week).

Captured live, a real place found via `search forward --q "Ferry Building
San Francisco"`:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```text
NAME            BRAND  CREATED_AT  FULL_ADDRESS  MAPBOX_ID  OPENING_HOURS  PERMANENTLY_CLOSED  PHONE     PRIMARY_CATEGORY  STATUS  UPDATED_AT  WEBSITE
Ferry Building  -      2026-07-0…  San Francis…  dXJuOm1i…  Sa 08:00-14:…  no                  +141523…  food              active  2026-10-0…  http://…
```

</td><td>

```json
{"results":[{"address":{"city":"San Francisco","neighborhood":"Financial District","postcode":"94105","region":"California","region_code_full":"US-CA","country":"United States","country_code":"US"},"attributes":{"accommodation_wheelchair_accessible_entrance":true,"offering_coffee":true,"offering_dessert":true,"offering_lunch":true,"service_dine_in":true,"service_takeout":true},"brand":null,"categories":["cafe","food","food_and_drink"],"coordinates":{"latitude":37.79557765,"longitude":-122.39332918,"source":"poi","routable_points":[{"name":"driving","latitude":37.79559358806043,"longitude":-122.39333830635825}]},"created_at":"2026-07-02T02:56:22.965","full_address":"San Francisco, California, 94105, United States","mapbox_id":"dXJuOm1ieHBvaTpmYTE5Y2NhMC0yZmQ3LTQwMzgtYTEzNy02MzFmNGEwZDI5ODA","name":"Ferry Building","opening_hours":"Sa 08:00-14:00","permanently_closed":false,"phone":"+14152373318","primary_category":"food","score":{"closed":0,"reality":0.973,"popularity":0.275},"status":"active","updated_at":"2026-10-06T04:01:42.871","website":"http://crumbleandwhisk.com/"}]}
```

</td></tr>
</table>

Dropped most of `attributes` (14+ boolean amenity flags — wheelchair
access, payment types, and the like) for length; the real response
carries them all. `brand` is `null` here since this isn't a chain
location.

A second id adds a second row to the same table — captured live by
pairing the Ferry Building id above with a real Starbucks location
(`search forward --q "Starbucks" --proximity …`):

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```text
NAME            BRAND     FULL_ADDRESS  MAPBOX_ID  OPENING_HOURS  PHONE     PRIMARY_CATEGORY  WEBSITE
Ferry Building  -         San Francis…  dXJuOm1i…  Sa 08:00-14:…  +141523…  food              http://…
Starbucks       Starbuc…  7 Drumm Str…  dXJuOm1i…  Mo 05:30-13:…  +134138…  teahouse          https:/…
```

</td><td>

```json
{"results":[{"mapbox_id":"dXJuOm1ieHBvaTpmYTE5Y2NhMC0yZmQ3LTQwMzgtYTEzNy02MzFmNGEwZDI5ODA","name":"Ferry Building","brand":null,"full_address":"San Francisco, California, 94105, United States","primary_category":"food","status":"active","opening_hours":"Sa 08:00-14:00","phone":"+14152373318","website":"http://crumbleandwhisk.com/"},{"mapbox_id":"dXJuOm1ieHBvaTo1NTM4ZTE2OC0yMDM1LTRjODItODBkOC01NjY2YWM0MzhkYmE","name":"Starbucks","brand":"Starbucks","full_address":"7 Drumm Street, San Francisco, California 94111, United States","primary_category":"teahouse","status":"active","opening_hours":"Mo 05:30-13:00; Tu 05:30-13:00; We 05:30-13:00; Th 05:30-13:00; Fr 05:30-13:00","phone":"+13413880001","website":"https://www.starbucks.com/store-locator/store/1013857/"}]}
```

</td></tr>
</table>

The response's own nested objects (`coordinates`, `address`, `score`,
`attributes`) and arrays (`categories`, `photos`) are dropped from the
table — only scalar fields become columns, the same rule every table on
this page follows — so the full detail is a `-o json` away. `CREATED_AT`,
`PERMANENTLY_CLOSED`, `STATUS` and `UPDATED_AT` drop out of the two-row
table above for a different reason: every row shares the same value for
each (this dataset's own coincidence, not something the API promises),
and a column that doesn't vary across rows is dropped as uninformative —
the same "varying" rule the rest of this page's tables follow.

`206` with `missing` and/or `unprocessed` alongside `results` — some ids
didn't resolve — is still exit 0: the caller got every id that did
resolve. Captured live by pairing the Ferry Building id above with a
well-formed id that doesn't exist:

```json
{"missing":["dXJuOm1ieHBvaTo2NTNkZjMzMS0zNTA2LTQ1MGEtYjg2Yi0wODY0ZmQ2NDRiYzA"],"results":[{"mapbox_id":"dXJuOm1ieHBvaTpmYTE5Y2NhMC0yZmQ3LTQwMzgtYTEzNy02MzFmNGEwZDI5ODA","name":"Ferry Building","full_address":"San Francisco, California, 94105, United States","primary_category":"food","status":"active","opening_hours":"Sa 08:00-14:00","phone":"+14152373318","website":"http://crumbleandwhisk.com/"}]}
```

Two keys at the top level here, not one, so `-o text` skips the usual
one-key-object-to-table unwrap and falls back to pretty-printed JSON —
the same response, read either way.

When *no* id resolves at all, the CLI exits non-zero instead of reporting
success with an empty `results` — the old `places get` answered that case
with a 404, and a silent exit 0 here would be a regression from that. The
ids that didn't resolve are printed to stderr:

```console
$ mapbox places dXJuOm1ieHBvaTo2NTNkZjMzMS0zNTA2LTQ1MGEtYjg2Yi0wODY0ZmQ2NDRiYzA
No id resolved: dXJuOm1ieHBvaTo2NTNkZjMzMS0zNTA2LTQ1MGEtYjg2Yi0wODY0ZmQ2NDRiYzA
Error: No id resolved. See the ids above, or re-check them against a Search Box result.
$ echo $?
1
```

---

## Report

Feedback about the CLI itself — a bug, a missing command, anything else —
sent to the Mapbox CLI team. It goes through an endpoint the Feedback API
added for this CLI and doesn't document on docs.mapbox.com, so this
section is its only description; see `custom-openapi/README.md` for how
that spec is wired in.

### `mapbox report`

Sends one message, with the CLI's version and OS appended to it
(`— mapbox-cli <version> on <os>`). It is filed under a Mapbox account, not
yours, so `mapbox feedback list` won't show it, and no `user-feedback:write`
scope is needed. There is no way to read it back or delete it, so
`--dry-run` shows the body, and which token it would go with, without
sending it.

It is sent with the CLI's own token, not yours, so it works without a
login. A typed `--token` or `--use-login` sends with yours instead, and the
CLI's is not tried. If this API refuses
the CLI's token, a fresh one is fetched there and then and the message sent
again with it, so a token that was republished or fixed works at once.
A `MAPBOX_CLI_TOKEN` override is sent as it is and never replaced.
When the CLI's token still can't be used — it can't be fetched, it is
revoked with no new one yet, this API refuses it, or it is rate-limited
(`429`) — your own token is used instead, so the request then carries
your token, though the message is still filed under Mapbox's account. With
none of your own, the command fails with `cli_token_unavailable` or
`cli_token_forbidden`, or with the `429` itself. Each run tries the CLI's
token again; nothing here is put off for later. Telemetry settings don't
apply: the token is shared and public, and fetching it sends nothing about
you.

#### Parameters

`<message>` (positional, required) — what you want to tell the team.
Quote it. An empty one is refused. One that starts with `-` goes after
`--`, with every flag before it: `mapbox report --category bug -- "-x is
ignored"`.

| Flag | Effect |
| --- | --- |
| `--category <category>` | What kind of feedback this is, such as `bug` or `feature_request`. Free text. Defaults to `general`. |

The API requires `lat` and `lon` as well; CLI feedback has no place, so
both are always sent as `0`. The command takes no `--data`.

#### Examples

```sh
mapbox report "I'd like support for optimization commands"
mapbox report "tilesets query hangs behind my proxy" --category bug
mapbox report "…" --dry-run
```

#### Outputs

One report, captured live on 2026-10-19 and shown both ways. `-o text`
shows only that it was sent, the message and its id; `-o json` is the
answer as the API sent it:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```text
Sent to the Mapbox CLI team.
feedback  Test from mapbox-cli development (report). Please ignore.

          — mapbox-cli 0.3.0 on macos
id        01a15503-8d64-75ed-aa9b-790ae4ba69a0
```

</td><td>

```json
{"category":"general","created_at":"2026-10-19T16:34:18.626Z","feedback":"Test from mapbox-cli development (report). Please ignore.\n\n— mapbox-cli 0.3.0 on macos","has_screenshot":false,"id":"01a15503-8d64-75ed-aa9b-790ae4ba69a0","location":{"lat":0,"lon":0},"received_at":"2026-10-19T16:34:18.626Z","status":"received","updated_at":"2026-10-19T16:34:18.626Z"}
```

</td></tr>
</table>

---

## Search

The public, non-interactive surface of the Search Box API: text search,
reverse lookup, category search, and the category list. Curated by hand
down to the parameters documented at docs.mapbox.com/api/search/search-box
— see `custom-openapi/README.md` for why this command group doesn't come from
the vendored specs the way the others do. `suggest` and
`retrieve/{id}` are deliberately not here: both need a caller-managed
`session_token` to group a client-side autocomplete flow — a UX built
around a person typing into a search box, not a one-shot CLI invocation —
so there is no non-interactive way to use them.

**vs. `geocoder`**: `geocoder reverse` and `search reverse` take
nearly identical coordinates and answer different questions. `geocoder`
returns canonical addresses and administrative hierarchy (country, region,
postcode, place); `search` returns POIs and businesses with the metadata a
geocoder has no field for — rating, price level, hours of operation, brand.
Reaching for the wrong one for a query the other answers is the most likely
mistake here: "what's the address at this point" is `geocoder`, "what's
near this point" is `search`.

### `mapbox search forward`

Text search for an address or POI — the one-off equivalent of typing into a
search box and taking the first screen of results, with no autocomplete
session behind it.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--q <text>` | The search string. Required. |
| `--limit <n>` | How many results, up to 10. |
| `--proximity <lon,lat>` \| `ip` | Bias results towards a point, or the caller's IP location. |
| `--near <text>` | Bias results towards a place described in free text, e.g. `"paris france"`. |
| `--bbox <minlon,minlat,maxlon,maxlat>` | Restrict to a box. |
| `--radius <degrees>` | Restrict to a radius around `--proximity`. |
| `--country <codes>` | ISO 3166-1 alpha-2, comma-separated. |
| `--types <types>` | `poi`, `address`, `place`, … |
| `--poi-category <cats>` / `--poi-category-exclusions <cats>` | Include or exclude POI categories. |
| `--show-closed-pois` / `--open-now` | Include closed POIs, or only currently-open ones. |
| `--minimum-rating <0.0-5.0>` / `--price-levels <$..$$$$>` | Filter POIs by rating or price. |
| `--rank-strategy <distance\|relevance>` | Change how results are ordered. |
| `--language <tag>` | ISO language code. |
| `--auto-complete` | Include partial and fuzzy matches, for autocomplete-style input. |
| `--sar-type isochrone` + `--route <polyline>` + `--route-geometry <polyline\|polyline6>` | Search-along-route: results near a route rather than a point. |
| `--time-deviation <minutes>` | With SAR, maximum detour allowed from the route. |
| `--eta-type navigation` + `--navigation-profile <driving\|walking\|cycling>` + `--origin <lon,lat>` | Include an ETA in each result, from `--origin` (or `--proximity`) to it. |

#### Examples

```sh
mapbox search forward --q "34170 Gannon Terrace" --limit 1
mapbox search forward --q coffee --proximity -121.90662,37.42827 --poi-category coffee
```

#### Outputs

Not captured live: the credentials used to write this doc have no Search
Box API access (401). `properties` below is
[the documented example](https://docs.mapbox.com/api/search/search-box/#text-search);
the text column is the actual list this response renders as (see "How a
response is rendered" — `search` is one of the three command groups whose GeoJSON
becomes a list rather than staying pretty-printed):

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
1. 34170 Gannon Terrace (address) — 20.0 km
   34170 Gannon Terrace, Fremont, California 94555, United States
   -122.059627,37.56153
```

</td><td>

```json
{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"coordinates":[-122.059627,37.56153],"type":"Point"},"properties":{"name":"34170 Gannon Terrace","mapbox_id":"{mapbox_id}","feature_type":"address","full_address":"34170 Gannon Terrace, Fremont, California 94555, United States","distance":20045}}]}
```

</td></tr>
</table>

### `mapbox search reverse`

The POIs and addresses at a coordinate — `search`'s counterpart to
`geocoder reverse`, answering with business metadata instead of
administrative hierarchy.

#### Parameters

`--longitude` and `--latitude` are required.

| Parameter | Effect |
| --- | --- |
| `--limit <n>` | How many results, up to 10. |
| `--country <codes>` | ISO 3166-1 alpha-2, comma-separated. |
| `--types <types>` | `poi`, `address`, `place`, … |
| `--show-closed-pois` | Include permanently closed POIs. |
| `--language <tag>` | ISO language code. |

#### Examples

```sh
mapbox search reverse --longitude -118.471383 --latitude 34.023653 --limit 1
```

#### Outputs

Not captured live, for the same reason as `forward` above. Listed the same
way; `properties` is per
[the docs](https://docs.mapbox.com/api/search/search-box/#reverse-lookup).
No `distance` here — the docs' own example doesn't return one for `reverse`:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
1. 1827 21st Street (address)
   1827 21st Street, Santa Monica, California 90404, United States
   -118.471584,34.023345
```

</td><td>

```json
{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"coordinates":[-118.471584,34.023345],"type":"Point"},"properties":{"name":"1827 21st Street","feature_type":"address","full_address":"1827 21st Street, Santa Monica, California 90404, United States"}}]}
```

</td></tr>
</table>

### `mapbox search category`

POIs in a canonical category, near a location or along a route — quick
"buttons" like a coffee search, rather than a text query.

#### Parameters

`<category>` (positional) is the canonical category ID, e.g. `coffee` —
see `list-category` below for the full list. One of `--proximity`,
`--near`, `--bbox` or `--route` is required by the API, though nothing
here enforces it before the request goes out.

| Parameter | Effect |
| --- | --- |
| `--proximity <lon,lat>` \| `ip` | Search near a point, or the caller's IP location. |
| `--near <text>` | Search near a place described in free text. |
| `--bbox <minlon,minlat,maxlon,maxlat>` | Restrict to a box. |
| `--radius <degrees>` | Restrict to a radius around `--proximity`. |
| `--limit <n>` | How many results, up to 25. |
| `--country <codes>` | ISO 3166-1 alpha-2, comma-separated. |
| `--types <types>` | `poi`, `address`, `place`, … |
| `--poi-category-exclusions <cats>` | Exclude POI categories. |
| `--show-closed-pois` | Include permanently closed POIs. |
| `--language <tag>` | ISO language code. |
| `--sar-type isochrone` + `--route <polyline>` + `--route-geometry <polyline\|polyline6>` | Search-along-route: results near a route rather than a point. |
| `--time-deviation <minutes>` | With SAR, maximum detour allowed from the route. |

#### Examples

```sh
mapbox search category coffee --proximity -121.90662,37.42827 --limit 1

# --route takes an encoded polyline — the same format the Directions API's
# `routes[].geometry` returns (geometries=polyline by default; pass
# --route-geometry polyline6 if you fetched one with geometries=polyline6):
mapbox search category gas_station \
  --route '_fmcFn{`gV`AdGCT~AbJBf@C`@i@dBK~@iBn@{@c@' \
  --sar-type isochrone --limit 2
```

#### Outputs

Not captured live, for the same reason as `forward` above. Listed the same
way; `properties` is per
[the docs](https://docs.mapbox.com/api/search/search-box/#retrieve-pois-by-category).
`poi_category` is what shows in place of `feature_type`, joined —
`category` search results almost always have one; `brand` is not shown at
all (nothing here is a good enough summary of it to put on one line), and
`-o json` is where it is:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
1. Starbucks (café, coffee, coffee shop) — 19.6 km
   15885 Dam Road, Clearlake, California 95422, United States
   -122.6180785,38.9307594
```

</td><td>

```json
{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"coordinates":[-122.6180785,38.9307594],"type":"Point"},"properties":{"name":"Starbucks","feature_type":"poi","brand":["Starbucks"],"poi_category":["café","coffee","coffee shop"],"full_address":"15885 Dam Road, Clearlake, California 95422, United States","distance":19568}}]}
```

</td></tr>
</table>

### `mapbox search list-category`

The canonical category IDs usable with `search category`, with a display
name in the requested language. Does not describe parent/child
relationships between categories.

#### Parameters

None beyond `--language`.

#### Examples

```sh
mapbox search list-category
mapbox search list-category --language fr
```

#### Outputs

Not captured live, for the same reason as `forward` above. Renders as a
table, not the list `forward`/`reverse`/`category` get — every category is
three short strings, none of them long enough to need a line of its own —
built from `canonical_id`, `name` and `icon`; `uuid` and `version` are left
out, both generated fresh each request and no use as identifiers. Shape
per [the docs](https://docs.mapbox.com/api/search/search-box/#list-categories):

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
NAME            CANONICAL_ID    ICON
Food and Drink  food_and_drink  fast-food
Lodging         lodging         lodging
```

</td><td>

```json
{"listItems":[{"canonical_id":"food_and_drink","icon":"fast-food","name":"Food and Drink","uuid":"71fed985-…","version":"25:6bd9…"},{"canonical_id":"lodging","icon":"lodging","name":"Lodging","uuid":"8de7b125-…","version":"25:6bd9…"}],"attribution":"…"}
```

</td></tr>
</table>

---

## Sprites

The sprite sheet a style draws its icons from, and the individual icons in
it. Five operations.

These are Styles API endpoints — every URL here sits under
`styles/v1/{username}/{style_id}/sprite`, and a `<style-id>` positional is
the first argument of all five. They are a command group of their own
rather than five more `styles` commands because a sprite is a different
thing from a style, and because `mapbox styles --help` read as two
command groups stacked on top of each other while it held both.

### `mapbox sprites get-json`

The sprite index: where each icon sits in the sheet, and how big it is.

#### Examples

```sh
mapbox sprites get-json ckstyle00000000000000001a --username user
mapbox sprites get-json ckstyle00000000000000001a --username user -o json > sprite.json
```

#### Outputs

⚠️ **This read is cached and cannot confirm a write.** It is a GET behind
CloudFront with `max-age=900`, so for up to fifteen minutes after an upload
or delete it keeps answering with the sprite as it was. The mutation
commands all return the index themselves, from the origin; use that.

The response is one object keyed by icon name, not an array, so it becomes a
field list — one line per icon *property*, with the icon name as the prefix.
For a style with a few hundred icons that is several thousand lines, and the
key column is padded to the longest icon name. `-o json` is the usable form.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
ae-d-route-3.height       24
ae-d-route-3.pixelRatio   1
ae-d-route-3.placeholder  0, 9, 24, 15
ae-d-route-3.visible      yes
ae-d-route-3.width        24
ae-d-route-3.x            78
ae-d-route-3.y            124
ae-d-route-4.height       24
…
```

</td><td>

```json
{"ae-d-route-3":{"height":24,"pixelRatio":1,"placeholder":[0,9,24,15],"visible":true,"width":24,"x":78,"y":124}}
```

</td></tr>
</table>

### `mapbox sprites upload`

Adds one SVG to a style's sprite, under the icon name given.

#### Parameters

`--file <PATH>` is the SVG. The body is a raw `image/svg+xml`, so the file's
bytes go out untouched — `--data` does not apply here.

Limits: 512 px per side, under 400 KB, 1,000 images per sprite, icon names
up to 255 characters.

#### Examples

```sh
mapbox sprites upload ckstyle00000000000000001a zz-clitest-1 \
  --username user --file icon.svg
```

#### Outputs

**Every one of the four sprite commands answers with the whole sprite
index**, not with the icon you touched — 440 entries for the style above,
one line of 45 KB under `json` and some 2,900 lines under `text`. Rows for
the new icon, from a real upload:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
…
zz-clitest-1.height      16
zz-clitest-1.pixelRatio  1
zz-clitest-1.visible     yes
zz-clitest-1.width       16
zz-clitest-1.x           480
zz-clitest-1.y           409
```

</td><td>

```json
{…,"zz-clitest-1":{"height":16,"pixelRatio":1,"visible":true,"width":16,"x":480,"y":409}}
```

</td></tr>
</table>

`x` and `y` are where the icon landed in the sheet, which is the point of
getting the whole index back: the sprite has been repacked, so every other
icon's coordinates may have moved too.

**The index a mutation returns is the only fresh view of the sprite.**
`sprites get-json` is a GET behind CloudFront with `max-age=900`, so for up to
fifteen minutes after an upload it keeps answering with the sprite as it was
— same entry count, none of the new icons. Verified: a `sprites upload-batch`
answered with 444 entries including all four new icons while
`sprites get-json` still said 440 with none, and the response carried
`x-cache: Hit from cloudfront`. Read the mutation's own response; do not
confirm a write by reading it back.

The `-o json` hint under the field list goes to **stderr**, so
`... -o text > sprite.txt` still gets a clean file.

Re-uploading an existing name **overwrites it and answers 200** — there is
no "already exists" error, and nothing warns you.

A file that is not an SVG is refused by the API, not locally:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: Image is invalid. Must be a valid SVG.
(HTTP 422)
```

</td><td>

```json
{"code":"http_422","message":"Image is invalid. Must be a valid SVG.","status":422}
```

</td></tr>
</table>

A path that does not exist is caught before any request goes out:

```json
{"code":"invalid_file","message":"Cannot read `/tmp/nope.svg` given to --file: No such file or directory (os error 2)"}
```

### `mapbox sprites upload-batch`

Adds up to 25 SVGs in one request, 100 KB each.

#### Parameters

`--file <PATH>`, repeated once per image. Each becomes a part in a
`multipart/form-data` body under the field the spec names, `images`.

**The icon name comes from the filename**, not from an argument:
`zz-clitest-3.svg` becomes the icon `zz-clitest-3`. There is no way to
upload a batch under names that differ from the files.

#### Examples

```sh
mapbox sprites upload-batch ckstyle00000000000000001a --username user \
  --file zz-clitest-3.svg --file zz-clitest-4.svg
```

#### Outputs

The whole sprite index again, with the uploaded icons in it. From a real run
of the two files above:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
…
zz-clitest-3.height      16
zz-clitest-3.pixelRatio  1
zz-clitest-3.visible     yes
zz-clitest-3.width       16
zz-clitest-3.x           0
zz-clitest-3.y           425
zz-clitest-4.x           16
zz-clitest-4.y           425
```

</td><td>

```json
{…,"zz-clitest-3":{"height":16,"pixelRatio":1,"visible":true,"width":16,"x":0,"y":425},"zz-clitest-4":{…,"x":16,"y":425}}
```

</td></tr>
</table>

A batch lands on a fresh row — `y: 425`, where the single upload above went
to `y: 409` — because the sheet was repacked to fit them.

### `mapbox sprites delete`

Removes one icon from the sprite.

#### Examples

```sh
mapbox sprites delete ckstyle00000000000000001a zz-clitest-1 --username user
```

#### Outputs

The sprite index **after** the delete — the named icon is gone from it, and
everything else is still there. A 200 with the full layout, not a 204: the
absence of the icon is the only acknowledgment there is.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
…
zz-clitest-2.height      16
zz-clitest-2.x           480
…
```

</td><td>

```json
{…,"zz-clitest-2":{…},"zz-clitest-3":{…},"zz-clitest-4":{…}}
```

</td></tr>
</table>

`zz-clitest-1` is absent; `-2` onwards remain. Note that `-2` has moved to
`x: 480`, the slot `-1` occupied — a delete repacks the sheet too.

An icon name that is not in the sprite is a 404:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: Sprite not found (HTTP 404)
```

</td><td>

```json
{"code":"http_404","message":"Sprite not found","status":404}
```

</td></tr>
</table>

### `mapbox sprites delete-batch`

Removes up to 150 icons in one request.

#### Parameters

`--data`/`-d` is a JSON **array of icon names** — not an object.

#### Examples

```sh
mapbox sprites delete-batch ckstyle00000000000000001a --username user \
  -d '["zz-clitest-5","zz-clitest-6"]'
```

#### Outputs

The sprite index after the deletions, as with the single delete. Captured by
uploading two icons and removing them again: the response went from 442
entries with both present to 440 with neither.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
ae-d-route-3.height      24
ae-d-route-3.pixelRatio  1
…
(2,877 rows, no zz-clitest-* among them)
```

</td><td>

```json
{"ae-d-route-3":{…},…}   // 44,859 bytes, 440 entries, no zz-clitest-*
```

</td></tr>
</table>

Every name must exist. One that does not takes the whole request down with a
404 that names it — the deletions are not partial-applied:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: Image "zz-clitest-nonexistent" not found
(HTTP 404)
```

</td><td>

```json
{"code":"http_404","message":"Image \"zz-clitest-nonexistent\" not found","status":404}
```

</td></tr>
</table>

An empty array is refused, so there is no no-op form:

```json
{"code":"http_422","message":"Remove at least 1 image","status":422}
```

And an object where an array belongs:

```json
{"code":"http_400","message":"Body must be an array of image names.","status":400}
```

---

## Static

A rendered map image or raster tile from a style. Both return image bytes,
so `--output` does not apply — redirect to a file. Static Images and Static
Tiles merged into this one command group (#116); `get-image` and `get-tile`
are what were `static-images get-static-image` and `static-tiles
get-static-tile`.

`<format>` takes a **leading dot** — `.png`, `.jpeg`, `.webp`, or left off
for the style default. `<highRes>` is `@2x`, or left off. Both come last, so
either can be left off the end of the line; `""` still works in their place.
`<overlay>` (`get-image` only) is a marker/path/GeoJSON expression, or `""`
for none.

`""` for the overlay drops the segment entirely rather than sending an empty
one, so a plain map image needs no overlay expression.

### `mapbox static get-image`

A map image centered on a point.

#### Parameters

Nine positionals, then two optional ones, in order: `<style-id> <overlay>
<lon> <lat> <zoom> <bearing> <pitch> <width> <height> [highRes] [format]`.

`<bearing>` and `<pitch>` default to `0` at the API, but the CLI requires
both as numbers — pass `0 0` rather than `"" ""`.

| Parameter | Effect |
| --- | --- |
| `--attribution` / `--logo` | Both on by default; `--attribution=false` / `--logo=false` drop them. |
| `--addlayer <json>` | Add one layer on top of the style. |
| `--before-layer <id>` | Where to insert it. |
| `--setfilter <json>` / `--layer-id <id>` | Filter an existing layer. |

#### Examples

```sh
mapbox static get-image streets-v12 "" 24.94 60.16 12 0 0 600 400 \
  --username mapbox > map.png

mapbox static get-image streets-v12 "pin-s+555555(24.94,60.16)" \
  24.94 60.16 12 0 0 600 400 "@2x" .png --username mapbox > pin.png
```

#### Outputs

<table>
<tr><th width="50%">Terminal — refuses</th><th width="50%">Redirected — raw bytes</th></tr>
<tr><td>

```
Error: Response is image/png (54621 bytes).
Refusing to write it to the terminal — redirect
it to a file, e.g. `... > out.png`.
```

</td><td>

```
$ mapbox static get-image … > map.png
$ file map.png
map.png: PNG image data, 600 x 400
```

</td></tr>
</table>

### `mapbox static get-tile`

One raster tile rendered from a style, rather than from a tileset.

#### Parameters

Five positionals, then two optional ones: `<style-id> <tilesize> <z> <x> <y>
[highRes] [format]`.

`<tilesize>` is `512` (the API's default) or `256`, and has to be written. 512 px tiles at zoom *z* cover
the same ground as 256 px tiles at *z+1*, so 256 needs four times as many
requests for the same area.

`<highRes>` is `@2x` or `""`; `<format>` takes a leading dot, as in
`get-image`.

#### Examples

```sh
mapbox static get-tile streets-v12 512 2 1 1 \
  --username mapbox > tile.png
mapbox static get-tile streets-v12 256 12 2048 1361 "@2x" .png \
  --username mapbox > tile@2x.png
```

#### Outputs

<table>
<tr><th width="50%">Terminal — refuses</th><th width="50%">Redirected — raw bytes</th></tr>
<tr><td>

```
Error: Response is image/png (85567 bytes).
Refusing to write it to the terminal — redirect
it to a file, e.g. `... > out.png`.
```

</td><td>

```
$ mapbox static get-tile … > tile.png
$ file tile.png
tile.png: PNG image data, 512 x 512
```

</td></tr>
</table>

---
## Styles

Styles and their drafts. Eight operations.

The three draft commands sit under a `draft` group of their own —
`mapbox styles draft get`, not `mapbox styles get-style-draft` — because
the draft is a second version of the same style rather than a second kind
of thing, and the three read as a set. `mapbox styles draft --help` lists
them.

The sprite endpoints share these URLs and are [a command group of their
own](#sprites).

### `mapbox styles list`

Metadata for every style in an account.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--limit <n>` | How many to return. |
| `--start <style-id>` | Continue after this style — the paging cursor. |
| `--draft` | Return draft versions instead of published. |
| `--deleted` | Return recently deleted styles instead of active ones. |

Paginated the same way as tokens: the `Link` header carries the next
`start`.

#### Examples

```sh
mapbox styles list --username user
mapbox styles list --username user --limit 5
mapbox styles list --username user --id ckstyle00000000000000001a
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
ID                         NAME           CREATED     VISIBILITY
ckstyle00000000000000001a  Parks & Rail…  2025-09-04  private
ckstyle00000000000000002b  Streets        2023-05-23  private

Tips:
  Values are shortened to fit; `-o json` prints each row whole.
  To see one row: add --id ckstyle00000000000000001a
```

</td><td>

```json
[{"created":"2025-09-04T12:06:35.359Z","id":"ckstyle00000000000000001a","modified":"2025-09-04T12:08:57.099Z","name":"Parks & Railways Highlight","owner":"user","protected":false,"visibility":"private"}]
```

</td></tr>
</table>

The id copies straight into the next command, which is the reason to look at
a listing at all:

```sh
mapbox styles get ckstyle00000000000000001a --username user
```

### `mapbox styles get`

One style document, conforming to the Mapbox Style Specification.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--download` | Ask for it as a file attachment. |
| `--optimize` | Rewrite vector source URLs for cache optimization. |

#### Examples

```sh
mapbox styles get ckstyle00000000000000001a --username user
mapbox styles get ckstyle00000000000000001a --username user -o json > style.json
```

#### Outputs

⚠️ **This read is cached and can be up to fifteen minutes stale.** Every
`styles/v1` read — this, `styles draft get`, `styles list`, `get-sprite-json`
— is served through CloudFront with `max-age=900`, so a `styles get` right
after an `styles update` may still show the old document. The mutation
commands return the new state themselves, from the origin; trust that rather
than reading back.

A style document is a nested tree of layers and sources, not rows, so it
stays JSON in both modes — indented under `text`, one line under `json`.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
{
  "created": "2025-09-04T12:06:35.359Z",
  "id": "ckstyle00000000000000001a",
  "layers": [
    {
      "id": "background",
      "paint": {
        "background-color": "#f8f9fa"
      },
      "type": "background"
    },
    …
```

</td><td>

```json
{"created":"2025-09-04T12:06:35.359Z","id":"ckstyle00000000000000001a","layers":[{"id":"background","paint":{"background-color":"#f8f9fa"},"type":"background"}],"version":8}
```

</td></tr>
</table>

### `mapbox styles create`

Adds a new style. The server fills in `created`, `id`, `modified`, `owner`
and the sprite URL; `name` defaults to the style id if omitted.

#### Parameters

`--data`/`-d` carries the style document. It must be valid against the
Mapbox Style Specification — anything else is a 422. The minimum the API
accepts is a name, a version, and empty `sources` and `layers`.

#### Examples

```sh
mapbox styles create --username user \
  -d '{"name":"My Style","version":8,"sources":{},"layers":[]}'

mapbox styles create --username user -d "$(cat style.json)"
```

#### Outputs

The created style, as a single object, so a field list. Empty `layers`
renders as `(none)`.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
created     2026-09-01T19:59:12.754Z
draft       no
glyphs      mapbox://fonts/mapbox/{fontstack}/{range}.pbf
id          ckstyle00000000000000004d
layers      (none)
modified    2026-09-01T19:59:12.754Z
name        My Style
owner       user
protected   no
sprite      mapbox://sprites/user/ckstyle00000000000000004d/…
version     8
visibility  private
```

</td><td>

```json
{"created":"2026-09-01T19:59:13.073Z","draft":false,"glyphs":"mapbox://fonts/mapbox/{fontstack}/{range}.pbf","id":"ckstyle00000000000000004d","layers":[],"modified":"2026-09-01T19:59:13.073Z","name":"My Style","owner":"user","protected":false,"sources":{},"sprite":"mapbox://sprites/user/ckstyle00000000000000004d/…","version":8,"visibility":"private"}
```

</td></tr>
</table>

The `id` is what every other styles command wants. A body the API cannot
read is a 400:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: Invalid JSON received (HTTP 400)
```

</td><td>

```json
{"code":"http_400","message":"Invalid JSON received","status":400}
```

</td></tr>
</table>

### `mapbox styles update`

Modifies an existing style. `name` is required in the body. Strip `created`
and `modified` before sending — including them is a 422. Cross-version
updates (v7 to v8) are rejected.

#### Examples

```sh
mapbox styles update ckstyle00000000000000004d --username user \
  -d '{"name":"Renamed","version":8,"sources":{},"layers":[]}'
```

#### Outputs

The updated style, in the same shape `styles create` returns. `modified`
moves; `created` does not.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
created     2026-09-01T19:59:12.754Z
draft       no
id          ckstyle00000000000000004d
layers      (none)
modified    2026-09-01T19:59:28.467Z
name        Renamed
…
```

</td><td>

```json
{"created":"2026-09-01T19:59:13.073Z","draft":false,"id":"ckstyle00000000000000004d","layers":[],"modified":"2026-09-01T19:59:28.868Z","name":"Renamed",…}
```

</td></tr>
</table>

Note that the body replaces the style: the `layers` and `sources` you send
are the ones it will have, so read it with `styles get` first unless you mean
to empty it.

### `mapbox styles delete`

Removes a style and its sprites. Mapbox keeps a deleted style recoverable
for 30 days, but this CLI does not ship the operation that restores one —
see the `Breaking` entry in the changelog.

#### Examples

```sh
mapbox styles delete ckstyle00000000000000003c --username user
```

#### Outputs

A 204 carries no body. Rather than print nothing, the CLI confirms what
happened — nothing is asked beforehand, so the line after the fact is the
only acknowledgment there is.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Deleted ckstyle00000000000000003c.
```

</td><td>

```json
{"command":"styles delete","ok":true,"status":204}
```

</td></tr>
</table>

The style leaves the account immediately, and stays reachable for 30 days
through `--deleted`:

```sh
$ mapbox styles get ckstyle00000000000000003c --username user
Error: Style not found (HTTP 404)

$ mapbox styles list --username user --deleted
ID                         NAME      CREATED   DELETED   MODIFIED  OWNER     PROTECTED  VERSION  VISIBILITY
ckstyle00000000000000003c  Old ske…  2018-03…  2026-09…  2018-03…  user      no         8        public
```

Two things that are easy to get wrong:

- **Deleting an already-deleted style succeeds again.** It answers 204 and
  says `Deleted …` a second time. Only an id that never existed is a 404.
- The 404 below therefore means "no such style, ever" — not "already gone".

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: Style not found (HTTP 404)
```

</td><td>

```json
{"code":"http_404","message":"Style not found","status":404}
```

</td></tr>
</table>

Unlike `styles draft delete`, which cannot tell a real id from a typo, this
one does.

### `mapbox styles download`

The style as a ZIP: `style.json`, every sprite icon as an SVG under
`sprite_images/`, the custom fonts it uses under `fonts/`, and a license
file. Only the style's owner can download it.

The account also needs access to this API, which Mapbox grants on request.
Without it the answer is a 403 whose `fix` says to contact Mapbox at
help@mapbox.com; a new token or login does not change it. A login from
before this command shipped lacks the `styles:download` scope, and that
403 asks for `mapbox auth login` instead.

#### Examples

```sh
mapbox styles download cmums8rlh000301s96498hnju --username user > style.zip
```

#### Outputs

<table>
<tr><th width="50%">Terminal — refuses</th><th width="50%">Redirected — raw bytes</th></tr>
<tr><td>

```
Error: Response is application/zip (988165 bytes).
Refusing to write it to the terminal — redirect
it to a file, e.g. `... > out.zip`.
```

</td><td>

```
$ mapbox styles download … > style.zip
$ file style.zip
style.zip: Zip archive data, at least v1.0 to
extract, compression method=store
```

</td></tr>
</table>

A login without the scope:

```json
{"code":"http_403","docs":["https://docs.mapbox.com/api/maps/styles/","https://docs.mapbox.com/api/accounts/tokens/"],"fix":"Your login lacks the `styles:download` scope; it predates this CLI asking for it. Run `mapbox auth login` again.","message":"This API requires a token with styles:download scope.","next_actions":["mapbox auth login"],"status":403}
```

### `mapbox styles draft get`

The draft version of a style. Every style carries a published version and a
draft; Mapbox Studio always edits the draft. With no draft, the published
style comes back instead — which is also how you can tell a draft was
discarded.

#### Examples

```sh
mapbox styles draft get ckstyle00000000000000004d --username user
```

#### Outputs

The same shape as `styles get`, with `"draft": true` while a draft exists.

⚠️ **This read is cached.** See the note under
[`styles get`](#mapbox-styles-get).

### `mapbox styles draft update`

Updates the draft. Creates one from the published version if none exists.
The published style is untouched until it is published in Studio.

#### Examples

```sh
mapbox styles draft update ckstyle00000000000000004d --username user \
  -d '{"name":"Work in progress","version":8,"sources":{},"layers":[]}'
```

#### Outputs

The updated draft. Two fields separate it from `styles update`'s answer:
`draft` is `yes`/`true`, and the sprite URL ends in `/draft`.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
created     2026-09-01T19:59:12.754Z
draft       yes
id          ckstyle00000000000000004d
layers      (none)
modified    2026-09-01T19:59:29.072Z
name        Work in progress
protected   no
sprite      mapbox://sprites/user/ckstyle00000000000000004d/draft
version     8
visibility  private
```

</td><td>

```json
{"created":"2026-09-01T19:59:13.073Z","draft":true,"id":"ckstyle00000000000000004d","modified":"2026-09-01T19:59:29.344Z","name":"Work in progress","sprite":"mapbox://sprites/user/ckstyle00000000000000004d/draft",…}
```

</td></tr>
</table>

### `mapbox styles draft delete`

Discards the draft, reverting the style to its published version. The
published style is untouched.

#### Examples

```sh
mapbox styles draft delete ckstyle00000000000000004d --username user
```

#### Outputs

The text line was updated by hand when it started naming the draft; the
rest is the live capture.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Deleted the draft of ckstyle00000000000000004d.
```

</td><td>

```json
{"command":"styles draft delete","ok":true,"status":204}
```

</td></tr>
</table>

It does what it says: after the delete, `styles draft get` returns the
published style with `"draft": false`. Confirmed on a style whose draft URL
had never been fetched, so no cached copy could stand in for the answer.

⚠️ It also answers 204 for a style id that does not exist — verified against
`zzznosuchstylexyz000000000`, which confirms the delete and exits 0, while
`styles delete` on the same id returns 404. **The confirmation is not
evidence the style existed**: the prompt at a terminal, and the line after
it, look the same whether or not it exists.

---

## Tilesets

Tilesets on Tilesets API v2, plus tiles by tileset id. Fifteen operations
come from Tilesets API v2: create a tileset, edit its recipe, publish it and
follow the job. The other three fetch tiles: raster from the Raster Tiles
API, vector from the Vector Tiles API, and `query` from the Tilequery API.
They are one command group (#116) because a caller asking about a tileset
is asking the same kind of question whichever API answers it. One more,
`add-layer`, is written by hand: it adds a local file or a datasource to a
tileset as Data Workbench does.

Reading a tileset, its recipe or its jobs, quoting a publish, and every
change need `datasources:read` as well as a `tilesets:*` scope; `list` and
`validate-recipe` don't. `mapbox auth login` asks for it, so anyone who
logged in before it did needs to run it again: the scope set is fixed when
the login client registers.

`<id>` is the tileset id within the account: `trees` for `user.trees`. The
account comes from `--username` or the login, the same as for `styles`.
`get-tilejson`, `get-tile`, `get-mvt` and `query` take the full
`user.trees` instead.

Publishing takes two steps. `quote-publish` prices the publish and returns
a quote id, and `publish --quote <id>` publishes only if that quote still
describes the publish.

Unless a section says otherwise, every command below was run live on
2026-12-08 with a token from `mapbox auth login`, and the captures are
that run, with the account replaced. The write commands ran on a throwaway tileset, `trees`, which was
deleted afterwards. Responses the run did not produce, such as a publish
with nothing new to tile, are the API's documented examples and say so.

The two tile commands return bytes, so `--output` does not apply on
them — redirect to a file. `query` returns GeoJSON.

### `mapbox tilesets list`

The tilesets an account owns, one page at a time (see
[One page at a time](#one-page-at-a-time)).

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--type <type>` | Only `vector`, `raster` or `rasterarray` tilesets. |
| `--visibility <visibility>` | Only `public` or `private` tilesets. |
| `--sortby <field>` | `created` or `modified`. |
| `--limit <n>` | How many to return on this page, 1 to 500. |
| `--start <cursor>` | The cursor the previous page's `More results` tip names. |

#### Examples

```sh
mapbox tilesets list --username user
mapbox tilesets list --username user --type vector --limit 1
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
NAME         TILESETID
earthquakes  user.7n1k0nijxvqa
Untitled     user.r3xbdit500we

Tips:
  `-o json` for the response as the API sent it.
  To see one row: add `--id earthquakes`
```

</td><td>

```json
[{"attribution":[],"created":"2026-10-27T09:03:11.323Z","description":"","modified":"2026-10-27T09:03:11.323Z","name":"earthquakes","owner":"user","tags":{"preview":{"modified":"2026-10-27T09:03:11.323Z","version":"a633e4f8c02c9ff5"}},"tilesetId":"user.7n1k0nijxvqa","type":"vector","visibility":"private"},{"attribution":[],"created":"2026-10-27T08:13:38.485Z","description":"","modified":"2026-10-27T08:13:38.485Z","name":"Untitled","owner":"user","tags":{"preview":{"modified":"2026-10-27T08:13:38.485Z","version":"f7eeebcbe2d89cbe"}},"tilesetId":"user.r3xbdit500we","type":"vector","visibility":"private"}]
```

</td></tr>
</table>

With `--limit 1`, the tips end with the next page's cursor. The API sorts
by `modified` unless told otherwise, and the tip carries that along:

```
  More results: add `--sortby modified --limit 1 --start eyJ0aWxlc2V0TW9kaWZpZWRTayI6IjIwMjYtMTAtMjdUMDk6MDM6MTEuMzIzWiIsInNrIjoidXNlci43bjFrMG5panh2cWEiLCJwayI6InVzZXI6dGlsZXNldCJ9` for the next page.
```

### `mapbox tilesets get`

A tileset's metadata and tags. `tags.preview` is the version the working
recipe last produced, and `tags.latest` the published one, so a `preview`
that differs from `latest` means unpublished changes. This one was never
published, so it has no `latest`.

#### Parameters

`<id>` is the tileset id within the account.

#### Examples

```sh
mapbox tilesets get 7n1k0nijxvqa --username user
```

#### Outputs

JSON, `-o text` pretty-printed and `-o json` on one line:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
{
  "attribution": [],
  "created": "2026-10-27T09:03:11.323Z",
  "description": "",
  "modified": "2026-10-27T09:03:11.323Z",
  "name": "earthquakes",
  "owner": "user",
  "tags": {
    "preview": {
      "modified": "2026-10-27T09:03:11.323Z",
      "version": "a633e4f8c02c9ff5"
    }
  },
  "tilesetId": "user.7n1k0nijxvqa",
  "type": "vector",
  "visibility": "private"
}
```

</td><td>

```json
{"attribution":[],"created":"2026-10-27T09:03:11.323Z","description":"","modified":"2026-10-27T09:03:11.323Z","name":"earthquakes","owner":"user","tags":{"preview":{"modified":"2026-10-27T09:03:11.323Z","version":"a633e4f8c02c9ff5"}},"tilesetId":"user.7n1k0nijxvqa","type":"vector","visibility":"private"}
```

</td></tr>
</table>

### `mapbox tilesets create`

Create a tileset, empty or with a recipe. Requires `tilesets:write` and
`datasources:read`.

#### Parameters

`<id>` is the new tileset's id within the account. The body goes through
`--data`, as JSON with any of `name`, `description`, `attribution`,
`visibility` and `recipe`.

#### Examples

```sh
mapbox tilesets create trees --username user --data '{
  "name": "Trees",
  "recipe": {"version": 1, "layers": {"jy4b2gwfq6i54jqpnw65": {
    "source": "mapbox://datasource/user/jy4b2gwfq6i54jqpnw65/7n1k0nijxvqa",
    "minzoom": 0, "maxzoom": 12, "features": {"simplification": 1}}}}
}'
```

#### Outputs

Live, with `-o json`. At a terminal the same object is pretty-printed, as
for [`update`](#mapbox-tilesets-update).

```json
{"attribution":[],"created":"2026-12-08T11:18:37.643Z","description":"","modified":"2026-12-08T11:18:37.650Z","name":"Trees","owner":"user","tags":{"preview":{"modified":"2026-12-08T11:18:37.650Z","version":"a633e4f8c02c9ff5"}},"tilesetId":"user.trees","type":"vector","visibility":"private"}
```

### `mapbox tilesets update`

Change a tileset's `name`, `description`, `attribution` or `visibility`.
Only the fields in the body change. The recipe changes through
[`update-recipe`](#mapbox-tilesets-update-recipe).

#### Parameters

`<id>` is the tileset id within the account. The body goes through
`--data`.

#### Examples

```sh
mapbox tilesets update trees --username user \
  --data '{"name": "Trees 2026", "description": "Street trees"}'
```

#### Outputs

Live:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
{
  "attribution": [],
  "created": "2026-12-08T11:18:37.643Z",
  "description": "Street trees",
  "modified": "2026-12-08T11:18:50.223Z",
  "name": "Trees 2026",
  "owner": "user",
  "tags": {
    "preview": {
      "modified": "2026-12-08T11:18:37.650Z",
      "version": "a633e4f8c02c9ff5"
    }
  },
  "tilesetId": "user.trees",
  "type": "vector",
  "visibility": "private"
}
```

</td><td>

```json
{"attribution":[],"created":"2026-12-08T11:18:37.643Z","description":"Street trees","modified":"2026-12-08T11:18:50.488Z","name":"Trees 2026","owner":"user","tags":{"preview":{"modified":"2026-12-08T11:18:37.650Z","version":"a633e4f8c02c9ff5"}},"tilesetId":"user.trees","type":"vector","visibility":"private"}
```

</td></tr>
</table>

### `mapbox tilesets delete`

Delete a tileset. Asks for confirmation at a terminal, like every
`DELETE`; `--yes` skips it.

#### Parameters

`<id>` is the tileset id within the account.

`--dry-run` prints the request without sending it and without asking.

#### Examples

```sh
mapbox tilesets delete trees --username user
```

#### Outputs

The API answers `204` with no body, which the CLI confirms the way it does
every other delete. The text line is from the live run; the JSON line is
what the CLI prints for any `204`:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Deleted trees.
```

</td><td>

```json
{"command":"tilesets delete","ok":true,"status":204}
```

</td></tr>
</table>

### `mapbox tilesets get-recipe`

The working recipe, and the preview version it produced.

#### Parameters

`<id>` is the tileset id within the account.

#### Examples

```sh
mapbox tilesets get-recipe 7n1k0nijxvqa --username user
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
{
  "recipe": {
    "layers": {
      "jy4b2gwfq6i54jqpnw65": {
        "features": {
          "simplification": 1
        },
        "maxzoom": 12,
        "minzoom": 0,
        "source": "mapbox://datasource/user/jy4b2gwfq6i54jqpnw65/7n1k0nijxvqa"
      }
    },
    "version": 1
  },
  "version": "a633e4f8c02c9ff5"
}
```

</td><td>

```json
{"recipe":{"layers":{"jy4b2gwfq6i54jqpnw65":{"features":{"simplification":1},"maxzoom":12,"minzoom":0,"source":"mapbox://datasource/user/jy4b2gwfq6i54jqpnw65/7n1k0nijxvqa"}},"version":1},"version":"a633e4f8c02c9ff5"}
```

</td></tr>
</table>

### `mapbox tilesets update-recipe`

Replace the working recipe. The tileset gets a new preview version; nothing
is published until [`publish`](#mapbox-tilesets-publish).

#### Parameters

`<id>` is the tileset id within the account. The recipe itself, with
`version` and `layers`, goes through `--data`.

#### Examples

Here `recipe.json` is the recipe `create` sent, with `maxzoom` lowered to
10:

```sh
mapbox tilesets update-recipe trees --username user --data @recipe.json
```

#### Outputs

Live:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
{
  "recipe": {
    "layers": {
      "jy4b2gwfq6i54jqpnw65": {
        "features": {
          "simplification": 1
        },
        "maxzoom": 10,
        "minzoom": 0,
        "source": "mapbox://datasource/user/jy4b2gwfq6i54jqpnw65/7n1k0nijxvqa"
      }
    },
    "version": 1
  },
  "version": "0a497bea5fd5ba16"
}
```

</td><td>

```json
{"recipe":{"layers":{"jy4b2gwfq6i54jqpnw65":{"features":{"simplification":1},"maxzoom":10,"minzoom":0,"source":"mapbox://datasource/user/jy4b2gwfq6i54jqpnw65/7n1k0nijxvqa"}},"version":1},"version":"0a497bea5fd5ba16"}
```

</td></tr>
</table>

### `mapbox tilesets add-layer`

Add a local file or a datasource to a tileset as a new layer, without
publishing. Data Workbench shows a tileset's working recipe, so the layer
appears there at once. Written by hand on top of `get-recipe`,
`update-recipe` and the `db datasources` operations, and needs the same
scopes as they do.

With `--file`, the file goes to a new datasource the way
[`db datasources upload`](#mapbox-db-datasources-upload) sends it, up to
1024 MiB and in parts over 100 MiB, and the command waits up to 30 minutes
for the ingestion before it adds the layer. With only `--datasource`, an existing datasource is added
and nothing is uploaded.

The defaults match Data Workbench's "Upload data", so a layer added here and
one added there look the same:

| | Default | Set with |
| --- | --- | --- |
| Datasource id | 20 random characters of `[0-9a-z]` | `--datasource` |
| Datasource display name | The file name without its extension | — |
| Layer name | The datasource id | `--layer` |
| Zoom range | 0 to 12 | `--minzoom`, `--maxzoom` |
| Simplification | 1 | — |
| Source branch | None, so the datasource's default | — |

Existing layers are kept, and a tileset with no recipe gets a new one. For
other layer settings, edit the recipe with `get-recipe` and
`update-recipe`.

Nothing is created or changed, and the command exits with one of these
error codes, if:

- `layer_exists`: the tileset already has a layer with that name.
- `too_many_layers`: the tileset already has 20 layers, the most Data
  Workbench allows.
- `datasource_exists`: the datasource given with `--file` already exists.
  To add data to it, use `db datasources upload`.

The recipe is read again once the upload is ingested, and the first two
checks run again, since the recipe may have changed meanwhile.
`update-recipe` replaces the whole recipe, so a change someone else makes
between that read and the write is lost. If anything fails after the
datasource was created, the error says so and ends with the
`add-layer --datasource` command that finishes the job once the datasource
has data. For `layer_exists`, the fix shows that command with
`--layer <name>` to fill in instead.

#### Parameters

`<id>` is the tileset id within the account. One of `--file` and
`--datasource` is required.

| Parameter | Effect |
| --- | --- |
| `--file <path>` | A local file to upload to a new datasource. Its format is read the way `db datasources upload` reads it. |
| `--datasource <id>` | The datasource to add. With `--file`, the id of the new datasource; without it, a random one. |
| `--layer <name>` | The new layer's name. Defaults to the datasource id. |
| `--minzoom <zoom>` | The layer's lowest zoom, 0 to 16. Default 0. |
| `--maxzoom <zoom>` | The layer's highest zoom, 0 to 16. Default 12. |

`--dry-run` lists every request without sending any, and the layer that
would be added. A generated datasource id is generated again by the real
run.

#### Examples

```sh
mapbox tilesets add-layer trees --username user --file cafes.geojson
mapbox tilesets add-layer trees --username user --datasource cafes --layer points --maxzoom 14
```

#### Outputs

Run live on 2026-12-14, on a test tileset, with the account and an
existing datasource's id replaced, and the file's path shortened. Progress
goes to stderr, one line per step; these lines were taken again against a
local server once the first and last steps got one, and on 2026-12-18 for
the `Uploaded` line:

```text
Checking tileset `user.ncgmu3ygqypw`.
Created datasource `2r745pvkzu6brs1lo4sl` (cli-add-layer-points).
If this is stopped, `mapbox tilesets add-layer ncgmu3ygqypw --datasource 2r745pvkzu6brs1lo4sl --username user` adds the datasource once it has data.
Uploading cli-add-layer-points.geojson (0.0 MiB)
Uploaded 0.0 MiB in 0.0s
Waiting up to 30m for upload 204256c9-d9f3-4c12-80fd-019e7d346d76. Stopping the wait leaves it running.
     0s  · committed
     5s  ✓ completed
Adding layer `2r745pvkzu6brs1lo4sl` to tileset `user.ncgmu3ygqypw`.
```

With `-o text`, stdout is two lines:

```text
Added layer `2r745pvkzu6brs1lo4sl` to tileset `user.ncgmu3ygqypw` from new datasource `2r745pvkzu6brs1lo4sl`.
It isn't published: Data Workbench shows it now, and `mapbox tilesets publish ncgmu3ygqypw` publishes it.
```

With `-o json`, the stored recipe and its preview version, as
`update-recipe` answers them, follow what was added. Here with
`--datasource cafes --layer cli-existing-points`, and the
recipe's other layers left out:

```json
{"created_datasource":false,"datasource":"cafes","layer":"cli-existing-points","recipe":{"layers":{"cli-existing-points":{"features":{"simplification":1},"maxzoom":12,"minzoom":0,"source":"mapbox://datasource/user/cafes"}},"version":1},"tileset":"user.ncgmu3ygqypw","version":"449a9c898d736520"}
```

### `mapbox tilesets delete-recipe`

Delete the working recipe, the `preview` tag and every preview version. The
published `latest` tag and its versions stay, so published tiles keep
serving. `publish` fails with 422 until a new recipe is set with
[`update-recipe`](#mapbox-tilesets-update-recipe). Deleting the recipe of a
tileset that has none succeeds. Asks for confirmation at a terminal, like
every `DELETE`; `--yes` skips it.

#### Parameters

`<id>` is the tileset id within the account.

`--dry-run` prints the request without sending it and without asking.

#### Examples

```sh
mapbox tilesets delete-recipe trees --username user
```

#### Outputs

The API answers `204` with no body. Not captured live: this is what the CLI
prints for that `204`.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Deleted the recipe of trees.
```

</td><td>

```json
{"command":"tilesets delete-recipe","ok":true,"status":204}
```

</td></tr>
</table>

### `mapbox tilesets validate-recipe`

Check a recipe without storing it. Requires `tilesets:write`, but no
tileset.

#### Parameters

The recipe goes through `--data`.

#### Examples

```sh
mapbox tilesets validate-recipe --data @recipe.json
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
valid  yes

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"valid":true}
```

</td></tr>
</table>

An invalid recipe is still a `200`, and the command exits 0: read `valid`.
With `maxzoom` set to 30:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
errors  layers.quakes.maxzoom cannot be larger than 22.
valid   no

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"errors":["layers.quakes.maxzoom cannot be larger than 22."],"valid":false}
```

</td></tr>
</table>

### `mapbox tilesets quote-publish`

What publishing the working recipe would cost, in compute units (CU),
and a quote id for [`publish --quote`](#mapbox-tilesets-publish). Submits
no job, changes nothing and bills nothing.

#### Parameters

`<id>` is the tileset id within the account.

Waits by default until the quote is ready; see
[Waiting on the server](#waiting-on-the-server).

| Parameter | Effect |
| --- | --- |
| `--wait` | Wait until the quote is ready. The default. |
| `--no-wait` | Return the first answer, which may be `status: planning`. |
| `--wait-timeout <duration>` | How long to wait: `90`, `90s`, `30m`, `2h`. Default 30m, at most 24h. |

#### Examples

```sh
mapbox tilesets quote-publish 7n1k0nijxvqa --username user
```

#### Outputs

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
cu      2.16
id      105b3c222b1617ac2f41a56cc0032b076800227b2040c124c2eceecb441da23d
status  ready

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"cu":2.16,"id":"105b3c222b1617ac2f41a56cc0032b076800227b2040c124c2eceecb441da23d","status":"ready"}
```

</td></tr>
</table>

The first quote of a recipe can take a moment. Until it is ready the
answer is `status: planning` with `retry_after_ms`, and the command asks
again after that long; only the ready quote goes to stdout. When the last publish already covers
the working recipe, the answer is `status: no_work` with a `cu` of 0.

### `mapbox tilesets publish`

Publish the working recipe: start a tiling job whose result `tags.latest`
moves to. By default the response only acknowledges the job; follow it
with [`list-jobs`](#mapbox-tilesets-list-jobs) or
[`get-job`](#mapbox-tilesets-get-job), or publish with `--wait`.

#### Parameters

`<id>` is the tileset id within the account.

`--quote <id>` is the id `quote-publish` returned. It is sent as the
`If-Match` header, in double quotes, which the CLI adds. With it the
publish goes ahead only if the quote still describes it; if the recipe or
its sources changed since, or another job was published, the API answers
412 and nothing is published.

`--wait` follows the job until it has ended, and `--wait-timeout
<duration>` sets how long to, implying `--wait`. A job can run for tens of
minutes, so `--no-wait` is the default. A job that ends as `failed` or
`superseded` exits with `job_failed`. A publish with nothing to tile
starts no job, so there is nothing to wait for. See
[Waiting on the server](#waiting-on-the-server).

#### Examples

```sh
mapbox tilesets publish trees --username user \
  --quote abb34492f2f757c647c0b7a1d7fe309efebd6fdde0a34154425007adc4b9c2de
mapbox tilesets publish trees --username user --wait --wait-timeout 2h
```

#### Outputs

Live, with `-o json`, a job started:

```json
{"jobId":"dpyt3ho4hxgj4r6wu6o30f5vw","message":"Processing user.trees"}
```

`--debug` shows the header as sent:

```
[debug] POST https://api.mapbox.com/tilesets/v2/user.trees/publish?access_token=<redacted>
[debug] If-Match: "abb34492f2f757c647c0b7a1d7fe309efebd6fdde0a34154425007adc4b9c2de"
```

A quote id the API does not know, live:

```json
{"code":"http_412","docs":["https://docs.mapbox.com/api/maps/"],"message":"No quote was found for this quote id. Request a new quote and publish again.","request_id":"<request-id>","status":412}
```

The API's documented `200` when the working recipe is already published,
with no job submitted:

```json
{"message":"penny.trees is already published at version def4567890123abc. Nothing to process.","jobId":null,"version":"def4567890123abc"}
```

### `mapbox tilesets list-jobs`

A tileset's publish jobs, one page at a time (see
[One page at a time](#one-page-at-a-time)).

#### Parameters

`<id>` is the tileset id within the account.

| Parameter | Effect |
| --- | --- |
| `--stage <stage>` | Only jobs in this stage: `preprocess`, `queued`, `processing`, `superseded`, `failed`, `success` or `complete`. |
| `--limit <n>` | How many to return on this page, 1 to 500. |
| `--start <cursor>` | The cursor the previous page's `More results` tip names. |

#### Examples

```sh
mapbox tilesets list-jobs trees --username user
```

#### Outputs

Live, after the publish above. `-o json` prints each job whole, as
[`get-job`](#mapbox-tilesets-get-job) does.

```
ID                         COMPLETED  CREATED   CREATED_NICE  CU    FILESIZE  PUBLISHED  PUBLISHED_BY_CLIENT  STAGE    TILESETID  VERSION
dpyt3ho4hxgj4r6wu6o30f5vw  17967287…  1796728…  Tue Dec 08 …  0.66  1612404   17967287…  studio               success  user.tre…  0a497be…

Tips:
  Values are shortened to fit; `-o json` prints each row whole.
  To see one row: mapbox tilesets get-job trees <job-id>
```

A tileset that was never published has no jobs, and the API answers 404.
Live:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: user.7n1k0nijxvqa has no jobs. (HTTP 404)
Fix: Nothing exists at that path. The id may be misspelled, or it may belong to an account other than the one this token is for.
Next: mapbox auth whoami
Docs: https://docs.mapbox.com/api/maps/
```

</td><td>

```json
{"code":"http_404","docs":["https://docs.mapbox.com/api/maps/"],"fix":"Nothing exists at that path. The id may be misspelled, or it may belong to an account other than the one this token is for.","message":"user.7n1k0nijxvqa has no jobs.","next_actions":["mapbox auth whoami"],"request_id":"<request-id>","status":404}
```

</td></tr>
</table>

### `mapbox tilesets list-account-jobs`

The publish jobs of every Tilesets API v2 tileset in the account, newest
first, one page at a time (see [One page at a time](#one-page-at-a-time)).
Jobs of tilesets/v1 tilesets are not listed. Unlike `list-jobs`, nothing
matching is an empty list, not a 404.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--stage <stage>` | Only jobs in this stage: `preprocess`, `queued`, `processing`, `superseded`, `failed`, `success` or `complete`. |
| `--limit <n>` | How many to return on this page, 1 to 500. |
| `--start <cursor>` | The cursor the previous page's `More results` tip names. |

#### Examples

```sh
mapbox tilesets list-account-jobs --username user --limit 2
mapbox tilesets list-account-jobs --username user --stage failed
```

#### Outputs

Live on 2026-12-11, with the account replaced and the cursor cut:

```
ID                         COMPLETED      CREATED        TILESETID
uqvbr3q5yn13x1zp0bznsh1mp  1796992836250  1796992781715  user.cli-desc-1796992545
d4yny1dwmq7xvtoq20h4wwii3  1796992265585  1796992258852  user.cli-playground-1796991923

Tips:
  To see one row: add `--id uqvbr3q5yn13x1zp0bznsh1mp`
  More results: add `--limit 2 --start eyJhY2NvdW50Ijoi…` for the next page.
```

`-o json` prints each job whole:

```json
[{"account":"user","completed":1796992836250,"created":1796992781715,"cu":0.34,"errors":[],"filesize":112,"id":"uqvbr3q5yn13x1zp0bznsh1mp","published_by_client":"studio","stage":"success","tilesetId":"user.cli-desc-1796992545"},{"account":"user","completed":1796992265585,"created":1796992258852,"cu":0.34,"errors":[],"filesize":112,"id":"d4yny1dwmq7xvtoq20h4wwii3","published_by_client":"studio","stage":"success","tilesetId":"user.cli-playground-1796991923"}]
```

The second example, live, with no failed jobs:

```
(none)

Tip: `-o json` for the response as the API sent it.
```

### `mapbox tilesets get-job`

One publish job: its stage, errors and warnings, and the recipe it ran.

#### Parameters

`<id>` is the tileset id within the account, and `<job-id>` the job's id,
as `publish` or `list-jobs` reports it.

`--wait` follows a running job until it has ended: how to resume a wait
that `publish` skipped or that ran out. `--wait-timeout <duration>` sets
how long to, implying `--wait`. `--no-wait`, the default, shows the job as
it is. Waited on, a job that ends as `failed` or `superseded` exits with
`job_failed`. See [Waiting on the server](#waiting-on-the-server).

#### Examples

```sh
mapbox tilesets get-job trees dpyt3ho4hxgj4r6wu6o30f5vw --username user
mapbox tilesets get-job trees dpyt3ho4hxgj4r6wu6o30f5vw --username user --wait
```

#### Outputs

Live, with `-o json`, `layer_stats` cut: it holds per-zoom tile statistics,
most of the 430 lines a terminal prints.

```
{"completed":1796728783076,"created":1796728752000,"created_nice":"Tue Dec 08 2026 11:19:12 GMT+0000 (Coordinated Universal Time)","cu":0.66,"errors":[],"filesize":1612404,"id":"dpyt3ho4hxgj4r6wu6o30f5vw","layer_stats":{…},"published":1796728752000,"published_by_client":"studio","recipe":{"layers":{"jy4b2gwfq6i54jqpnw65":{"features":{"simplification":1},"maxzoom":10,"minzoom":0,"source":"mapbox://datasource/user/jy4b2gwfq6i54jqpnw65/5321189478896780330"}},"version":1},"stage":"success","tilesetId":"user.trees","tileset_precisions":{"10m":61254674.56652712},"version":"0a497bea5fd5ba16","warnings":[]}
```

### `mapbox tilesets get-tilejson`

The TileJSON document for one or more tilesets: bounds, zoom range, layers
and tile URLs.

#### Parameters

`<tileset-id>` is the full id, account included: `user.trees`, or
`mapbox.mapbox-streets-v8`. Several may be given, separated by commas.

`--secure <any>` asks for HTTPS tile URLs. The API ignores the value, but
the flag needs one: `--secure 1`.

#### Examples

```sh
mapbox tilesets get-tilejson user.7n1k0nijxvqa
mapbox tilesets get-tilejson mapbox.mapbox-streets-v8 --secure 1
```

#### Outputs

The `tiles` URLs carry the token the request was made with, so the output
is as private as the token. Live, with the token replaced by `<token>`:

```
{
  "attribution": "",
  "bounds": [
    -180,
    -85.05112877980659,
    180,
    85.0511287798066
  ],
  "center": [
    0,
    0,
    0
  ],
  "created": 1794262892115,
  "created_by_client": "dataworkbench",
  "filesize": 0,
  "format": "pbf",
  "id": "user.7n1k0nijxvqa",
  "mapbox_logo": true,
  "maxzoom": 12,
  "minzoom": 0,
  "modified": 1794262892115,
  "mts": true,
  "name": "earthquakes",
  "private": true,
  "published": null,
  "scheme": "xyz",
  "tilejson": "3.0.0",
  "tiles": [
    "http://a.tiles.mapbox.com/v4/user.7n1k0nijxvqa/{z}/{x}/{y}.vector.pbf?access_token=<token>",
    "http://b.tiles.mapbox.com/v4/user.7n1k0nijxvqa/{z}/{x}/{y}.vector.pbf?access_token=<token>"
  ],
  "tileset_precisions": {
    "free": 0
  },
  "tilesets_api_version": 2,
  "vector_layers": [
    {
      "fields": {},
      "id": "jy4b2gwfq6i54jqpnw65",
      "maxzoom": 22,
      "minzoom": 0,
      "source": "user.7n1k0nijxvqa",
      "source_name": "earthquakes"
    }
  ],
  "webpage": "https://studio.mapbox.com/tilesets/user.7n1k0nijxvqa"
}
```

### `mapbox tilesets get-tile`

One raster tile at standard resolution, 256×256.

#### Parameters

`<tilesets>` may be several ids separated by commas, composited into one
tile. `<z> <x> <y>` are the tile coordinates.

`<format>` is `png`, `pngraw`, `jpg`, `jpeg` or `webp`. `<quality>` is
appended to it rather than being a separate URL segment, so `jpg` with `70`
fetches `.jpg70`; leave it off for the format's default. Both are
positional, in that order.

#### Examples

```sh
mapbox tilesets get-tile mapbox.satellite 2 1 1 png > tile.png
mapbox tilesets get-tile mapbox.satellite 12 2048 1361 jpg 70 > tile.jpg70
```

#### Outputs

Image bytes; redirect to a file. The refusal to print them names an
extension matching what the API sent, which is not always what was asked
for — `mapbox.satellite` is stored as JPEG, so a `png` request still
suggests `out.jpg`.

<table>
<tr><th width="50%">Terminal — refuses</th><th width="50%">Redirected — raw bytes</th></tr>
<tr><td>

```
Error: Response is image/jpeg (9774 bytes).
Refusing to write it to the terminal — redirect
it to a file, e.g. `... > out.jpg`.
```

</td><td>

```
$ mapbox tilesets get-tile mapbox.satellite 2 1 1 png > tile.png
$ file tile.png
tile.png: JPEG image data
```

</td></tr>
</table>

### `mapbox tilesets get-mvt`

One vector tile from one or more Mapbox-hosted tilesets. Up to 15 ids,
comma-separated, composited into a single tile.

#### Parameters

`<format>` is `mvt` or `vector.pbf` — the same bytes under two names.

`--style <owner>/<style-id>[@<timestamp>]` asks the API to filter the tile
to what that style actually draws.

#### Examples

```sh
mapbox tilesets get-mvt mapbox.mapbox-streets-v8 12 2048 1361 mvt > tile.mvt
mapbox tilesets get-mvt mapbox.mapbox-streets-v8,mapbox.mapbox-terrain-v2 \
  12 2048 1361 mvt > composite.mvt
```

#### Outputs

Protobuf bytes; redirect to a file.

<table>
<tr><th width="50%">Terminal — refuses</th><th width="50%">Redirected — raw bytes</th></tr>
<tr><td>

```
Error: Response is application/vnd.mapbox-vector-tile
(80741 bytes). Refusing to write it to the terminal —
redirect it to a file, e.g. `... > out.mvt`.
```

</td><td>

```
$ mapbox tilesets get-mvt … > tile.mvt
$ ls -l tile.mvt
-rw-r--r--  80741  tile.mvt
```

</td></tr>
</table>

### `mapbox tilesets query`

What features a vector tileset has at or near a point.

`query` is a hand-picked name, not the one this command would otherwise
carry: tilequery's own spec spells its one operation's `operationId` after
its own URL path (`getV4TilesetsTilequeryLonLatJson`) rather than after
what it does, and that spec is not this repo's to rename. The name comes
from the maintainer-only decision record instead.

Neither older spelling still runs. `get-v4tilesets-tilequery-lon-lat-json`,
`tilequery get-tilequery` and `tilequery get` were each replaced in turn,
the last one folding the whole command into this group (#116) — see the
`Breaking` entry in the changelog.

#### Parameters

`<tilesets>` may be several ids separated by commas. `<lon>` and `<lat>` are
the point.

| Parameter | Effect |
| --- | --- |
| `--radius <m>` | How far around the point to look. `0` means exactly there. |
| `--limit <n>` | How many features. Default 5, max 50. |
| `--layers <names>` | Only these source layers. |
| `--geometry <type>` | Only `point`, `linestring` or `polygon`. |
| `--dedupe` | Drop duplicate features. On by default; `--dedupe=false` keeps them. |
| `--bands <names>` | Raster-array bands to sample. |
| `--language` / `--worldview` | As in geocoding. |

#### Examples

```sh
mapbox tilesets query \
  mapbox.mapbox-streets-v8 24.94 60.16 --limit 2

mapbox tilesets query \
  mapbox.mapbox-streets-v8 -74.0 40.7 --radius 100 --layers building
```

#### Outputs

GeoJSON — a `FeatureCollection` of what was found. Each feature carries a
`tilequery` property saying how far away it was and which layer it came
from; under `-o text` those render as a numbered list, same shape as
`geocoder`'s. `properties.name` is the label where a layer has one (a POI,
a place, a named road); where it doesn't, a `properties.type` the tileset
sent *as a string* stands in. Only some tilesets provide one — a
raster-array result has neither — so an entry with no name is a normal
answer, not a broken one.

What else a tileset puts in `properties` is its own business, and what the
lines above did not use is shown rather than dropped: every other property,
and everything in the `tilequery` object past `layer` and `distance`, gets
its own `key: value` line under the coordinates, in alphabetical order.
Used is the test, not the name — a POI carrying both `name` and `type` shows
`type` as an attribute, since `name` is what became its label.

The `tilequery` object's own values come in under dotted keys —
`tilequery.band`, `tilequery.zoom` — so that a tileset free to carry a
top-level `zoom` or `geometry` of its own keeps both.

A list of scalars goes on one line, comma-separated. What has structure
inside it does not fit a line at all and is left out: an object, or a list
with objects or lists in it. `-o json` is a flag away for those.

A vector tileset — `height` is one of the `building` layer's attributes, and
reaches the text column as its own line:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
1. building (building) — 0.0 m
   24.94,60.16
   height: 6.2

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"features":[{"geometry":{"coordinates":[24.94,60.16],"type":"Point"},"properties":{"height":6.2,"tilequery":{"distance":0,"layer":"building"},"type":"building"},"type":"Feature"}],"type":"FeatureCollection"}
```

</td></tr>
</table>

A raster-array tileset queried with `--bands` answers with a different
shape: the sampled value under `val` — one number per band, so a list — and
a `tilequery` object naming the band, the zoom it was read at and the units,
with no `type` to stand in for a name and no `distance`. This one is the
spec's own `rasterarray` response example rather than a capture; this
account has no raster-array tileset to query.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
1. (unnamed) (data)
   -122.459,37.7754
   tilequery.band: frame-0
   tilequery.units: m
   tilequery.zoom: 6
   val: 1.23

Tip: `-o json` for the response as the API sent it.
```

</td><td>

```json
{"features":[{"geometry":{"coordinates":[-122.459,37.7754],"type":"Point"},"id":null,"properties":{"tilequery":{"band":"frame-0","layer":"data","units":"m","zoom":6},"val":[1.23]},"type":"Feature"}],"type":"FeatureCollection"}
```

</td></tr>
</table>

---

## Agent skills

Installs the [Mapbox Agent Skills](https://github.com/mapbox/mapbox-agent-skills)
— hand-written domain guidance for coding agents, covering cartography, token
security, style quality, geospatial operations and the mobile and web SDKs.
Twenty skills, each a directory of Markdown.

**Not the same as [`generate-skills`](#generate-skills)**, which is its
neighbor in `--help` and writes something else entirely: that one renders a
skill describing *this CLI's own commands*, from the specs compiled into the
binary. These are about using Mapbox; that one is about using `mapbox`. They
share the destination flags below and nothing else.

Neither command needs a token — the skills repository is public.

`/plugin marketplace add mapbox/mapbox-agent-skills` and
`npx skills add mapbox/mapbox-agent-skills` install the same content and are
not going away. This exists for the environments where npm is unavailable or
unapproved but a signed `mapbox` binary is, and so that people who install the
CLI find out the skills exist at all.

### Where they go

The destination flags are shared with `generate-skills` and behave
identically:

| Parameter | Effect |
| --- | --- |
| `--agent <AGENT>` | Repeatable. Defaults to whichever agents are installed. |
| `--global` | Write to the agent's home directory rather than this project. |
| `--dir <DIR>` | Write here and nowhere else. Conflicts with `--agent` and `--global`. |
| `--ref <REF>` | Branch, tag or commit to install from. Defaults to `main`; a commit SHA pins the install. |

Fifteen agents are known, and at project level most of them read the same
directory:

| Agent | `--agent` | This project | Home |
| --- | --- | --- | --- |
| Claude Code | `claude-code` | `.claude/skills` | `~/.claude/skills` |
| Codex | `codex` | `.agents/skills` | `~/.codex/skills` |
| Amp | `amp` | `.agents/skills` | `$XDG_CONFIG_HOME/agents/skills` |
| Cline | `cline` | `.agents/skills` | `~/.agents/skills` |
| Continue | `continue` | `.continue/skills` | `~/.continue/skills` |
| Cursor | `cursor` | `.agents/skills` | `~/.cursor/skills` |
| Gemini CLI | `gemini-cli` | `.agents/skills` | `~/.gemini/skills` |
| GitHub Copilot | `github-copilot` | `.agents/skills` | `~/.copilot/skills` |
| Goose | `goose` | `.goose/skills` | `$XDG_CONFIG_HOME/goose/skills` |
| Kiro CLI | `kiro-cli` | `.kiro/skills` | `~/.kiro/skills` |
| OpenCode | `opencode` | `.agents/skills` | `$XDG_CONFIG_HOME/opencode/skills` |
| Qwen Code | `qwen-code` | `.qwen/skills` | `~/.qwen/skills` |
| Roo Code | `roo` | `.roo/skills` | `~/.roo/skills` |
| Windsurf | `windsurf` | `.windsurf/skills` | `~/.codeium/windsurf/skills` |
| Zed | `zed` | `.agents/skills` | `~/.agents/skills` |

`.agents/skills` is the converging cross-tool convention; Claude Code is the
holdout. Agents that share a directory are one write, not several, so
`--agent codex --agent cursor --agent zed` installs once.

`CLAUDE_CONFIG_DIR` and `CODEX_HOME` relocate those two agents' directories,
skills included. `$XDG_CONFIG_HOME` falls back to `~/.config` on every
platform, macOS included, because that is where those agents look. An agent
not in the table is what `--dir` is for.

An agent counts as installed when its home directory exists — the presence of
somewhere to read a skill from, not a `PATH` lookup.

**With no `--agent`, no `--global`, and no `--dir`, and no agent detected:**
`no_agent_detected` — both `generate-skills` and `agent-skills
install`/`update`/`uninstall` refuse rather than silently writing nowhere.
`agent-skills list` is the exception: it reports what's published either
way, since it never writes anything.

```
Error: Nowhere to write skills: no --agent was named, and no agent's home directory was found.
Fix: Pass --agent to write for one anyway (claude-code, codex, amp, …), --global to write under its home directory, or --dir to write somewhere specific.
```

An explicit `--agent <name>` for an agent whose home directory genuinely
isn't there is a different case — that's a mistake worth a specific
message of its own, not this code, since something *was* asked for.

---

### `mapbox agent-skills list`

The published skills, with the first part of each description, and a `*` on
the ones already installed at the destinations that apply.

#### Parameters

The same destination flags as `install` — `--agent <AGENT>`, `--global`,
`--dir <DIR>` — and `--ref <REF>`, all described [above](#where-they-go).
Here they decide only which destinations the `*` is checked against.

Unlike `install`, this does not need a destination to exist: it lists what is
published even on a machine with no agent on it.

#### Examples

```sh
mapbox agent-skills list

mapbox agent-skills list --agent claude-code

mapbox agent-skills list --ref v1.0.0
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
20 skills published at mapbox/mapbox-agent-skills@main:
* mapbox-cartography      Expert guidance on map design…
  mapbox-ios-patterns     Official integration patterns…
  mapbox-token-security   Security best practices for…

* already installed here
```

</td><td>

```json
{
  "ref": "main",
  "repository": "mapbox/mapbox-agent-skills",
  "skills": [
    {
      "name": "mapbox-cartography",
      "description": "Expert guidance on map design principles…",
      "installed": [".claude/skills"]
    }
  ]
}
```

</td></tr>
</table>

The text column cuts each description to the line width; `json` carries them
whole.

---

### `mapbox agent-skills install`

Installs skills into every destination that applies. With no `NAME`, installs
all twenty.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `NAME` | Skill to install, repeatable. Defaults to all of them. An unknown name is an error that suggests the nearest published one. |
| `--force` | Replace a skill directory that is already there. |
| `--dry-run` | List the files it would write, then exit without writing them. |

Plus the destination flags and `--ref` [above](#where-they-go).

**An existing skill directory stops the install** — every conflict, across
every destination, is reported before anything is written. It is not a merge
and not an overwrite, because the directory may hold edits. `--force` replaces
it wholesale.

Each skill is written to a staging directory inside the destination and
renamed into place, so an interrupted install leaves either the old directory
or the complete new one. Upstream's `evals/` directory is test tooling and is
never installed. An archive entry that is not a regular file is skipped, and
one whose path would escape the destination stops the extraction outright.

#### Examples

```sh
mapbox agent-skills install

mapbox agent-skills install mapbox-cartography mapbox-token-security

mapbox agent-skills install --agent claude-code --global

mapbox agent-skills install --dir ./skills --ref v1.0.0

mapbox agent-skills install --dry-run
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
Installed 2 skills (9 files) from
mapbox/mapbox-agent-skills@main:
  .claude/skills (Claude Code, this project)
    mapbox-token-security
    mapbox-cartography
```

</td><td>

```json
{
  "dry_run": false,
  "ref": "main",
  "repository": "mapbox/mapbox-agent-skills",
  "skills": ["mapbox-token-security", "mapbox-cartography"],
  "destinations": [
    {
      "root": ".claude/skills",
      "source": "Claude Code, this project",
      "files": [".claude/skills/mapbox-cartography/SKILL.md"]
    }
  ]
}
```

</td></tr>
</table>

`--dry-run` opens with `Dry run — nothing was written.` and sets
`"dry_run": true`; everything else is the same, including the file list.

A conflict is `already_installed`, and names each directory in the way:

```
Error: These skills are already installed:
  ./out/mapbox-cartography
Fix: Pass --force to replace them, or name only the skills you want.
Next: mapbox agent-skills install --force
```

---

### `mapbox agent-skills update`

Re-installs the skills already here and reports what moved. With no `NAME`,
every skill that is installed at the destinations that apply.

It **never installs a skill that is not already there** — that is `install`'s
job, and an update that quietly added twenty directories because upstream
published them would be a different command. Naming one that is not installed
is an error suggesting `install`.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `NAME` | Skill to update, repeatable. Defaults to every skill already here. |
| `--dry-run` | Report what would change, then exit without changing it. |

Plus the destination flags — `--agent <AGENT>`, `--global`, `--dir <DIR>` —
and `--ref <REF>`, all [above](#where-they-go). There is no `--force`:
updating in place is the whole job.

#### What counts as changed

The installed files are compared with the published ones **byte for byte**,
in both directions: a file edited upstream, a file added, and a file left
behind that upstream no longer publishes all count. So does a local edit,
which `update` restores — that is what updating means.

Because it cannot tell an upstream change from one of yours, it **asks before
replacing anything**, at a terminal, the same `[y/N]` question every
destructive command asks; `--yes`/`MAPBOX_YES` answers it in advance and
`--dry-run` reports without asking. A skill installed for two agents is one
skill: the counts and the `updated`/`unchanged` arrays are per skill, and the
destinations say where it went.

There is no lock file and no recorded tree SHA. Upstream's `npx skills` keeps
one so that `update` can avoid *downloading* an unchanged skill; this command
has already downloaded every skill in one tarball before it could consult any
record, so there is nothing left to save, and comparing the bytes answers
exactly rather than approximately. Nothing this command writes has to be kept
in step with another tool's file.

#### Examples

```sh
mapbox agent-skills update

mapbox agent-skills update mapbox-cartography

mapbox agent-skills update --dry-run

mapbox agent-skills update --ref v1.1.0
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
Updated 1 skill from
mapbox/mapbox-agent-skills@main:
  .claude/skills (Claude Code, this project)
    mapbox-cartography
1 already up to date.
```

</td><td>

```json
{
  "dry_run": false,
  "ref": "main",
  "repository": "mapbox/mapbox-agent-skills",
  "updated": ["mapbox-cartography"],
  "unchanged": ["mapbox-token-security"],
  "destinations": [
    {
      "root": ".claude/skills",
      "source": "Claude Code, this project",
      "skills": ["mapbox-cartography"]
    }
  ]
}
```

</td></tr>
</table>

With nothing to do it says `Everything is up to date with
mapbox/mapbox-agent-skills@main.` and `"updated": []`.

---

### `mapbox agent-skills uninstall`

Removes installed skill directories. At least one `NAME` is required — an
empty list is not a license to remove everything.

**This is the one subcommand that makes no request.** It works from what is on
disk, which also means it can remove a skill that has since been unpublished.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `NAME` | Skill to remove, repeatable. Required. |
| `--force` | Remove a directory even though it holds no `SKILL.md`. |
| `--dry-run` | List what it would remove, then exit without removing it. |

Plus the destination flags — `--agent <AGENT>`, `--global`, `--dir <DIR>` —
[above](#where-they-go), which decide where it looks. There is no `--ref`:
nothing is fetched.

#### What stops it removing the wrong thing

There is no manifest, so this cannot know that *this* command installed a
given directory (see [`update`](#mapbox-agent-skills-update) for why there is
no manifest). Three things stand in for one:

- a `NAME` has to be one directory name. `..`, an absolute path and `a/b` are
  refused outright, `--force` included — this command removes directories,
  and `Path::join` on an absolute path replaces the destination rather than
  extending it;
- a directory holding no `SKILL.md` is refused until `--force`, since it is
  not shaped like an installed skill;
- at a terminal it asks before deleting, the same `[y/N]` question every
  destructive command asks — `--yes`/`MAPBOX_YES` answers it in advance;
- `--dry-run` lists the directories first.

A skill installed by `npx skills` looks exactly like one installed here, and
removing it will leave that tool's `.agents/.skill-lock.json` describing a
skill that is gone. Nothing here writes or repairs that file.

#### Examples

```sh
mapbox agent-skills uninstall mapbox-cartography

mapbox agent-skills uninstall mapbox-cartography mapbox-token-security

mapbox agent-skills uninstall mapbox-cartography --dry-run

mapbox agent-skills uninstall mapbox-cartography --global --agent claude-code
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
Removed 1 skill directory:
  .claude/skills/mapbox-cartography
```

</td><td>

```json
{
  "dry_run": false,
  "removed": [".claude/skills/mapbox-cartography"]
}
```

</td></tr>
</table>

`--dry-run` opens with `Dry run — nothing was removed.` and sets
`"dry_run": true`. A name that is not installed is `not_installed` and names
the directories it looked in.

---

## Completion

### `mapbox completion`

Prints a completion script for one shell on stdout. Makes no request, needs
no token, and writes nothing to disk.

The script is generated from the command tree this binary built, so it
completes exactly the commands this build has — a command group a spec sync added
is in it, and the withheld operations in the **Not shipped** column
[above](#api-command-groups) are absent from it for the same reason they are absent
from `--help`. Nothing about it is maintained by hand, and it cannot fall
behind the binary that printed it.

Commands, subcommands and flag names are completed. **Values are not** —
completing a style id, a tileset id or a username would mean an API request
and a live token in the middle of a keystroke.

`--output`/`-o` does not apply: the script is the result, and an envelope
around it would leave it unsourceable. Passing it explicitly earns a warning
on stderr; the ordinary `> file` redirect does not, and an exported
`MAPBOX_OUTPUT` does not.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `<SHELL>` | Required. One of `bash`, `zsh`, `fish`, `powershell`. |

#### Examples

Where each shell looks differs by machine — these are the common places, not
the only ones:

```sh
# bash: any file bash-completion loads
mapbox completion bash > ~/.local/share/bash-completion/completions/mapbox

# zsh: any directory on $fpath, and the filename has to be `_mapbox`
mapbox completion zsh > ~/.zfunc/_mapbox

# fish
mapbox completion fish > ~/.config/fish/completions/mapbox.fish

# for the current shell only, no file
source <(mapbox completion bash)
```

```powershell
# PowerShell: append to the profile, which is what $PROFILE names
mapbox completion powershell | Out-String | Invoke-Expression
mapbox completion powershell >> $PROFILE
```

#### Outputs

The same script in every output mode. The first lines of two of them:

<table>
<tr><th width="50%"><code>mapbox completion bash</code></th><th width="50%"><code>mapbox completion fish</code></th></tr>
<tr><td>

```
_mapbox() {
    local i cur prev opts cmd
    COMPREPLY=()
    if [[ "${BASH_VERSINFO[0]}" -ge 4 ]]; then
        cur="$2"
    else
        cur="${COMP_WORDS[COMP_CWORD]}"
    fi
```

</td><td>

```
complete -c mapbox -n "__fish_mapbox_needs_command" \
  -f -a "styles" -d 'Mapbox Styles API'
complete -c mapbox -n "__fish_mapbox_using_subcommand styles" \
  -f -a "list" -d 'List styles'
```

</td></tr>
</table>

A maintainer-only test harness checks these against the real shells: it
sources each script in the shell it names, and completes a command group, an
operation and a flag in the two that can be driven without a terminal.

---

## Generate skills

### `mapbox generate-skills`

Writes this CLI's own command surface out as an Agent Skill: a `mapbox-cli/`
directory holding `SKILL.md`, an `AGENTS.md` carrying the same prose, and one
`references/<service>.md` per command group. Makes no request and needs no token.

The content is rendered from the command tree this binary built, so it
describes exactly the commands that exist — the operations in the **Not
shipped** column [above](#api-command-groups), and the five liveness probes with
them, are absent from the skill for the same reason they are absent from
`--help`.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--agent <AGENT>` | `claude-code` or `codex`, repeatable. Defaults to every agent whose home directory is present. |
| `--global` | Write under the agent's home directory rather than this project. |
| `--dir <DIR>` | Write here and nowhere else. Conflicts with `--agent` and `--global`. |
| `--service <SERVICE>` | Describe only this command group, repeatable. Defaults to all of them. |
| `--force` | Replace a skill directory holding files this command did not write. |
| `--dry-run` | List the files it would write, then exit without writing them. |
| `CLAUDE_CONFIG_DIR`, `CODEX_HOME` | Where each agent's home directory is, when it is not `~/.claude` / `~/.codex`. |

Without `--global`, a destination is relative to the current directory:
`.claude/skills` for Claude Code, `.agents/skills` for Codex.

#### Examples

```sh
mapbox generate-skills

mapbox generate-skills --agent claude-code --global

mapbox generate-skills --dry-run --dir ./out --service geocoder
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
Dry run — nothing was written.
Would write 3 files under ./out/mapbox-cli:
  SKILL.md
  AGENTS.md
  references/geocoder.md
```

</td><td>

```json
{
  "dry_run": true,
  "skill": "mapbox-cli",
  "destinations": [
    {
      "root": "./out/mapbox-cli",
      "source": null,
      "files": [
        "SKILL.md",
        "AGENTS.md",
        "references/geocoder.md"
      ]
    }
  ]
}
```

</td></tr>
</table>

Without `--dry-run` the first line reads `Wrote 3 files under …`, and `source`
names what chose the destination (`Claude Code, this project`) for anything
but `--dir`.

The directory is replaced whole rather than merged into. Every file carries a
``Generated by `mapbox generate-skills` `` marker in its first kibibyte, and a
directory holding anything without one is refused — with the paths named —
until `--force`.

---

## MCP servers

Registers a Mapbox MCP server — direct tool-calling access to Mapbox's APIs,
not just guidance about them — with a coding agent's own CLI.

**Not the same kind of "install" as [`agent-skills`](#agent-skills) or
[`generate-skills`](#generate-skills).** Those write a directory this CLI
fully owns. An MCP server has to be added to a config store that belongs to
the *client*, which may already list other servers, so this shells out to
the client's own tooling rather than editing that store directly.

Against the hosted Mapbox MCP endpoints only — no token, no npm package, no
Node version to manage. Four clients today, two different ways of driving
them:

- **Claude Code and Codex** each have their own `mcp add`/`mcp get`, so this
  runs that rather than touching either one's config file. The two need
  different argv (`claude mcp add --transport http <name> <url>` vs. `codex
  mcp add <name> --url <url>`), and Codex has a real quirk worth knowing:
  registering a server that advertises OAuth support starts a login flow as
  *part of* `add`, and if that login fails — which it currently does
  against the real Mapbox hosted endpoint, an incompatibility between
  Codex's OAuth client and this server, not something this command can fix
  — the config entry is written anyway. That's reported as `installed, login
  incomplete` (`"status": "installed_login_incomplete"` in JSON) rather
  than either a flat success or a flat failure.
- **VS Code and Cursor** have no `mcp` subcommand at all, but both expose a
  top-level `--add-mcp '<json>'` flag. Neither refuses a duplicate name —
  both would silently overwrite an existing entry under the same name if
  asked to — so this reads each client's own config file directly first
  rather than ever calling that flag for a server already there. Where that
  file lives is genuinely different per client: VS Code keeps a dedicated
  `mcp.json`; Cursor keeps the same data inside `settings.json` under an
  `"mcp"` key. Neither client currently has a working way to register a
  server for one project rather than every one — confirmed directly, not
  assumed — so both always register for every project, and this says so
  rather than pretending otherwise.

An existing server with the same name is left alone rather than replaced,
whichever of the two mechanisms above applies — the same
never-overwrite-what-you-didn't-write rule `agent-skills` follows for a
skill directory someone has edited. A config file that exists but can't be
parsed is reported as such (`config unreadable` /
`"status": "config_unreadable"`) rather than guessed past, since guessing
wrong could mean silently discarding whatever was in it.

### `mapbox mcp list`

Every known server and client, and whether each is already registered.

#### Examples

```sh
mapbox mcp list
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
mapbox          claude-code  not installed
mapbox-devkit   claude-code  not installed
mapbox          codex        not installed
mapbox-devkit   codex        not installed
mapbox          vscode       client not found
mapbox-devkit   vscode       client not found
mapbox          cursor       not installed
mapbox-devkit   cursor       not installed
```

</td><td>

```json
{
  "servers": [
    { "server": "mapbox", "client": "claude-code", "status": "not_installed" },
    { "server": "mapbox-devkit", "client": "claude-code", "status": "not_installed" },
    { "server": "mapbox", "client": "codex", "status": "not_installed" },
    { "server": "mapbox-devkit", "client": "codex", "status": "not_installed" },
    { "server": "mapbox", "client": "vscode", "status": "client_not_found" },
    { "server": "mapbox-devkit", "client": "vscode", "status": "client_not_found" },
    { "server": "mapbox", "client": "cursor", "status": "not_installed" },
    { "server": "mapbox-devkit", "client": "cursor", "status": "not_installed" }
  ]
}
```

</td></tr>
</table>

`client not found` in place of a status is that client's own CLI not being on
`PATH` at all — see [`mcp install`](#mapbox-mcp-install) below for what that
means for installing. `config unreadable` means VS Code's or Cursor's own
config file exists but didn't parse (checked as JSONC, so an ordinary
commented file is not what triggers this). `-o json` spells every status in
snake_case (`not_installed`, `client_not_found`, `config_unreadable`); this
page's prose and the `text` column above use the spaced form for reading,
never for matching against.

---

### `mapbox mcp install`

Registers every known server for every detected client. With no `--client`
named and no known client's CLI reachable at all, this is an error —
`mcp_client_not_found`, exit 1 — rather than a silent no-op; see the end of
this section for its exact shape. A client named explicitly, or detected,
but whose CLI goes unreachable partway through (or whose config can't be
read) is different: that one pair is skipped and named, the rest of the run
continues.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--server <SERVER>` | Repeatable. Defaults to every known server (`mapbox`, `mapbox-devkit`). |
| `--client <CLIENT>` | Repeatable. Defaults to whichever clients are detected. One of `claude-code`, `codex`, `vscode`, `cursor`. |
| `--global` | Register for every project rather than just this one. Only Claude Code (`--scope user`) draws that distinction — the other three currently register for every project regardless. |
| `--dry-run` | Report what would be installed, then exit without installing it. |

#### Examples

```sh
mapbox mcp install

mapbox mcp install --server mapbox --client vscode

mapbox mcp install --server mapbox --global

mapbox mcp install --dry-run
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
Mapbox MCP: https://mcp.mapbox.com/mcp for Claude Code — installed.
Mapbox DevKit MCP: https://mcp-devkit.mapbox.com/mcp for Claude Code — installed.
Mapbox MCP: https://mcp.mapbox.com/mcp for Codex — installed, login incomplete.
Mapbox MCP: https://mcp.mapbox.com/mcp for VS Code — installed.
```

</td><td>

```json
{
  "results": [
    { "server": "mapbox", "client": "claude-code", "status": "installed" },
    { "server": "mapbox-devkit", "client": "claude-code", "status": "installed" },
    { "server": "mapbox", "client": "codex", "status": "installed_login_incomplete", "error": "..." },
    { "server": "mapbox", "client": "vscode", "status": "installed" }
  ]
}
```

</td></tr>
</table>

Run again, `installed` reads `already installed` (`already_installed` in
JSON) for each — the server is left exactly as it is, nothing is re-written.
`--dry-run` reads `would install` (`would_install`) instead of attempting
anything. A client whose CLI isn't reachable reads `is not on PATH, skipped`
(`"status": "client_not_found"`) rather than stopping the rest of the run,
and one whose config exists but couldn't be parsed (VS Code, Cursor) reads
`'s config could not be read, skipped` (`"status": "config_unreadable"`),
also without stopping the rest of the run. A registration that actually
fails reads `failed`, with the detail in `"error"`, and makes the whole
command exit 1 once everything has been attempted and reported — a skipped
pair (client not found, config unreadable) does not count toward that,
since nothing was attempted there to call a failure.

With no `--client` named and no known client's CLI reachable at all, this is
an error rather than a silent no-op — `mcp_client_not_found` in `-o json`,
naming the clients it looked for:

```
Error: No supported coding-agent CLI was found: claude-code, codex, vscode, cursor.
Fix: Install one of these CLIs, or pass --client to name one anyway (claude-code, codex, vscode, cursor).
```

---

## Uninstall

### `mapbox uninstall`

Removes the `mapbox` binary this process is running from — `std::env::current_exe()`,
not a path guessed from `PATH` or `scripts/install.sh`'s default. Nothing
else: stored credentials, other profiles' lock files, and the separately
installed `tilesets` binary all survive. Run `mapbox auth logout` first if
the credential store should go too.

At a terminal it asks before deleting, the same `[y/N]` `--yes` /
`MAPBOX_YES` question every other destructive command asks; piped or
scripted, it proceeds without asking, like everything else in this CLI.

On Unix the file is gone by the time the command returns — unlinking a
binary that is still executing is allowed; the process keeps its open
handle until it exits. Windows locks a running executable's file, so there
the deletion happens in a detached helper after this process exits, and the
message says so rather than claiming the file is already gone.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--dry-run` | Describe what this would delete, then exit without deleting it. |

#### Examples

```sh
mapbox uninstall

mapbox uninstall --yes

mapbox uninstall --dry-run
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
Removed /home/user/.local/bin/mapbox.
```

</td><td>

```json
{
  "path": "/home/user/.local/bin/mapbox",
  "removed": true
}
```

</td></tr>
</table>

`--dry-run` prints `Dry run — nothing was changed.\nWould delete …` and
`{ "dry_run": true, "path": … }` instead.

---

## Config

Settings that persist across shells and sessions — `~/.mapbox/config.json`
(or `$MAPBOX_CONFIG_DIR`), written the same way credentials are. Most are
the persisted form of an environment variable that only lasts for the shell
it was set in, and stay in every future shell instead.

| Key | Default | What it controls |
| --- | --- | --- |
| `update-check` | `on` | The update notice; mirrors `MAPBOX_NO_UPDATE_CHECK` (see [Update notices](../README.md#update-notices)) |
| `history` | `on` | [Command history](../README.md#command-history), read by `mapbox history`; `MAPBOX_HISTORY=0` or `=1` overrides it for a session |
| `log` | `off` | [Diagnostic logs](../README.md#diagnostic-logs), shown by `mapbox history show`; `MAPBOX_LOG=1` or `=0` overrides it for a session. Needs `history` on: `config set log on` with history off fails with `history_required` |
| `telemetry` | `on` | Telemetry — the run's event, the `User-Agent` markers and the update notice; mirrors `MAPBOX_CLI_NO_TELEMETRY` (see [Privacy](../README.md#privacy)) |
| `upload-concurrency` | `4` | How many parts of a [multipart datasource upload](#mapbox-db-datasources-upload) are sent at once, from 1 to 16 |

### `mapbox config get`

Prints a setting's current value: `on` in `text` mode, `true`/`false` in
`json`; `upload-concurrency` is a number in both. Reading an unset `update-check` reports `on` — its default — rather
than failing, the same forgiving read the update-check cache itself uses.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `<key>` | Which setting to read: `update-check`, `history`, `log`, `telemetry` or `upload-concurrency`. |

#### Examples

```sh
mapbox config get update-check
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
on
```

</td><td>

```json
{
  "key": "update-check",
  "value": true
}
```

</td></tr>
</table>

### `mapbox config set`

Persists a setting to `~/.mapbox/config.json`, so it survives across shells
without an environment variable.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `<key>` | Which setting to change: `update-check`, `history`, `log`, `telemetry` or `upload-concurrency`. |
| `<value>` | `on` or `off`; for `upload-concurrency`, a number from 1 to 16. Any other value is a usage error (exit 2), and nothing is written. |

#### Examples

```sh
mapbox config set update-check off

mapbox config set update-check on
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
update-check set to off.
```

</td><td>

```json
{
  "key": "update-check",
  "value": false
}
```

</td></tr>
</table>

### `mapbox config list`

Lists every setting and its current value — `get` answers one key at a
time, this answers all of them in one call, falling back to each one's
default the same way `get` does.

#### Parameters

None.

#### Examples

```sh
mapbox config list
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
update-check        on
history             on
log                 off
telemetry           on
upload-concurrency  4
```

</td><td>

```json
[
  {
    "key": "update-check",
    "value": true
  },
  {
    "key": "history",
    "value": true
  },
  {
    "key": "log",
    "value": false
  },
  {
    "key": "telemetry",
    "value": true
  },
  {
    "key": "upload-concurrency",
    "value": 4
  }
]
```

</td></tr>
</table>

### `mapbox config unset`

Clears a setting back to its default, rather than setting it to that
default value explicitly. The difference matters the next time this CLI
changes what a setting's default is: a cleared key picks up the new
default, a key explicitly set to the old default value does not.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `<key>` | Which setting to clear: `update-check`, `history`, `log`, `telemetry` or `upload-concurrency`. |

#### Examples

```sh
mapbox config unset update-check
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
update-check cleared, now on (default).
```

</td><td>

```json
{
  "key": "update-check",
  "value": true
}
```

</td></tr>
</table>

---

## History

The runs [command history](../README.md#command-history) recorded on this
machine over the last 30 days, up to 10 MB: which command ran, how it ended, how long it
took and the request ids support can look up. Argument values are never
recorded, so a run shows as its command path — `mapbox search forward`,
not what was searched for. History is on by default; with it off
(`mapbox config set history off`), both commands find nothing and say why
on stderr. Neither makes a request or needs a token, and neither is itself
recorded — nor are `--help`, `--version`, `completion` or a run under
`sudo`.

History is also the way in to [diagnostic logs](../README.md#diagnostic-logs):
there is no separate command for them. `history show` includes a run's log
when one was captured and is still kept.

### `mapbox history list`

The most recent runs, newest first: a short id, when it ran (UTC), its exit
code and its command path, with `[log]` after a run whose diagnostic log was
captured (`diagnosticsCaptured` in `json`). `json` gives each run's full
`id`, which `history show` also accepts shortened to any prefix that names
one run.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--limit <n>` | How many runs to list. Defaults to `20`; `0` lists every recorded run. |

#### Examples

```sh
mapbox history list

mapbox history list --limit 0
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
ID        TIME                      EXIT  COMMAND
49d6ec63  2026-09-28T11:26:38.569Z     2  mapbox styles
2c67e6a1  2026-09-28T11:26:38.515Z     1  mapbox styles list  [log]
```

</td><td>

```json
[
  {
    "command": [
      "styles"
    ],
    "durationMs": 42,
    "errorCode": "usage",
    "exitCode": 2,
    "id": "49d6ec63-719d-4844-9005-a201fa9902c3",
    "time": "2026-09-28T11:26:38.569Z"
  },
  {
    "command": [
      "styles",
      "list"
    ],
    "diagnosticsCaptured": true,
    "durationMs": 191,
    "errorCode": "http_401",
    "exitCode": 1,
    "id": "2c67e6a1-0e32-4037-9c49-3fd21a62fab5",
    "time": "2026-09-28T11:26:38.515Z"
  }
]
```

</td></tr>
</table>

### `mapbox history show`

Everything recorded about one run — its command path, how it ended, its
error code, how many requests it made and the ids of the last five — and
what became of its diagnostic log, as `diagnostics.status` in `json`:

| `status` | Meaning |
| --- | --- |
| `captured` | The log is in `diagnostics.log`: the command line with tokens redacted, which token was used, each request and the error message. |
| `not_captured` | Diagnostic logging was off for this run. |
| `unavailable` | A log was captured but has since expired or been removed to keep diagnostic logs under 100 MB. |

An id that names no run fails with `history_not_found`; a prefix shared by
several fails with `history_ambiguous_id`; with nothing recorded yet,
`show` with no id fails with `history_empty`.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `[id]` | The run's id, or any prefix of it that names one run. The newest run when left out. |

#### Examples

```sh
mapbox history show

mapbox history show 2c67e6a1
```

#### Outputs

A run whose log was captured:

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
Run       2c67e6a1-0e32-4037-9c49-3fd21a62fab5
Time      2026-09-28T11:26:38.515Z (mapbox 0.3.0)
Command   mapbox styles list
Exit      1 after 191 ms
Error     http_401
Requests  1
  request id Aa-RR5_S57xRecEYSj1rtfOCcwjDVNCnA8eUvLDFDf824mdVExRDDg==
Log       mapbox styles list --username example --token <redacted>
  token flag, pk, account example
  GET https://api.mapbox.com/styles/v1/example?access_token=<redacted> -> 401 in 149 ms (request id Aa-RR5_S57xRecEYSj1rtfOCcwjDVNCnA8eUvLDFDf824mdVExRDDg==)
  0 bytes to stdout
  error http_401: Not Authorized - Invalid Token
```

</td><td>

```json
{
  "command": [
    "styles",
    "list"
  ],
  "diagnostics": {
    "log": {
      "argv": [
        "styles",
        "list",
        "--username",
        "example",
        "--token",
        "<redacted>"
      ],
      "auth": {
        "account": "example",
        "source": "flag",
        "type": "pk"
      },
      "error": {
        "code": "http_401",
        "message": "Not Authorized - Invalid Token"
      },
      "requests": [
        {
          "durationMs": 149,
          "method": "GET",
          "requestId": "Aa-RR5_S57xRecEYSj1rtfOCcwjDVNCnA8eUvLDFDf824mdVExRDDg==",
          "status": 401,
          "url": "https://api.mapbox.com/styles/v1/example?access_token=<redacted>"
        }
      ],
      "stdoutBytes": 0
    },
    "status": "captured"
  },
  "durationMs": 191,
  "errorCode": "http_401",
  "exitCode": 1,
  "id": "2c67e6a1-0e32-4037-9c49-3fd21a62fab5",
  "invocation": "execute",
  "requestCount": 1,
  "requestIds": [
    "Aa-RR5_S57xRecEYSj1rtfOCcwjDVNCnA8eUvLDFDf824mdVExRDDg=="
  ],
  "time": "2026-09-28T11:26:38.515Z",
  "version": "0.3.0"
}
```

</td></tr>
</table>

Without a log, the last line of `text` says why, and `json` carries only
the status:

```
Log       not captured: diagnostic logging was off for this run (`mapbox config set log on` captures the next ones)
Log       no longer available: it expired or was removed to keep diagnostic logs under 100 MB
```

---

## Commands

Finding a command by what it does. Both read the same command surface
`mapbox --schema` describes, so they cover every command this build has,
and both are local: no request and no token. `json` gives each command as
`{command, summary}`, plus a `score` from `search`; `mapbox <command>
--schema` has the rest.

### `mapbox commands search`

The commands that match a task, best first. It is keyword matching, not a
model: each word of the query is matched against a command's name, summary
and description, its group's description and its arguments' help, with a
command's name counting most. A word can be a prefix (`geo`), a different
ending of the same stem (`geocoding` for `geocoder`) or one typo away
(`uplaod`), unless some command's text uses the word as it is: "match" is a
word, not a typo for "batch". A plural matches its singular. A few common
words stand in for the ones commands use ("remove" for "delete", "rename"
for "update").
Words like "how", "my", "to" and "mapbox" are ignored. It cannot find a
command whose text uses none of the query's words, so a query names the
action and the thing acted on: "upload a font", not "get my typeface onto
Mapbox". Matches far below the best one are left out. A task no command
does usually still comes back with a few weak guesses, so check the
summaries before running one.

Under `json`, each match has a `score` from 0 to 1: how much of the query
the command's own text covers. 1 means its name and summary use every word
of the query, a few tenths is a word found elsewhere, and under 0.1 is
barely a match. It is not a confidence, so don't use it as a cutoff: the
right command can score lower than a wrong one on another query.

The query can be quoted or not. One with no words at all, such as an
empty string, is a usage error (exit 2). No match is not an error: `text`
prints nothing and says so on stderr, `json` prints `[]`, and both exit 0. The
`commands` group itself is left out of the results. Telemetry records the
query's length, never its text.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `<query>...` | What you want to do, in a few words. |
| `--limit <n>` | How many matches to show. Defaults to `5`; `0` shows every match. |

#### Examples

```sh
mapbox commands search upload a font

mapbox commands search "snap a gps trace to roads"

mapbox commands search tiles --limit 0
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
COMMAND              SUMMARY
mapbox fonts upload  Upload a font
mapbox fonts list    List fonts for an owner
mapbox fonts delete  Delete a font
```

</td><td>

```json
[
  {
    "command": "mapbox fonts upload",
    "score": 1.0,
    "summary": "Upload a font"
  },
  {
    "command": "mapbox fonts list",
    "score": 0.65,
    "summary": "List fonts for an owner"
  },
  ...
]
```

</td></tr>
</table>

### `mapbox commands list`

Every command with its summary, sorted by name.

#### Examples

```sh
mapbox commands list
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
COMMAND                         SUMMARY
mapbox accounts list-scopes     List scopes
mapbox accounts list-tokens     List tokens
mapbox accounts retrieve-token  Retrieve a token
...
```

</td><td>

```json
[
  {
    "command": "mapbox accounts list-scopes",
    "summary": "List scopes"
  },
  {
    "command": "mapbox accounts list-tokens",
    "summary": "List tokens"
  },
  ...
]
```

</td></tr>
</table>

## Doctor

### `mapbox doctor`

A read-only snapshot of what the next command would see: which token wins
and its state, which proxy variables are in effect, and where the
update-check and telemetry switches currently stand. `auth whoami` answers
which token the next command will use; this answers the rest of what
commonly goes wrong before a real command finds out the hard way — a proxy
variable that silently isn't doing what someone thinks, or a switch
resolving to something other than what was intended.

Nothing here is sent unless `--verify` asks for the one check that needs a
request — the same precedent `auth whoami --verify` sets.

`Proxy:` names which of `HTTPS_PROXY`/`HTTP_PROXY`/`ALL_PROXY`/`NO_PROXY` are
set — upper- or lowercase, exactly those two spellings each, which is what
`reqwest` itself reads. It answers "is a proxy variable set", not "would
this request actually use one" — `NO_PROXY` can exempt `api.mapbox.com`
specifically, a scheme-specific variable only ever applied to that scheme
in the first place, and on macOS a proxy configured only through system
Network settings (rather than an environment variable) is invisible here
even though `reqwest` would still use it.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--verify` | Also check that `api.mapbox.com` is reachable, through the same client and proxy handling every other request uses. Honors `--timeout`/`MAPBOX_TIMEOUT` like any other request; defaults to 5 seconds when neither is given, since this is a diagnostic someone is waiting on, not a request whose payload bounds a longer budget. |

#### Examples

```sh
mapbox doctor

mapbox doctor --verify
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
mapbox 0.3.0 (production)
Token:         available, from login (sk)
Proxy:         none set
Update check:  on
Telemetry:     on
```

</td><td>

```json
{
  "build": { "version": "0.3.0", "channel": "production" },
  "proxy": { "active": [] },
  "switches": {
    "telemetry_allowed": true,
    "telemetry_persisted": true,
    "update_check_env_opt_out": false,
    "update_check_persisted": true
  },
  "token": {
    "available": true,
    "source": "login",
    "account": "user",
    "usage": "sk",
    "expires_at": 1788276540
  }
}
```

</td></tr>
</table>

In `switches`, `telemetry_allowed` is `MAPBOX_CLI_NO_TELEMETRY` alone and
`telemetry_persisted` is `mapbox config set telemetry`; telemetry is on only
when both are `true`.

With `--verify`, a `connectivity` object joins the JSON and a `Reachable:`
line joins the text — `{ "reachable": true, "status": 200 }`, or `{
"reachable": false }` (plus an `error` field under `--debug`) when the
request itself failed rather than answered.

---

## Usage

### `mapbox usage`

Usage per Mapbox product, by day, for the account or one token. Calls the
Statistics API (`GET /statistics/v1`), which needs the `statistics:read`
scope. `mapbox auth login` requests it by default now; log in again if
your stored token predates that. Also takes `--token-id <id>` for one
token's usage instead of the whole account — see `mapbox accounts
list-tokens` for ids.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `--period-start <YYYY-MM-DD>` | Start of the usage period, inclusive. Defaults to 30 days ago. |
| `--period-end <YYYY-MM-DD>` | End of the usage period, inclusive. Defaults to today. At most 31 days after `--period-start`. |
| `--dimensions <list>` | Also break each product's usage down by these, comma-separated: `browsers`, `countries`, `hosts`. Shows in `-o json` only; without it each product's `dimensions` is `{}`. |
| `--product <name>` | Only show this product. Matches the API's own name for it case-insensitively, exactly or as a substring (e.g. `"search box"` matches `"Search Box API - Requests"`) — run without it first to see which names had usage. Client-side: the API has no such filter itself. |
| `--daily` | List each product's usage day by day instead of a sparkline. Only changes `-o text`; `-o json` always has the daily figures. |

#### Examples

```sh
mapbox usage

mapbox usage --period-start 2026-01-01 --period-end 2026-01-31

mapbox usage --product "Vector Tiles API"

mapbox usage --product "Vector Tiles API" --daily
```

#### Outputs

Run live. Numbers below are made up — the real response carries actual traffic
figures, which do not belong in a page committed to the repo — but the
shape, including the sort order (busiest product first), the sparkline, and
every line `-o text` prints around the table, is exactly what came back.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Usage · 2026-08-09 → 2026-09-08

PRODUCT                TOTAL  DAILY TREND
Directions API    67,840,000  ▄▅▇▆▆▆▆▇▇▇▇▆▆▆▅▇▇▇▇▇▇▆▆▆▇▇▇▇▇▇▆  peak 2,618,385/day
Matrix API        45,260,000  ▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇▇  peak 1,460,000/day
Vector Tiles API       6,300  ▁▁▁▁▁▁▇▁▁▁▁▁▁▄▁▁▁▄▁▁▄▁▁▁▁▁▁▁▁▁▁  peak 3,300/day

31 active days · generated 2026-09-08 09:49 UTC

Tips:
  `-o json` for the exact per-day numbers; add `--dimensions browsers,countries,hosts` for the per-browser/country/host breakdown.
  `--daily` for the day-by-day numbers here instead of a sparkline.
  `--product "Directions API"` narrows to one product.
```

</td><td>

```json
{
  "data": {
    "period": { "start": "2026-08-09", "end": "2026-09-08" },
    "token_id": null,
    "activeDays": ["2026-08-09", "…", "2026-09-08"],
    "products": {
      "Directions API": {
        "daily": [{ "date": "2026-08-09", "usage": 1993852 }, "…"],
        "dimensions": { "browsers": ["…"], "countries": ["…"], "hosts": ["…"] }
      },
      "Matrix API": { "daily": ["…"], "dimensions": { "…": "…" } },
      "Vector Tiles API": { "daily": ["…"], "dimensions": { "…": "…" } }
    }
  },
  "generated_at": "2026-09-08T09:49:10.827Z"
}
```

</td></tr>
</table>

The JSON was captured before the API made the breakdown opt-in. Today each
product's `dimensions` is filled in only for the keys `--dimensions` names,
and is `{}` without it. The response also carries `next_period_start`, which
the API currently always sends as `null`.

`-o text`'s table is this CLI's own summary (`render_text` in
`src/account_usage.rs`), not `render_human` in `src/output/render.rs`: the
response nests a `daily` array and a `dimensions` object under each product,
too deep for that generic renderer, which would fall back to the same pretty
JSON `-o json` prints. Each row is a product's total for the period plus a
sparkline of its daily values — a padded one: a day the API's `daily` array
leaves out (it omits a day rather than sending `usage: 0` for it) still gets
its own zero-height glyph at the right position in the line, computed from
`data.period`'s own start and end, so every product's line is the same
width. Bars scale from zero to the product's own busiest day, the way
ratatui's sparkline scales, so a bar's height is proportional to its value
and a product used the same amount every day is at the top every day
(`Matrix API` above). Since every row is to its own scale, each line ends
with `peak N/day`, the day's usage its tallest bar stands for. A day with any
usage is never drawn as the zero glyph.
Rows stack one per line, and the tallest bar stops at `▇` rather than `█`,
which leaves a gap under the row above so the products don't run
together. At a terminal the bars are in the accent color over a muted
baseline. Exact per-day numbers and the per-browser/country/host
breakdown (with `--dimensions`) are left to `-o json`; `--product` narrows the whole response,
both columns, to one product's row. A 403 covers two different causes the
API doesn't otherwise distinguish: the token missing `statistics:read` — a
login from before the scope was added, most likely, and fixed by logging in
again — or, less commonly, an account with no access to the Statistics API
at all, which needs Mapbox support. A 401 means the token itself is missing
or invalid.

`--daily` swaps every product's sparkline row for its own day-by-day
listing — same total, same period, newest day first, no `DAILY TREND`
column header (there is no single column to head), and each day
right-padded to the widest number in that product's own series rather than
across all products:

```
mapbox usage --product "Directions API" --daily
```

```
Usage · 2026-08-09 → 2026-09-08

Directions API — total 67,840,000
  2026-09-08  2,185,000
  …
  2026-08-11  2,200,000
  2026-08-10  2,150,000
  2026-08-09  2,100,000

31 active days · generated 2026-09-08 09:49 UTC

Tips:
  `-o json --dimensions browsers,countries,hosts` for the per-browser/country/host breakdown.
```

`-o json` is unaffected by `--daily` — the day-by-day figures are already
there under each product's `daily` array either way, which is why the tip
list drops the `--daily` suggestion once it's already in effect.

---

## Workflows

A workflow is a named, multi-step recipe of `mapbox` commands and scripts,
defined in a `workflow.yaml`. The format and the rules a workflow directory
follows are in [workflow/README.md](../workflow/README.md).

**Beta.** The commands, the `schema: 1` format and the published workflows
may change or be removed in any release. Every `mapbox workflow` subcommand opens with this line on
stderr:

```
Beta: `mapbox workflow` may change or be removed in any release.
```

In text mode, `list`, `show` and `install` end with tips on stderr, naming
the command to run next. `mapbox generate-skills` leaves the `workflow`
commands out of the skill it writes, so that an agent is not taught a command
nobody should rely on yet.

None ships inside the binary. `install` copies one into
`~/.mapbox/workflows/<name>/`, and every other subcommand works on what is
installed there.

**On Windows**, CI runs workflows with command steps and `sh` script steps,
but no published workflow has been run there. A script step runs the
interpreter its extension names, and Windows ships none of them: `.sh` needs
an `sh` on `PATH`, such as Git Bash's, and `.py` needs `python3`, which the
python.org installer does not add (it adds `python` and `py`). So
`copy-style` runs on Windows only where `python3` is on `PATH`. A missing
interpreter fails the step with `` `python3` is not installed or not on
PATH ``.

---

### `mapbox workflow list`

Lists the installed workflows. One that no longer loads, because a file was
edited by hand or this CLI no longer reads its format, is listed with its
error instead of a summary.

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
NAME        VERSION  SUMMARY
copy-style  0.1.0    Copy a style, with its fonts and icons, from one account to another
```

</td><td>

```json
[
  {
    "commit": "4c8dd090573afc073465ab66f105088156cf92cb",
    "name": "copy-style",
    "path": "/Users/me/.mapbox/workflows/copy-style",
    "source": "github:mapbox/mapbox-cli@main",
    "summary": "Copy a style, with its fonts and icons, from one account to another",
    "version": "0.1.0"
  }
]
```

</td></tr>
</table>

---

### `mapbox workflow show`

Describes an installed workflow, in the same layout for every one: its name
and summary, its description, its inputs with their types and defaults, its
steps, and the installed copy's version, the CLI it requires, and where it
came from. When a step names a command or
an argument this build no longer has, the problems are listed after the steps
and under `problems`. Script steps are marked as running as you, and each
step's `kind` is `command` or `script`. How a description is written is in
[workflow/README.md](../workflow/README.md#description).

#### Parameters

| Parameter | Effect |
| --- | --- |
| `NAME` | Name of an installed workflow. |

---

### `mapbox workflow install`

Installs a workflow from GitHub or from a local directory. Everything is read
and checked before anything is written: the layout, the `workflow.yaml`, and
every command step against this build's commands. A workflow that fails any
of these is `invalid_workflow`, with every problem listed at once. So is one
whose `requires` names a newer CLI than this one, with that as the only
problem.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `SOURCE` | A workflow name, looked up in the repository's `workflow/<name>/`, or a path to a local workflow directory: anything with a `/` or starting with `.`. |
| `--repo` | GitHub repository to install from, as `OWNER/REPO`. Defaults to `mapbox/mapbox-cli`. |
| `--ref` | Branch, tag or commit to install from. Defaults to `main`. |
| `--force` | Replace a workflow that is already installed. |
| `--dry-run` | Check the workflow and list the files it would write, then exit. |

The ref is resolved to a commit first, and that commit is read as one tarball
through the GitHub API, so a branch that moves in between cannot mix the two.
The commit is recorded beside the workflow in `.install.json` and reported as
`commit` by `install`, `list` and `show` (`null` for a local install).
`mapbox/mapbox-cli` is public and needs no token. For a private repository
named with `--repo`, set `GH_TOKEN` or `GITHUB_TOKEN`. It is sent only to
`api.github.com`. Without one, a private repository answers 404,
exactly as a ref that does not exist does, and the error says both.

**An installed workflow stops the install** unless `--force` is given. The new
copy is staged and renamed into place, and the old one is moved aside until
then and moved back if that fails, so a failed install leaves the old copy.
One interrupted between the two moves leaves the old copy aside, and the next
`mapbox workflow` command puts it back. Only regular files are taken. A symlink in a local
directory is refused, and an archive entry whose path would leave the
workflow's directory stops the read.

**Only install a workflow you trust.** Its steps run as you, with your
credentials and every stored profile, and a script step runs whatever its
interpreter does. `install` lists the scripts a workflow runs. From
`mapbox/mapbox-cli` or a local directory it installs without asking, and so
does a `--ref` whose commit is on `mapbox/mapbox-cli`'s `main`. Anything else,
including another `--repo`, a pull request's `pull/N/head` or a commit off
`main`, asks first at a terminal; without one it refuses with
`confirmation_required` unless `--yes` is given. `MAPBOX_YES` does not answer
this question; only the typed flag does.

#### Examples

```sh
mapbox workflow install copy-style

mapbox workflow install copy-style --ref workflow-copy-style-0.1.0

export GITHUB_TOKEN="$(gh auth token)"
mapbox workflow install sync-tilesets --repo my-org/private-workflows

mapbox workflow install ./workflow/copy-style --force
```

#### Outputs

<table>
<tr><th width="50%"><code>text</code></th><th width="50%"><code>json</code></th></tr>
<tr><td>

```
Installed copy-style

Version  0.1.0
Source   ~/dev/cli/workflow/copy-style
Path     ~/.mapbox/workflows/copy-style
Files    README.md, scripts/copy_style.py, workflow.yaml
Scripts  python3 scripts/copy_style.py
```

</td><td>

```json
{
  "commit": null,
  "dry_run": false,
  "files": [
    "README.md",
    "scripts/copy_style.py",
    "workflow.yaml"
  ],
  "name": "copy-style",
  "path": "/Users/me/.mapbox/workflows/copy-style",
  "scripts": [
    "python3 scripts/copy_style.py"
  ],
  "source": "/Users/me/dev/cli/workflow/copy-style",
  "version": "0.1.0"
}
```

</td></tr>
</table>

---

### `mapbox workflow uninstall`

Removes an installed workflow's directory. At a terminal it asks first, and
`--yes` skips the question. Only a directory `install` wrote under
`~/.mapbox/workflows/` is removed.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `NAME` | Name of an installed workflow, or the directory it was installed from, which names it by its directory name. The directory itself is not touched. |
| `--dry-run` | Say what it would remove, then exit without removing it. |

---

### `mapbox workflow run`

Runs an installed workflow's steps in order. The first step that fails stops
the run with `workflow_failed`, naming the step, and exit code 1. A failed
command step's own error is under `cause`, and its message, status and advice
are the run's. On Unix, a SIGTERM to the run is passed on to the running step
as an interrupt after two seconds, so a hung step does not outlive a CI
timeout. It reaches the step's own process only, so a shell step waiting on a
long command of its own runs until that command ends. A run that is the
terminal's foreground passes nothing on, since a Ctrl-C there reached the
step already.

#### Parameters

| Parameter | Effect |
| --- | --- |
| `NAME` | Name of an installed workflow. |
| `--<input>` | One flag per input the workflow declares, spelled with dashes (`style_id` is `--style-id`). Required, typed and defaulted as its `workflow.yaml` says. `mapbox workflow run <name> --help` lists them. |
| `--dry-run` | Check the workflow and its inputs and print the plan. Runs only the steps marked `dry_run`, and skips the rest. A marked script step really runs, as you and with your credentials. |

The flags come from the installed workflow's definition, read before the
command line is parsed, so a missing input, a misspelled flag or a value of the
wrong type is a usage error (exit 2), as on any other command. They are not in
`--schema` or in the shell completion, which describe the command tree without
reading `~/.mapbox/workflows/`. `workflow show` lists them for any installed
workflow.

**stdout holds only the result**: the workflow's `outputs`, or the last
step's output if it declares none, rendered like any other result. Each
step's progress and anything a step writes to stderr go to stderr. At a
terminal, each step shows its title, the details its script reports, and a
spinner that becomes `✓` or `✗` with the time it took; anywhere else, each
step is one `[n/total]` line followed by its details, with no escape codes.
`--quiet` keeps each step's title, how it ended and its warnings, and drops
its details. `workflow/README.md` describes how a script reports progress,
details and warnings.

A workflow that declares `result` prints it in text mode instead of the
outputs as fields; `-o json` always prints the outputs.

Each command step is this binary run again with `--output json`, so it
resolves its token and applies its timeouts as the same command typed by
hand would, and appears in `mapbox history` as its own run. The globals given
to `workflow run` (`--profile`, `--username`, `--use-login`, `--timeout`,
`--yes`, `--debug`, `--token`) reach every command step that does not set its
own. A token typed as `--token` goes to the step's environment, not its
command line.

#### Examples

```sh
mapbox workflow run copy-style \
  --style-id cmm28c5rm00bj01qz9hwp69qc \
  --from-profile source \
  --to-profile target

mapbox workflow run copy-style --style-id cmm28c5rm00bj01qz9hwp69qc \
  --from-profile source --to-profile target --dry-run
```

`--dry-run` prints the plan: the inputs as they were read, and each step with
its arguments as written. A step marked `dry_run` in its `workflow.yaml` runs
for real, so the plan can show what the rest would do with real data: a
command step only if its command is known to change nothing (an API command
that sends a `GET`, or a local read such as `config list`), and a script
step with
`MAPBOX_WORKFLOW_DRY_RUN=1` in its environment and the promise to write
nothing. The CLI cannot check that promise: a script step runs as you, with
your credentials, in a dry run as in a real one. Their outputs are under `results` in `-o json`. Every other step is
skipped. `copy-style` marks all of its steps, so its dry run downloads the
style and lists what it would upload:

```
$ mapbox workflow run copy-style --style-id cmums8rlh000301s96498hnju \
    --from-profile default --to-profile default --dry-run
🗺️  mapbox · v0.3.0
────────────────────────────────────────
Beta: `mapbox workflow` may change or be removed in any release.

▸ Check the source login  mapbox auth status
  ✓ 0.0s

▸ Check the target login  mapbox auth status
  ✓ 0.0s

▸ Download the style  mapbox styles download
    Saved style.zip (965 KB)
  ✓ 0.3s

▸ List the target account's fonts  mapbox fonts list
  ✓ 0.1s

▸ Plan the copy
    Found 561 icons and 1 custom font
    Font Yellow Banana Regular is already in zhuwenlong; it will be skipped
  ✓ 0.2s

▸ Copy the fonts, the style and its icons
    Would copy the style into zhuwenlong as "CLI copy test: Helsinki Evening · CLI Blog Demo":
      skip font Yellow Banana Regular (already in zhuwenlong)
      create the style
      upload 561 icons in 23 batches
      point its sprite and glyphs at zhuwenlong
  ✓ 0.1s

Dry run — only the steps marked dry_run ran. Would run copy-style:

Inputs
  from_profile  default
  name          (none)
  style_id      cmums8rlh000301s96498hnju
  to_profile    default

Steps
  1. Check the source login                   mapbox auth status (ran in this dry run)
  2. Check the target login                   mapbox auth status (ran in this dry run)
  3. Download the style                       mapbox styles download (ran in this dry run)
  4. List the target account's fonts          mapbox fonts list (ran in this dry run)
  5. Plan the copy                            python3 scripts/copy_style.py (ran its script in this dry run)
  6. Copy the fonts, the style and its icons  python3 scripts/copy_style.py (ran its script in this dry run)
```

---

## Errors

Errors go to **stderr in both modes**, and a failure writes nothing to
stdout — a redirected file is either a complete result or empty, never half
of each.

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: Not Authorized - Invalid Token (HTTP 401)
{
  "error_code": "INVALID_TOKEN",
  "message": "Not Authorized - Invalid Token"
}
Fix: The token was passed with `--token`, which outranks both MAPBOX_ACCESS_TOKEN and your login — so signing in again would change nothing. Check the token you passed, or drop the flag to use one of the others.
Next: mapbox auth whoami
Docs: https://docs.mapbox.com/api/search/geocoding-v6/
      https://docs.mapbox.com/api/accounts/tokens/
```

</td><td>

```json
{"body":{"error_code":"INVALID_TOKEN","message":"Not Authorized - Invalid Token"},"code":"http_401","docs":["https://docs.mapbox.com/api/search/geocoding-v6/","https://docs.mapbox.com/api/accounts/tokens/"],"fix":"The token was passed with `--token`, which outranks both MAPBOX_ACCESS_TOKEN and your login — so signing in again would change nothing. Check the token you passed, or drop the flag to use one of the others.","message":"Not Authorized - Invalid Token","next_actions":["mapbox auth whoami"],"status":401}
```

</td></tr>
</table>

A failure that is about the request rather than the credential names the
command that answers it — here a style id that does not exist, and the
listing the ids that do exist come from:

<table>
<tr><th width="50%">Terminal — <code>-o text</code></th><th width="50%">Agent — <code>-o json</code></th></tr>
<tr><td>

```
Error: Style not found (HTTP 404)
Fix: Nothing exists at that path. The id may be misspelled, or it may belong to an account other than the one this token is for.
Next: mapbox styles list --username user
      mapbox auth whoami
Docs: https://docs.mapbox.com/api/maps/styles/
```

</td><td>

```json
{"code":"http_404","docs":["https://docs.mapbox.com/api/maps/styles/"],"fix":"Nothing exists at that path. The id may be misspelled, or it may belong to an account other than the one this token is for.","message":"Style not found","next_actions":["mapbox styles list --username user","mapbox auth whoami"],"status":404}
```

</td></tr>
</table>

### Codes a caller can branch on

The error is the whole document — there is no `{"error": …}` wrapper, since
stderr carries nothing else machine-readable and stdout never carries a
failure. It always carries `code` and `message`. It carries `status` and
`body` when the failure came from an API response — `body` only when it says
something the message does not.

Three further fields carry what to do about it, each present only when there
is something to say. An empty list is never sent: a missing key already
answers "was this computed?".

| Field | Holds |
| --- | --- |
| `fix` | One line: why it failed, and what would make it work. |
| `next_actions` | Commands to run, and nothing else — no prose to strip before running one. |
| `docs` | The pages that bear on the failure: the command's own, plus the tokens page when it was the credential that was refused. |
| `request_id` | The response's request id, for quoting to Mapbox support. |

`request_id` is the one field whose two renderings differ on purpose. Under
`-o json` it is there on **every** failure that carried one, whatever the
status, because a caller logging failures wants it on all of them and a field
costs nothing to ignore. Under `-o text` it is printed for a **5xx only**:

```
Error: Internal server error (HTTP 500)
Fix: The service failed rather than refusing the request. Retry, and check https://status.mapbox.com if it persists.
Request ID: 01JC8K3Q7V9XZ4M2 (quote this to Mapbox support)
```

That is the failure a person escalates, and the id is what lets support find
the request in their logs. A 404 on a mistyped id is the reader's own to fix,
so an id under it would be noise on the common case.

The id is whatever identified the response: `x-request-id` from a service
that sends one, and otherwise `x-amz-cf-id`, the CloudFront id every Mapbox
response carries. Quote it as printed — support can trace either.

`mapbox agent-skills` is the one command whose failures carry no
`request_id`, and deliberately: it fetches from GitHub, which identifies
requests with its own header that Mapbox support cannot look up.

The advice is keyed on the HTTP status, with the command filling in what only
it knows — and it is read off the parsed spec, so a suggestion can only name
a command that exists. A 404 names the listing its ids come from, and the
account the failed request used. A 400 or 422 names `--schema`, which prints
what the command accepts without spending a request. A 403 asks about the
scope and the account, since the token was accepted there. A 5xx says to
retry and where to check whether the platform is degraded. A 401 is the
exception to the keying: its answer depends on which of `--token`, the
environment and a stored login supplied the token that failed, so it is
written where that is known (`src/auth.rs`) rather than in the status table
(`src/remedy.rs`). The example above is the typed-flag case, and the advice
names the flag rather than offering a login that could not outrank it.

| Code | Raised when |
| --- | --- |
| `http_<status>` | The API answered non-2xx. Carries `status` and the response `body`. |
| `request_failed` | Transport failure — proxy, DNS, TLS. Never carries the URL, because the access token rides in its query string. |

The CLI honors `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and `NO_PROXY`, and
needs no proxy configuration of its own. Two things that look like network
faults and are not:

- **`HTTP_PROXY` alone does not carry Mapbox requests.** Every base URL is
  `https`, and that variable covers `http` URLs only — so a request goes
  direct and a proxy-only network refuses it. `HTTPS_PROXY` or `ALL_PROXY` is
  the one to set.
- **SOCKS is not supported.** `ALL_PROXY=socks5://…` fails rather than being
  ignored, with `unsupported scheme socks5` in the message. `tests/proxy.rs`
  pins that wording, because a bare "the network failed" on a machine where
  every other tool works is the expensive version of this answer.

| `request_timed_out` | The request ran out of its time budget. Its own code because it is the one transport failure worth retrying or raising `--timeout` for. |
| `missing_path_parameters` | A `{username}`/`{owner}`/`{account}` placeholder went unresolved. |
| `invalid_path_parameter` | A path parameter was `.` or `..`, which would move the request to a different endpoint. Other URL syntax in a path parameter (`/`, `?`, `#`, `\`) is percent-encoded rather than refused, so it names a segment instead of changing the URL's shape. |
| `invalid_data` | `--data` was not valid JSON, or a `@<path>`/`@-` body was empty. |
| `invalid_file` | Input could not be read: a file named by `--file` or by `--data @<path>`, the file given to `db datasources upload`, which is also refused when it is empty, or the file or stdin `db datasources validate-geojson` checks, including a path there that is not a regular file. Also a `@<path>` that is not valid UTF-8, which a JSON body has to be. |
| `invalid_geojson` | `db datasources validate-geojson` found an invalid feature, or input it cannot read as GeoJSON. For an invalid feature, the message names its index, counted from 0. |
| `file_too_large` | The file given to `db datasources upload` is over the size it can upload, now 1024 MiB, or over 300 MiB with `--singlepart`. Nothing was sent. |
| `file_changed` | The file given to `db datasources upload` changed size while it was sent. If it shrank before all of it was sent, the request ended early and nothing was ingested. A multipart upload is then not committed, so nothing was ingested either. Otherwise the upload was committed with the bytes there were at the start, and `next_actions` names its `upload-status`. |
| `upload_failed` | An upload ended as `failed` or `retry`: `db datasources upload` committed it and the API said so, or a wait on `db datasources upload-status` saw it. The message carries the API's reason. |
| `unexpected_response` | `db datasources upload` got a 2xx answer it can't use. A body that isn't JSON or has no upload id means the upload was committed anyway, so check the datasource's branches with `get` rather than running the command again. An upload of another type than `singlepart` means nothing was ingested, as does a multipart upload's start with no upload id, or a part with no `etag`. Also a wait's status check answered with something that isn't JSON. |
| `wait_timeout` | A wait ran out of time, set by `--wait-timeout` or 30m. The work carries on at the server; `next_actions` names the command that checks on it and waits again. See [Waiting on the server](#waiting-on-the-server). |
| `job_failed` | `tilesets publish --wait` or `tilesets get-job --wait` saw the job end as `failed` or `superseded`. The message carries the job's errors. |
| `binary_response` | The response was bytes and stdout is a terminal. Redirect it to a file. |
| `missing_subcommand` | A command group was named with no operation. |
| `cancelled` | A delete was declined at the confirmation prompt, and nothing was sent; or `workflow run` was interrupted (Ctrl-C, or on Unix SIGTERM or SIGHUP), and the steps after the current one did not run. |
| `cli_token_unavailable` | A command that prefers the CLI's own token (`report`) could not use it — it could not be fetched, or it is revoked and no new one is published yet — and you have no token of your own to fall back to. |
| `cli_token_forbidden` | This API refused the CLI's own token, even after fetching it afresh, and you have no token of your own to fall back to. |
| `usage` | Anything else clap rejected, or flags a command refuses together, such as `workflow install --ref` with a local directory. Exit code 2, not 1. |
| `confirmation_required` | `workflow install` from a source the CLI does not vouch for (another repository, or a `--ref` not on `mapbox/mapbox-cli`'s `main`), with no terminal to ask on and no typed `--yes`. Nothing was installed. |
| `invalid_workflow` | A workflow failed `install`'s checks, or no longer passes them at `show` or `run`: its layout, its `workflow.yaml`, a command step against this build's commands, or a `requires` naming a newer CLI. Every problem is listed. |
| `workflow_failed` | A step of `workflow run` failed, and the steps after it did not run. When a command step failed, `cause` holds that command's own error document, so its `code` (an `http_<status>`, say) can still be branched on. |
| `workflow_not_found` | The repository has no `workflow/<name>/`. The message lists the workflows it does have. |
| `already_installed` | `workflow install` or `agent-skills install` would replace what is already there. `--force` replaces a workflow. |
| `workflow_not_installed` | `show`, `run` or `uninstall` named a workflow that is not installed. |
| `invalid_name` | A workflow name that is not lower-case letters, digits and dashes. |
| `invalid_repo` | `--repo` is not `OWNER/REPO`. |
| `invalid_ref` | `--ref` holds characters a branch, tag or commit cannot. |
| `invalid_input` | A workflow input's value does not fit its type. |
| `unsafe_archive` | A path in the downloaded archive would leave the workflow's directory. Nothing was installed. |
| `error` | Unclassified. |

Exit codes: `0` success, `1` runtime failure, `2` usage error.

`--help` and `--version` are exempt — clap renders both, in every mode.
