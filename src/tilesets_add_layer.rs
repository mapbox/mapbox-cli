//! `mapbox tilesets add-layer`: adds a datasource to a tileset's recipe as a
//! new layer, uploading a local file into a new datasource first when given
//! one.
//!
//! The defaults copy Data Workbench's "Upload data", so a layer added here
//! and one added there look the same: a random 20-character datasource id,
//! the file name without its extension as the display name, a layer named
//! after the datasource, and the same layer settings. Like Workbench, it
//! doesn't publish: Workbench shows a tileset's working recipe.
//!
//! Every check runs before anything is created, so a refusal leaves the
//! account as it was. The recipe is read and checked again just before it is
//! written, since an upload can take minutes; a refusal then leaves the new
//! datasource behind, and the error says so. `update-recipe` replaces the whole
//! recipe and has no conditional write, so a change made between that read
//! and the write is still lost.
//!
//! It sends the specs' own operations: `get-recipe`, `get` and
//! `update-recipe` from the tilesets spec, and the datasources spec's `get`,
//! `create` and upload steps, the upload itself through
//! `datasources_upload::send`.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::builder::NonEmptyStringValueParser;
use clap::{value_parser, Arg, ArgGroup, ArgMatches, Command};
use reqwest::blocking::Body;
use serde_json::{json, Value};

use crate::datasources_upload::{
    self, Answer, Planned, Sender, Sent, Steps, Token, Upload, UploadOperation,
};
use crate::executor::{self, RunFlags};
use crate::http::{self, Payload};
use crate::output::{self, style, CliError, Mode};
use crate::remedy::{self, Remedy};
use crate::spec::{Operation, ServiceSpec};
use crate::wait;

pub const SERVICE: &str = "tilesets";
pub const COMMAND: &str = "add-layer";

/// Named as the generated tilesets commands name theirs, so the shared 404
/// advice can read it.
const ID_ARG: &str = "id";
const FILE_ARG: &str = "file";
const DATASOURCE_ARG: &str = "datasource";
const LAYER_ARG: &str = "layer";
const MINZOOM_ARG: &str = "minzoom";
const MAXZOOM_ARG: &str = "maxzoom";

/// Data Workbench's layer settings, from `appendDataSource` in
/// console-monorepo's `libs/map-data`.
const DEFAULT_MINZOOM: u8 = 0;
const DEFAULT_MAXZOOM: u8 = 12;
const SIMPLIFICATION: u8 = 1;
/// The highest zoom the tilesets spec allows a layer.
const MAX_ZOOM: u8 = 16;
/// Workbench refuses a 21st layer (`MAX_DATASOURCES_PER_TILESET`).
const MAX_LAYERS: usize = 20;
/// Workbench's `randomDatasourceId`: 20 characters of `[0-9a-z]`.
const ID_LENGTH: usize = 20;
const ID_ALPHABET: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// Sends the tilesets requests to this base URL instead of the spec's, as
/// `datasources_upload::BASE_URL_ENV` does the datasources ones. A
/// production build ignores both.
const BASE_URL_ENV: &str = "MAPBOX_INTERNAL_TILESETS_URL";

const LAYER_EXISTS: &str = "layer_exists";
const TOO_MANY_LAYERS: &str = "too_many_layers";
const DATASOURCE_EXISTS: &str = "datasource_exists";
const UNEXPECTED_RESPONSE: &str = "unexpected_response";

const DRY_RUN_HELP: &str = "Print the requests this would send, then exit without sending them";

/// The tilesets operations this sends, by their command names.
struct TilesetSteps<'a> {
    get: &'a Operation,
    get_recipe: &'a Operation,
    update_recipe: &'a Operation,
}

impl<'a> TilesetSteps<'a> {
    /// `None` if the spec lost one of them, which leaves `add-layer` out of
    /// the command tree. `the_bundled_specs_have_every_step` fails CI first.
    fn of(svc: &'a ServiceSpec) -> Option<Self> {
        let find = |name: &str| svc.operations.iter().find(|op| op.command_path == [name]);
        Some(TilesetSteps {
            get: find("get")?,
            get_recipe: find("get-recipe")?,
            update_recipe: find("update-recipe")?,
        })
    }
}

/// `db` is the datasources spec, which the command needs as much as its own.
pub fn command(tilesets: &ServiceSpec, db: &ServiceSpec) -> Option<Command> {
    let steps = TilesetSteps::of(tilesets)?;
    Steps::of(db)?;
    let id_help = steps
        .get_recipe
        .path_params
        .iter()
        .find(|param| param.name == ID_ARG)
        .map(crate::help_text)
        .unwrap_or_default();
    let zoom = || value_parser!(u8).range(0..=i64::from(MAX_ZOOM));

    Some(
        Command::new(COMMAND)
            .about("Add a local file or a datasource to a tileset as a new layer")
            .long_about(crate::with_docs_link(
                format!(
                    "Add a local file or a datasource to a tileset as a new layer, without \
                     publishing. Data Workbench shows the layer at once.\n\n\
                     With `--file`, the file is uploaded to a new datasource, the command waits \
                     until it is ingested, then adds the layer. With only `--datasource`, an \
                     existing datasource is added and nothing is uploaded.\n\n\
                     The defaults match Data Workbench's \"Upload data\": a random \
                     {ID_LENGTH}-character datasource id, the file name without its extension as \
                     the datasource's display name, a layer named after the datasource, zoom \
                     {DEFAULT_MINZOOM} to {DEFAULT_MAXZOOM}, and simplification \
                     {SIMPLIFICATION}. Existing layers are kept. For other layer settings, use \
                     `get-recipe` and `update-recipe`.\n\n\
                     Nothing is created or changed if the layer name is taken, the tileset \
                     already has {MAX_LAYERS} layers, or the datasource given with `--file` \
                     already exists. The first two are checked again after an upload, since \
                     the recipe may change meanwhile; failing then leaves the new datasource \
                     in place."
                ),
                SERVICE,
            ))
            .arg(Arg::new(ID_ARG).required(true).help(id_help))
            .arg(
                Arg::new(FILE_ARG)
                    .long(FILE_ARG)
                    .value_name("PATH")
                    .value_parser(value_parser!(PathBuf))
                    .help(format!(
                        "A local file to upload to a new datasource, up to {} MiB",
                        datasources_upload::MAX_FILE_SIZE_MIB
                    )),
            )
            .arg(
                Arg::new(DATASOURCE_ARG)
                    .long(DATASOURCE_ARG)
                    .value_name("ID")
                    .value_parser(NonEmptyStringValueParser::new())
                    .help(
                        "The datasource to add. With `--file`, the id of the new datasource; \
                         defaults to a random one",
                    ),
            )
            .group(
                ArgGroup::new("source")
                    .args([FILE_ARG, DATASOURCE_ARG])
                    .required(true)
                    .multiple(true),
            )
            .arg(
                Arg::new(LAYER_ARG)
                    .long(LAYER_ARG)
                    .value_name("NAME")
                    .value_parser(NonEmptyStringValueParser::new())
                    .help("The new layer's name. Defaults to the datasource id"),
            )
            .arg(
                Arg::new(MINZOOM_ARG)
                    .long(MINZOOM_ARG)
                    .value_name("ZOOM")
                    .value_parser(zoom())
                    .default_value(DEFAULT_MINZOOM.to_string())
                    .help("The layer's lowest zoom, 0 to 16"),
            )
            .arg(
                Arg::new(MAXZOOM_ARG)
                    .long(MAXZOOM_ARG)
                    .value_name("ZOOM")
                    .value_parser(zoom())
                    .default_value(DEFAULT_MAXZOOM.to_string())
                    .help("The layer's highest zoom, 0 to 16"),
            )
            .arg(executor::dry_run_arg(DRY_RUN_HELP)),
    )
}

/// What the command line asked for.
struct Request<'a> {
    tileset: &'a str,
    file: Option<&'a Path>,
    datasource: String,
    /// The datasource id was made up here rather than given.
    generated: bool,
    layer: String,
    minzoom: u8,
    maxzoom: u8,
}

impl<'a> Request<'a> {
    fn from(matches: &'a ArgMatches) -> Result<Self> {
        let file = matches.get_one::<PathBuf>(FILE_ARG).map(PathBuf::as_path);
        let given = matches.get_one::<String>(DATASOURCE_ARG).cloned();
        let generated = given.is_none();
        let datasource = given.unwrap_or_else(random_datasource_id);
        let layer = matches
            .get_one::<String>(LAYER_ARG)
            .cloned()
            .unwrap_or_else(|| datasource.clone());
        let minzoom = *matches.get_one::<u8>(MINZOOM_ARG).expect("has a default");
        let maxzoom = *matches.get_one::<u8>(MAXZOOM_ARG).expect("has a default");
        if minzoom > maxzoom {
            return Err(CliError::new(
                "usage",
                format!("`--minzoom {minzoom}` is above `--maxzoom {maxzoom}`"),
            )
            .into());
        }
        Ok(Request {
            tileset: matches
                .get_one::<String>(ID_ARG)
                .expect("the id is required"),
            file,
            datasource,
            generated,
            layer,
            minzoom,
            maxzoom,
        })
    }

    /// The recipe entry for the new layer, as Workbench writes it: the source
    /// names no branch, so it reads the datasource's default one.
    fn layer_config(&self, account: &str) -> Value {
        json!({
            "source": format!("mapbox://datasource/{account}/{}", self.datasource),
            "minzoom": self.minzoom,
            "maxzoom": self.maxzoom,
            "features": { "simplification": SIMPLIFICATION },
        })
    }

    /// This command again, for an existing datasource: what finishes the job
    /// once `datasource` has data. The account is spelled out because it may
    /// have been typed rather than stored.
    fn with_existing_datasource(&self, username: Option<&str>) -> String {
        let layer = (self.layer != self.datasource).then_some(self.layer.as_str());
        self.with_existing_datasource_as(layer, username)
    }

    /// The same command naming `layer`, or naming none.
    fn with_existing_datasource_as(&self, layer: Option<&str>, username: Option<&str>) -> String {
        let mut command = format!(
            "mapbox {SERVICE} {COMMAND} {} --datasource {}",
            remedy::shell_quoted(self.tileset),
            remedy::shell_quoted(&self.datasource)
        );
        if let Some(layer) = layer {
            command.push_str(&format!(" --layer {}", remedy::shell_quoted(layer)));
        }
        if self.minzoom != DEFAULT_MINZOOM {
            command.push_str(&format!(" --minzoom {}", self.minzoom));
        }
        if self.maxzoom != DEFAULT_MAXZOOM {
            command.push_str(&format!(" --maxzoom {}", self.maxzoom));
        }
        if let Some(username) = username {
            command.push_str(&format!(" --username {}", remedy::shell_quoted(username)));
        }
        command
    }
}

/// `cafes.geojson.gz` → `cafes.geojson`, as Workbench's `removeFileExtension`
/// does. `None` where that leaves nothing, which Workbench doesn't send.
fn display_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy();
    let stem = match name.rfind('.') {
        Some(dot) => &name[..dot],
        None => &name,
    };
    (!stem.is_empty()).then(|| stem.to_string())
}

/// Rejection sampling keeps each character equally likely: 252 is the
/// largest multiple of 36 a byte holds.
fn random_datasource_id() -> String {
    let mut id = String::with_capacity(ID_LENGTH);
    while id.len() < ID_LENGTH {
        let byte: u8 = rand::random();
        if usize::from(byte) < ID_ALPHABET.len() * 7 {
            id.push(char::from(
                ID_ALPHABET[usize::from(byte) % ID_ALPHABET.len()],
            ));
        }
    }
    id
}

/// `auth_fix` adds the token's advice to a 401 or 403, as it does for
/// `datasources_upload::run`.
#[allow(clippy::too_many_arguments)]
pub fn run(
    tilesets: &ServiceSpec,
    db: &ServiceSpec,
    matches: &ArgMatches,
    mut token: Token<'_>,
    auth_fix: &dyn Fn(anyhow::Error) -> anyhow::Error,
    flags: RunFlags,
    mode: Mode,
    clock: &dyn wait::Clock,
) -> Result<()> {
    let username = token.username;
    let tilesets_redirected = http::url_override(BASE_URL_ENV)
        .map(|base| datasources_upload::pointed_at(tilesets, &base));
    let db_redirected = http::url_override(datasources_upload::BASE_URL_ENV)
        .map(|base| datasources_upload::pointed_at(db, &base));
    let tilesets = tilesets_redirected.as_ref().unwrap_or(tilesets);
    let db = db_redirected.as_ref().unwrap_or(db);
    let steps = TilesetSteps::of(tilesets).expect("`add-layer` is only a command with every step");
    let db_steps = Steps::of(db).expect("`add-layer` is only a command with every step");

    let request = Request::from(matches)?;
    let size = match request.file {
        Some(path) => Some(datasources_upload::uploadable_size(path)?),
        None => None,
    };
    let upload_of = |path, size| -> Result<Upload<'_>> {
        Ok(Upload {
            id: &request.datasource,
            path,
            size,
            transport: datasources_upload::transport(path, size, false, datasources_upload::SIZES)?,
            concurrency: crate::config::upload_concurrency(),
            params: vec![],
            operation: UploadOperation::Append,
            limit: Some(wait::DEFAULT_LIMIT),
        })
    };

    let tileset = [(ID_ARG, request.tileset)];
    let recipe_url = executor::operation_url(steps.get_recipe, username, &tileset)?;
    let tileset_url = executor::operation_url(steps.get, username, &tileset)?;
    let update_url = executor::operation_url(steps.update_recipe, username, &tileset)?;
    let datasource = [(ID_ARG, request.datasource.as_str())];
    let datasource_url = executor::operation_url(db_steps.get, username, &datasource)?;
    let create_url = executor::operation_url(db_steps.create, username, &datasource)?;
    // `operation_url` has filled the account into each URL above, so there is
    // one by now.
    let account = username.expect("the URLs above need an account");
    let layer_config = request.layer_config(account);

    let extra = executor::extra_query_from_env();

    if flags.dry_run {
        let query = datasources_upload::with_token(token.token.as_deref(), &extra);
        if token.token.is_none() {
            output::progress(
                "Note: no access token was resolved, so the real requests would be unauthenticated.",
            );
        }
        let mut planned = vec![
            Planned::new("GET", &recipe_url, &query),
            Planned::new("GET", &tileset_url, &query)
                .note("only if the tileset has no recipe, to tell it apart from no tileset"),
        ];
        match (request.file, size) {
            (Some(path), Some(size)) => {
                let body = create_body(path);
                planned.push(Planned::new("POST", &create_url, &query).note(&body.to_string()));
                let upload = upload_of(path, size)?;
                planned.extend(datasources_upload::planned_upload(
                    &db_steps, username, &upload, &query,
                )?);
                planned.push(Planned::new("GET", &recipe_url, &query).note(
                    "again once the upload is ingested, just before the write, and the \
                             tileset too if there is still no recipe",
                ));
            }
            _ => planned.push(Planned::new("GET", &datasource_url, &query)),
        }
        planned.push(
            Planned::new("PUT", &update_url, &query)
                .note("the recipe as read, with the layer below added"),
        );
        return describe(mode, &request, account, &layer_config, &planned);
    }

    let client = http::client_for(Some(SERVICE))?;
    let sender = Sender {
        client: &client,
        flags,
        matches,
        username,
        auth_fix,
    };
    let tilesets_api = TilesetsApi {
        sender: &sender,
        steps: &steps,
        recipe_url: &recipe_url,
        tileset_url: &tileset_url,
        update_url: &update_url,
    };

    let qualified = format!("{account}.{}", request.tileset);
    step(&format!("Checking tileset `{qualified}`."));
    let query = datasources_upload::with_token(token.current(), &extra);
    let recipe = tilesets_api.read_recipe(&query)?;
    check_room(recipe.as_ref(), &request, false, username)?;

    let created = match (request.file, size) {
        (Some(path), Some(size)) => {
            create_datasource(&sender, &db_steps, &request, path, &create_url, &query)?;
            // Ctrl-C ends the process without unwinding, so the way back has
            // to be on screen before the upload starts.
            output::progress(&style::dim_prose(
                &format!(
                    "If this is stopped, `{}` adds the datasource once it has data.",
                    request.with_existing_datasource(username)
                ),
                style::enabled(std::io::stderr().is_terminal()),
            ));
            let upload = upload_of(path, size)?;
            let state = match datasources_upload::send(
                &sender,
                &db_steps,
                &upload,
                &mut token,
                &extra,
                mode,
                (clock, &crate::wait::SystemClock),
            ) {
                Ok(Sent::Answered(state) | Sent::Waited(state)) => state,
                Err(err) => return Err(unfinished(err, &request, username)),
            };
            if let Some(err) =
                datasources_upload::failure(&state, Some(&request.datasource), username)
            {
                return Err(unfinished(err, &request, username));
            }
            true
        }
        _ => {
            ensure_datasource_exists(&sender, &db_steps, &request, &datasource_url, &query)?;
            false
        }
    };

    // An upload can take minutes, and the recipe may have changed meanwhile.
    let recipe = if created {
        let query = datasources_upload::with_token(token.current(), &extra);
        let recipe = tilesets_api
            .read_recipe(&query)
            .map_err(|err| unfinished(err, &request, username))?;
        check_room(recipe.as_ref(), &request, true, username)?;
        recipe
    } else {
        recipe
    };

    let mut recipe = recipe.unwrap_or_else(|| json!({ "version": 1, "layers": {} }));
    if !recipe["layers"].is_object() {
        recipe["layers"] = json!({});
    }
    recipe["layers"][&request.layer] = layer_config;

    step(&format!(
        "Adding layer `{}` to tileset `{qualified}`.",
        request.layer
    ));
    let query = datasources_upload::with_token(token.current(), &extra);
    let written = tilesets_api.write_recipe(&query, &recipe).map_err(|err| {
        if created {
            unfinished(err, &request, username)
        } else {
            err
        }
    })?;

    let created_note = if created {
        format!(" from new datasource `{}`", request.datasource)
    } else {
        format!(" from datasource `{}`", request.datasource)
    };
    let color = output::result_in_color();
    let text = format!(
        "{}\n{}",
        style::code_spans(
            &format!(
                "Added layer `{}` to tileset `{qualified}`{created_note}.",
                request.layer
            ),
            color
        ),
        style::dim_prose(
            &format!(
                "It isn't published: Data Workbench shows it now, and `mapbox tilesets publish \
                 {}` publishes it.",
                remedy::shell_quoted(request.tileset)
            ),
            color
        ),
    );
    output::emit(
        mode,
        &text,
        json!({
            "tileset": qualified,
            "layer": request.layer,
            "datasource": request.datasource,
            "created_datasource": created,
            // The API's answer: the stored recipe and its new preview version.
            "recipe": written["recipe"],
            "version": written["version"],
        }),
    )
}

/// The create request's body: the display name, when there is one.
fn create_body(path: &Path) -> Value {
    match display_name(path) {
        Some(name) => json!({ "display_name": name }),
        None => json!({}),
    }
}

/// Refuses a layer the recipe can't take. `after_upload` when the datasource
/// was already created and uploaded to, so the error says what is left to do.
fn check_room(
    recipe: Option<&Value>,
    request: &Request<'_>,
    after_upload: bool,
    username: Option<&str>,
) -> Result<()> {
    let layers = recipe
        .and_then(|recipe| recipe["layers"].as_object())
        .cloned()
        .unwrap_or_default();
    let refusal = if layers.contains_key(&request.layer) {
        CliError::new(
            LAYER_EXISTS,
            format!(
                "Tileset `{}` already has a layer named `{}`",
                request.tileset, request.layer
            ),
        )
        .with_remedy(Remedy::default().with_fix(
            "Name the new one with `--layer`. To change the existing layer, edit the recipe \
             with `get-recipe` and `update-recipe`.",
        ))
    } else if layers.len() >= MAX_LAYERS {
        CliError::new(
            TOO_MANY_LAYERS,
            format!(
                "Tileset `{}` already has {} layers, the most Data Workbench allows",
                request.tileset,
                layers.len()
            ),
        )
        .with_remedy(Remedy::default().with_fix(
            "Remove a layer with `get-recipe` and `update-recipe` first, or add this one to \
             another tileset.",
        ))
    } else {
        return Ok(());
    };
    if after_upload {
        return Err(unfinished(refusal.into(), request, username));
    }
    let mut refusal = refusal;
    refusal.fix = refusal.fix.map(|fix| format!("Nothing was changed. {fix}"));
    Err(refusal.into())
}

/// Creates the datasource with its display name, refusing one that exists:
/// uploading into it would add to data that may already be in other tilesets.
fn create_datasource(
    sender: &Sender<'_>,
    steps: &Steps<'_>,
    request: &Request<'_>,
    path: &Path,
    create_url: &str,
    query: &[(String, String)],
) -> Result<()> {
    let body = create_body(path).to_string();
    let created = sender.exchange(
        "POST",
        create_url,
        query,
        Some((Body::from(body), "application/json")),
        sender.budget(Payload::Bounded),
    )?;
    match created.status {
        200..=299 => {
            step(&match display_name(path) {
                Some(name) => format!("Created datasource `{}` ({name}).", request.datasource),
                None => format!("Created datasource `{}`.", request.datasource),
            });
            Ok(())
        }
        409 => {
            let fix = if request.generated {
                "Nothing was changed. The generated id was taken; running the command again \
                 generates another."
                    .to_string()
            } else {
                format!(
                    "Nothing was changed. Leave out `--datasource` for a new random id. To add \
                     data to `{0}`, use `mapbox db datasources upload`; to add `{0}` as it is, \
                     leave out `--file`.",
                    request.datasource
                )
            };
            Err(CliError::new(
                DATASOURCE_EXISTS,
                format!("Datasource `{}` already exists", request.datasource),
            )
            .with_request_id(created.request_id)
            .with_remedy(Remedy::default().with_fix(&fix))
            .into())
        }
        _ => Err(sender.failure(steps.create, &created)),
    }
}

fn ensure_datasource_exists(
    sender: &Sender<'_>,
    steps: &Steps<'_>,
    request: &Request<'_>,
    datasource_url: &str,
    query: &[(String, String)],
) -> Result<()> {
    let found = sender.exchange(
        "GET",
        datasource_url,
        query,
        None,
        sender.budget(Payload::Bounded),
    )?;
    if found.is_success() {
        return Ok(());
    }
    let mut err = sender.failure(steps.get, &found);
    if found.status == 404 {
        if let Some(cli) = err.downcast_mut::<CliError>() {
            // The API's own message stays in the error's detail.
            cli.message = format!("No datasource `{}`", request.datasource);
            cli.fix = Some(
                "Nothing was changed. To upload a file into a new datasource, pass it with \
                 `--file`."
                    .to_string(),
            );
            cli.next_actions
                .push("mapbox db datasources list".to_string());
        }
    }
    Err(err)
}

/// A step on stderr, its ids in the accent where stderr is a terminal.
fn step(message: &str) {
    output::progress(&style::code_spans(
        message,
        style::enabled(std::io::stderr().is_terminal()),
    ));
}

/// An error after the datasource was created: says that it was, and how to
/// finish once it has data.
fn unfinished(err: anyhow::Error, request: &Request<'_>, username: Option<&str>) -> anyhow::Error {
    let mut cli = match err.downcast::<CliError>() {
        Ok(cli) => cli,
        Err(err) => return err,
    };
    let note = format!(
        "Datasource `{}` was created, and the tileset's recipe wasn't changed. Once the \
         datasource has data, the last command below adds it.",
        request.datasource
    );
    // Run as it is, the command would hit the same taken name, so the error
    // shows it with a placeholder rather than offering it to run.
    if cli.code == LAYER_EXISTS {
        cli.fix = Some(format!(
            "Datasource `{}` was created, and the tileset's recipe wasn't changed. To add it \
             under another name, run `{} --layer <name>`.",
            request.datasource,
            request.with_existing_datasource_as(None, username)
        ));
        return cli.into();
    }
    cli.fix = Some(match cli.fix.take() {
        Some(earlier) => format!("{earlier} {note}"),
        None => note,
    });
    cli.next_actions
        .push(request.with_existing_datasource(username));
    cli.into()
}

struct TilesetsApi<'a> {
    sender: &'a Sender<'a>,
    steps: &'a TilesetSteps<'a>,
    recipe_url: &'a str,
    tileset_url: &'a str,
    update_url: &'a str,
}

impl TilesetsApi<'_> {
    /// The working recipe, or `None` when the tileset has none. The API
    /// answers 404 both for that and for no tileset, so the tileset itself is
    /// asked for to tell them apart.
    fn read_recipe(&self, query: &[(String, String)]) -> Result<Option<Value>> {
        let answer = self.send("GET", self.recipe_url, query, None)?;
        if answer.is_success() {
            let body = parse(&answer)?;
            return match body.get("recipe") {
                Some(recipe @ Value::Object(_)) => Ok(Some(recipe.clone())),
                _ => Err(unexpected(&answer, "without a recipe")),
            };
        }
        if answer.status != 404 {
            return Err(self.failure(self.steps.get_recipe, &answer));
        }
        let tileset = self.send("GET", self.tileset_url, query, None)?;
        if tileset.is_success() {
            Ok(None)
        } else {
            Err(self.failure(self.steps.get, &tileset))
        }
    }

    /// The API's answer: the stored recipe and its preview version.
    fn write_recipe(&self, query: &[(String, String)], recipe: &Value) -> Result<Value> {
        let body = (Body::from(recipe.to_string()), "application/json");
        let answer = self.send("PUT", self.update_url, query, Some(body))?;
        if !answer.is_success() {
            return Err(self.failure(self.steps.update_recipe, &answer));
        }
        parse(&answer)
    }

    fn send(
        &self,
        method: &str,
        url: &str,
        query: &[(String, String)],
        body: Option<(Body, &str)>,
    ) -> Result<Answer> {
        self.sender.exchange(
            method,
            url,
            query,
            body,
            self.sender.budget(Payload::Bounded),
        )
    }

    /// The generated commands' advice where it fits. Their 400 and 422
    /// advice points at the operation's own `--schema`, which isn't the
    /// command that was run.
    fn failure(&self, op: &Operation, answer: &Answer) -> anyhow::Error {
        let remedy = match answer.status {
            401 | 403 | 404 | 429 | 500..=599 => remedy::for_http(
                answer.status,
                op,
                self.sender.matches,
                self.sender.username,
                &answer.text,
            ),
            _ => Remedy::default().with_doc(remedy::docs_for_service(SERVICE)),
        };
        (self.sender.auth_fix)(
            CliError::http(answer.status, &answer.text)
                .with_request_id(answer.request_id.clone())
                .with_remedy(remedy)
                .into(),
        )
    }
}

fn parse(answer: &Answer) -> Result<Value> {
    serde_json::from_str(&answer.text)
        .map_err(|e| unexpected(answer, &format!("that isn't JSON: {e}")))
}

fn unexpected(answer: &Answer, what: &str) -> anyhow::Error {
    let mut err = CliError::new(
        UNEXPECTED_RESPONSE,
        format!("The API answered {} with a body {what}", answer.status),
    )
    .with_request_id(answer.request_id.clone());
    err.status = Some(answer.status);
    err.body_text = Some(answer.text.trim().to_string()).filter(|text| !text.is_empty());
    err.into()
}

fn describe(
    mode: Mode,
    request: &Request<'_>,
    account: &str,
    layer_config: &Value,
    planned: &[Planned],
) -> Result<()> {
    let generated = if request.generated {
        " (generated: a real run generates another)"
    } else {
        ""
    };
    let mut text = format!(
        "Dry run — nothing was sent.\nTileset `{account}.{}`, datasource `{}`{generated}:{}",
        request.tileset,
        request.datasource,
        datasources_upload::planned_lines(planned)
    );
    if let (Some(path), Some(name)) = (request.file, request.file.and_then(display_name)) {
        text.push_str(&format!(
            "\nThe datasource's display name: `{name}`, from {}.",
            path.display()
        ));
    }
    text.push_str(&format!(
        "\nThe layer added, as `{}`:\n{}",
        request.layer,
        serde_json::to_string_pretty(layer_config).unwrap_or_default()
    ));

    let mut json = json!({
        "dry_run": true,
        "command": format!("{SERVICE} {COMMAND}"),
        "tileset": format!("{account}.{}", request.tileset),
        "datasource": request.datasource,
        "datasource_generated": request.generated,
        "layer": request.layer,
        "layer_config": layer_config,
        "requests": datasources_upload::planned_json(planned),
    });
    if let Some(path) = request.file {
        json["file"] = json!(path.display().to_string());
        json["display_name"] = json!(display_name(path));
    }
    output::emit(mode, &text, json)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::datasources_upload::tests::serve;

    const RECIPE: &str = "/tilesets/v2/user.project/recipe";
    const TILESET: &str = "/tilesets/v2/user.project";
    const DATASOURCES: &str = "/db/v1/datasources/user/";

    fn bundled(name: &str) -> ServiceSpec {
        crate::spec::effective_services()
            .expect("the bundled specs parse")
            .into_iter()
            .find(|svc| svc.name == name)
            .expect("the spec is bundled")
    }

    /// Both specs, with every request sent to `base_url`.
    fn pointed_at(base_url: &str) -> (ServiceSpec, ServiceSpec) {
        (
            datasources_upload::pointed_at(&bundled(SERVICE), base_url),
            datasources_upload::pointed_at(&bundled(datasources_upload::SERVICE), base_url),
        )
    }

    fn add_layer(base_url: &str, args: &[&str]) -> Result<()> {
        let (tilesets, db) = pointed_at(base_url);
        let mut argv = vec![COMMAND, "project"];
        argv.extend_from_slice(args);
        let matches = command(&tilesets, &db)
            .expect("the specs have every step")
            .get_matches_from(argv);
        let token = Token {
            token: Some("pk.test".to_string()),
            refresh: None,
            username: Some("user"),
        };
        let flags = RunFlags {
            debug: false,
            assume_yes: true,
            dry_run: false,
            timeout: Some(Duration::from_secs(20)),
            referer: None,
        };
        run(
            &tilesets,
            &db,
            &matches,
            token,
            &|err| err,
            flags,
            Mode::Json { pretty: false },
            &crate::wait::tests::FakeClock::new(0.0),
        )
    }

    fn ok(body: Value) -> (&'static str, String) {
        ("200 OK", body.to_string())
    }

    fn not_found() -> (&'static str, String) {
        ("404 Not Found", r#"{"message":"Not Found"}"#.to_string())
    }

    fn recipe_with(layers: Value) -> (&'static str, String) {
        ok(json!({ "recipe": { "version": 1, "layers": layers }, "version": "1" }))
    }

    fn written() -> (&'static str, String) {
        ok(json!({ "recipe": {}, "version": "2" }))
    }

    fn layer(source: &str) -> Value {
        json!({ "source": source, "minzoom": 0, "maxzoom": 12 })
    }

    fn put_body(seen: &crate::datasources_upload::tests::Seen) -> Value {
        assert!(
            seen.line.starts_with(&format!("PUT {RECIPE}?")),
            "{}",
            seen.line
        );
        assert!(seen.head.contains("content-type: application/json"));
        serde_json::from_slice(&seen.body).expect("the recipe is JSON")
    }

    fn cli_error(err: anyhow::Error) -> CliError {
        err.downcast::<CliError>().expect("a CliError")
    }

    fn geojson_file(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mapbox-cli-add-layer-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).expect("create the test dir");
        let path = dir.join(name);
        std::fs::write(&path, r#"{"type":"FeatureCollection","features":[]}"#)
            .expect("write the test file");
        path
    }

    #[test]
    fn the_bundled_specs_have_every_step() {
        assert!(TilesetSteps::of(&bundled(SERVICE)).is_some());
        assert!(command(&bundled(SERVICE), &bundled(datasources_upload::SERVICE)).is_some());
    }

    #[test]
    fn an_existing_datasource_is_added_and_the_other_layers_are_kept() {
        let (server, base_url) = serve(vec![
            recipe_with(json!({ "roads": layer("mapbox://datasource/user/roads/main") })),
            ok(json!({ "id": "cafes" })),
            written(),
        ]);
        add_layer(&base_url, &["--datasource", "cafes"]).expect("the layer is added");

        let seen = server.join().expect("the server thread");
        assert_eq!(seen.len(), 3);
        assert!(seen[0].line.starts_with(&format!("GET {RECIPE}?")));
        assert!(seen[1]
            .line
            .starts_with(&format!("GET {DATASOURCES}cafes?")));
        let recipe = put_body(&seen[2]);
        assert_eq!(
            recipe,
            json!({
                "version": 1,
                "layers": {
                    "roads": layer("mapbox://datasource/user/roads/main"),
                    "cafes": {
                        "source": "mapbox://datasource/user/cafes",
                        "minzoom": 0,
                        "maxzoom": 12,
                        "features": { "simplification": 1 },
                    },
                },
            })
        );
    }

    #[test]
    fn a_tileset_with_no_recipe_gets_a_new_one() {
        let (server, base_url) = serve(vec![
            not_found(),
            ok(json!({ "id": "user.project" })),
            ok(json!({ "id": "cafes" })),
            written(),
        ]);
        add_layer(
            &base_url,
            &[
                "--datasource",
                "cafes",
                "--layer",
                "points",
                "--minzoom",
                "2",
                "--maxzoom",
                "14",
            ],
        )
        .expect("the layer is added");

        let seen = server.join().expect("the server thread");
        assert_eq!(seen.len(), 4);
        assert!(seen[1].line.starts_with(&format!("GET {TILESET}?")));
        assert_eq!(
            put_body(&seen[3]),
            json!({
                "version": 1,
                "layers": {
                    "points": {
                        "source": "mapbox://datasource/user/cafes",
                        "minzoom": 2,
                        "maxzoom": 14,
                        "features": { "simplification": 1 },
                    },
                },
            })
        );
    }

    #[test]
    fn no_tileset_is_the_tilesets_404() {
        let (server, base_url) = serve(vec![not_found(), not_found()]);
        let err = cli_error(
            add_layer(&base_url, &["--datasource", "cafes"]).expect_err("there is no tileset"),
        );
        assert_eq!(err.status, Some(404));
        assert_eq!(server.join().expect("the server thread").len(), 2);
    }

    #[test]
    fn a_file_is_uploaded_to_a_new_datasource_named_after_it() {
        let path = geojson_file("cafes.geojson");
        let (server, base_url) = serve(vec![
            recipe_with(json!({})),
            ok(json!({ "id": "new" })),
            (
                "202 Accepted",
                r#"{"upload_id":"u1","upload_type":"singlepart","status":"completed"}"#.to_string(),
            ),
            recipe_with(json!({})),
            written(),
        ]);
        add_layer(&base_url, &["--file", path.to_str().expect("a UTF-8 path")])
            .expect("the layer is added");

        let seen = server.join().expect("the server thread");
        assert_eq!(seen.len(), 5);
        let create = &seen[1].line;
        let id = create
            .strip_prefix(&format!("POST {DATASOURCES}"))
            .and_then(|rest| rest.split('?').next())
            .expect("a create request");
        assert_eq!(id.len(), ID_LENGTH);
        assert!(id.bytes().all(|b| ID_ALPHABET.contains(&b)), "{id}");
        assert_eq!(
            serde_json::from_slice::<Value>(&seen[1].body).expect("JSON"),
            json!({ "display_name": "cafes" })
        );
        assert!(seen[2]
            .line
            .starts_with(&format!("POST {DATASOURCES}{id}/uploads?")));
        assert_eq!(seen[2].body, std::fs::read(&path).expect("the test file"));
        assert!(seen[3].line.starts_with(&format!("GET {RECIPE}?")));
        let recipe = put_body(&seen[4]);
        assert_eq!(
            recipe["layers"][id]["source"],
            json!(format!("mapbox://datasource/user/{id}"))
        );
    }

    #[test]
    fn a_taken_layer_name_is_refused_before_anything_is_created() {
        let (server, base_url) = serve(vec![recipe_with(json!({
            "cafes": layer("mapbox://datasource/user/other")
        }))]);
        let err = cli_error(
            add_layer(&base_url, &["--datasource", "cafes"]).expect_err("the name is taken"),
        );
        assert_eq!(err.code, LAYER_EXISTS);
        assert!(err
            .fix
            .as_deref()
            .is_some_and(|fix| fix.starts_with("Nothing was changed.")));
        assert_eq!(server.join().expect("the server thread").len(), 1);
    }

    #[test]
    fn a_full_tileset_is_refused_before_anything_is_created() {
        let layers: serde_json::Map<String, Value> = (0..MAX_LAYERS)
            .map(|i| (format!("l{i}"), layer("mapbox://datasource/user/x")))
            .collect();
        let (server, base_url) = serve(vec![recipe_with(Value::Object(layers))]);
        let path = geojson_file("cafes.geojson");
        let err = cli_error(
            add_layer(&base_url, &["--file", path.to_str().expect("a UTF-8 path")])
                .expect_err("the tileset is full"),
        );
        assert_eq!(err.code, TOO_MANY_LAYERS);
        assert_eq!(server.join().expect("the server thread").len(), 1);
    }

    #[test]
    fn an_existing_datasource_is_not_uploaded_into() {
        let path = geojson_file("cafes.geojson");
        let (server, base_url) = serve(vec![
            recipe_with(json!({})),
            ("409 Conflict", r#"{"message":"exists"}"#.to_string()),
        ]);
        let err = cli_error(
            add_layer(
                &base_url,
                &[
                    "--file",
                    path.to_str().expect("a UTF-8 path"),
                    "--datasource",
                    "cafes",
                ],
            )
            .expect_err("the datasource exists"),
        );
        assert_eq!(err.code, DATASOURCE_EXISTS);
        assert!(err
            .fix
            .as_deref()
            .is_some_and(|fix| fix.contains("mapbox db datasources upload")));
        assert_eq!(server.join().expect("the server thread").len(), 2);
    }

    #[test]
    fn a_missing_datasource_is_refused_without_writing_the_recipe() {
        let (server, base_url) = serve(vec![recipe_with(json!({})), not_found()]);
        let err = cli_error(
            add_layer(&base_url, &["--datasource", "cafes"]).expect_err("no such datasource"),
        );
        assert_eq!(err.status, Some(404));
        assert_eq!(err.message, "No datasource `cafes`");
        assert_eq!(server.join().expect("the server thread").len(), 2);
    }

    #[test]
    fn a_layer_taken_during_the_upload_says_what_is_left_to_do() {
        let path = geojson_file("cafes.geojson");
        let (server, base_url) = serve(vec![
            recipe_with(json!({})),
            ok(json!({ "id": "cafes" })),
            (
                "202 Accepted",
                r#"{"upload_id":"u1","upload_type":"singlepart","status":"completed"}"#.to_string(),
            ),
            recipe_with(json!({ "cafes": layer("mapbox://datasource/user/other") })),
        ]);
        let err = cli_error(
            add_layer(
                &base_url,
                &[
                    "--file",
                    path.to_str().expect("a UTF-8 path"),
                    "--datasource",
                    "cafes",
                ],
            )
            .expect_err("the name was taken meanwhile"),
        );
        assert_eq!(err.code, LAYER_EXISTS);
        let fix = err.fix.as_deref().expect("a fix");
        assert!(fix.contains("Datasource `cafes` was created"), "{fix}");
        // Run as it is, the command would hit the same name again.
        assert!(
            fix.contains(
                "`mapbox tilesets add-layer project --datasource cafes --username user \
                 --layer <name>`"
            ),
            "{fix}"
        );
        assert!(
            !err.next_actions
                .iter()
                .any(|next| next.contains("add-layer")),
            "{:?}",
            err.next_actions
        );
        assert_eq!(server.join().expect("the server thread").len(), 4);
    }

    #[test]
    fn a_rejected_write_after_the_upload_says_what_is_left_to_do() {
        let path = geojson_file("cafes.geojson");
        let (server, base_url) = serve(vec![
            recipe_with(json!({ "roads": layer("mapbox://datasource/user/roads") })),
            ok(json!({ "id": "cafes" })),
            (
                "202 Accepted",
                r#"{"upload_id":"u1","upload_type":"singlepart","status":"completed"}"#.to_string(),
            ),
            recipe_with(json!({ "roads": layer("mapbox://datasource/user/roads") })),
            (
                "422 Unprocessable Entity",
                r#"{"message":"layer source could not be resolved"}"#.to_string(),
            ),
        ]);
        let err = cli_error(
            add_layer(
                &base_url,
                &[
                    "--file",
                    path.to_str().expect("a UTF-8 path"),
                    "--datasource",
                    "cafes",
                ],
            )
            .expect_err("the write is rejected"),
        );
        assert_eq!(err.status, Some(422));
        let fix = err.fix.as_deref().expect("a fix");
        assert!(fix.contains("Datasource `cafes` was created"), "{fix}");
        // `update-recipe`'s own `--schema` isn't the command that was run.
        assert!(!fix.contains("--schema"), "{fix}");
        assert!(
            !err.next_actions
                .iter()
                .any(|next| next.contains("--schema")),
            "{:?}",
            err.next_actions
        );
        assert_eq!(
            err.next_actions.last().map(String::as_str),
            Some("mapbox tilesets add-layer project --datasource cafes --username user")
        );
        let seen = server.join().expect("the server thread");
        assert!(put_body(&seen[4])["layers"]["roads"].is_object());
    }

    #[test]
    fn a_minzoom_above_the_maxzoom_is_a_usage_error() {
        let (server, base_url) = serve(vec![]);
        let err = cli_error(
            add_layer(&base_url, &["--datasource", "cafes", "--minzoom", "13"])
                .expect_err("13 is above 12"),
        );
        assert_eq!(err.code, "usage");
        assert!(server.join().expect("the server thread").is_empty());
    }

    #[test]
    fn the_display_name_drops_the_last_extension_only() {
        let name = |file: &str| display_name(Path::new(file));
        assert_eq!(name("dir/cafes.geojson").as_deref(), Some("cafes"));
        assert_eq!(name("cafes.geojson.gz").as_deref(), Some("cafes.geojson"));
        assert_eq!(name("cafes").as_deref(), Some("cafes"));
        assert_eq!(name(".geojson"), None);
    }

    #[test]
    fn a_generated_id_is_twenty_characters_of_digits_and_lowercase_letters() {
        for _ in 0..100 {
            let id = random_datasource_id();
            assert_eq!(id.len(), ID_LENGTH);
            assert!(id.bytes().all(|b| ID_ALPHABET.contains(&b)), "{id}");
        }
    }
}
