//! `mapbox db datasources validate-geojson`: checks GeoJSON before it is
//! uploaded, and stops at the first feature that is not valid.
//!
//! The rules come from the Datasources API's upload spec (`initUploadV3` in
//! `openapi/api-sources/`), which says what input it reads as GeoJSON, and
//! from RFC 7946, which says what a valid feature and geometry are.
//! `docs/commands.md` lists them, with the choices made where both are silent.
//!
//! Local only: it reads a file or stdin, makes no request and needs no token,
//! which is why `main` answers it ahead of the `db datasources` API commands.

use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Chain, Cursor, IsTerminal, Read};

use anyhow::Result;
use clap::{Arg, ArgMatches, Command};
use flate2::read::MultiGzDecoder;
use serde_json::{json, Map, Number, Value};

use crate::output::{self, CliError, Mode};

/// Attached beside `upload`, in the API command group whose uploads it checks.
pub use crate::datasources_upload::{GROUP, SERVICE};
pub const COMMAND: &str = "validate-geojson";
/// `file`, so that telemetry reports the input's size rather than its path.
const FILE_ARG: &str = "file";

const GEOMETRY_TYPES: &[&str] = &[
    "Point",
    "MultiPoint",
    "LineString",
    "MultiLineString",
    "Polygon",
    "MultiPolygon",
    "GeometryCollection",
];

/// How gzip starts. The API detects gzip from the data, not from a name.
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];
/// RFC 8142 starts each GeoJSON text in a sequence with one.
const RECORD_SEPARATOR: u8 = 0x1e;
/// RFC 8259 §8.1 lets a parser ignore one.
const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

/// serde_json's errors for JSON it cannot hold rather than JSON that is
/// malformed. RFC 8259 lets a parser limit nesting and numbers (§9, §6), and
/// leaves what a lone surrogate means to it (§8.2).
const PARSER_LIMITS: &[&str] = &[
    "recursion limit exceeded",
    "number out of range",
    "lone leading surrogate in hex escape",
    "unexpected end of hex escape",
];

/// Whole floats smaller than this convert to `i128` exactly: its limit is
/// about 1.7e38.
const I128_BOUND: f64 = 1e38;

pub fn command() -> Command {
    Command::new(COMMAND)
        // Worded for `commands search`, which weighs every word here: generic
        // ones such as "token" or "file" ranked this above the commands those
        // queries were after.
        .about("Validate GeoJSON for an upload, locally")
        .long_about(
            "Validate GeoJSON for an upload against RFC 7946, and stop at the first invalid \
             feature. Takes a FeatureCollection, or one feature per line, plain or \
             gzip-compressed. Runs locally and makes no request.",
        )
        .arg(
            Arg::new(FILE_ARG)
                .value_name("FILE")
                .help("The GeoJSON, plain or gzip. Leave it out, or pass `-`, to read stdin."),
        )
}

pub fn run(matches: &ArgMatches, mode: Mode) -> Result<()> {
    let path = matches
        .get_one::<String>(FILE_ARG)
        .filter(|path| path.as_str() != "-");
    let checked = match path {
        Some(path) => open(path).and_then(check),
        None => {
            let stdin = std::io::stdin();
            if stdin.is_terminal() {
                return Err(CliError::new(
                    "usage",
                    "Nothing to check: name a GeoJSON file, or pipe one in.",
                )
                .into());
            }
            check(stdin.lock())
        }
    };

    let count = checked.map_err(|failure| match failure {
        Failure::Read(e) => {
            let source = path.map_or("stdin".to_string(), |path| format!("`{path}`"));
            CliError::new("invalid_file", format!("Cannot read {source}: {e}"))
        }
        Failure::Invalid(invalid) => CliError::new("invalid_geojson", invalid.message()),
    })?;

    output::emit(
        mode,
        &format!("Valid: {count} {}.", features(count)),
        json!({ "valid": true, "feature_count": count }),
    )
}

/// `path`, if it is a regular file: a device such as `/dev/zero` never ends.
/// Checked before opening, which blocks on a named pipe until it has a writer.
fn open(path: &str) -> Result<File, Failure> {
    if std::fs::metadata(path).map_err(Failure::Read)?.is_file() {
        File::open(path).map_err(Failure::Read)
    } else {
        Err(Failure::Read(io::Error::other(
            "it is not a regular file; pipe a stream to stdin instead",
        )))
    }
}

fn features(count: usize) -> &'static str {
    if count == 1 {
        "feature"
    } else {
        "features"
    }
}

#[derive(Debug)]
enum Failure {
    Read(io::Error),
    Invalid(Invalid),
}

impl Failure {
    fn invalid(index: Option<usize>, place: Option<Place>, reason: impl Into<String>) -> Self {
        Failure::Invalid(Invalid {
            index,
            place,
            reason: reason.into(),
        })
    }
}

#[derive(Debug)]
struct Invalid {
    /// The first invalid feature, counted from 0 across the whole input.
    /// `None` when what failed is the input around the features.
    index: Option<usize>,
    /// The line or record it is in, when the input is read by line or record.
    place: Option<Place>,
    reason: String,
}

impl Invalid {
    fn message(&self) -> String {
        let subject = match (self.index, self.place) {
            (Some(index), Some(place)) => format!("Feature {index} ({place})"),
            (Some(index), None) => format!("Feature {index}"),
            (None, Some(place)) => place.capitalized(),
            (None, None) => "The input".to_string(),
        };
        format!("{subject} is invalid: {}.", self.reason)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Line,
    Record,
}

/// Where a GeoJSON text is, in input that holds more than one.
#[derive(Clone, Copy, Debug)]
struct Place {
    unit: Unit,
    number: usize,
}

impl Place {
    fn capitalized(self) -> String {
        let unit = match self.unit {
            Unit::Line => "Line",
            Unit::Record => "Record",
        };
        format!("{unit} {}", self.number)
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = match self.unit {
            Unit::Line => "line",
            Unit::Record => "record",
        };
        write!(f, "{unit} {}", self.number)
    }
}

fn empty() -> Failure {
    // The API rejects an empty body; one of blank lines holds no GeoJSON either.
    Failure::invalid(None, None, "it is empty")
}

/// The number of features in `raw`, if every one is valid.
fn check(raw: impl Read) -> Result<usize, Failure> {
    let (start, raw) = read_start(raw, GZIP_MAGIC.len()).map_err(Failure::Read)?;
    let gzip = start == GZIP_MAGIC;
    let raw = Cursor::new(start).chain(raw);
    if gzip {
        check_text(BufReader::new(Gunzip(MultiGzDecoder::new(Source(raw)))))
    } else {
        check_text(BufReader::new(raw))
    }
}

/// The first `len` bytes of `input`, fewer if it is shorter, and the rest.
fn read_start<R: Read>(mut input: R, len: usize) -> io::Result<(Vec<u8>, R)> {
    let mut start = Vec::with_capacity(len);
    input.by_ref().take(len as u64).read_to_end(&mut start)?;
    Ok((start, input))
}

/// Reads `input` as an RFC 8142 sequence when it starts with a record
/// separator, as one GeoJSON text per line when its first line is JSON on
/// its own, and otherwise as one GeoJSON text, such as pretty-printed JSON.
/// Lines and records are read one at a time; one GeoJSON text is held in
/// memory whole, and so is input whose first line is not JSON on its own,
/// line-delimited or not.
fn check_text(input: impl BufRead) -> Result<usize, Failure> {
    let (mut start, input) =
        read_start(input, BYTE_ORDER_MARK.len()).map_err(|e| read_failure(e, 0))?;
    if start == BYTE_ORDER_MARK {
        start.clear();
    }
    let mut lines = Chunks::new(Cursor::new(start).chain(input), Unit::Line);
    let Some((place, first)) = lines.next_chunk().map_err(|e| read_failure(e, 0))? else {
        return Err(empty());
    };
    if first[0] == RECORD_SEPARATOR {
        return check_records(lines.rest(1));
    }
    match parse(first, Some(place)) {
        Ok(value) => {
            let count = check_value(&value, 0, Some(place))?;
            check_chunks(lines, count)
        }
        Err(line_error) => check_whole(lines, place.number, line_error.into()),
    }
}

/// Reads `input`, which starts after a record separator, as an RFC 8142
/// sequence: each text follows a record separator, and may span lines.
fn check_records(input: impl BufRead) -> Result<usize, Failure> {
    let mut records = Chunks::new(input, Unit::Record);
    let Some((place, first)) = records.next_chunk().map_err(|e| read_failure(e, 0))? else {
        return Err(empty());
    };
    let count = check_chunk(first, place, 0)?;
    check_chunks(records, count)
}

/// Checks each line or record left in `chunks`, after `count` features.
fn check_chunks(mut chunks: Chunks<impl BufRead>, mut count: usize) -> Result<usize, Failure> {
    while let Some((place, text)) = chunks.next_chunk().map_err(|e| read_failure(e, count))? {
        count += check_chunk(text, place, count)?;
    }
    Ok(count)
}

/// Checks one line or record, whose features are numbered from `first`.
fn check_chunk(text: &[u8], place: Place, first: usize) -> Result<usize, Failure> {
    check_value(&parse(text, Some(place))?, first, Some(place))
}

/// Reads what is left of `lines`, from line `first_line` on, as one GeoJSON
/// text. `line_error` is why that line is not one on its own.
fn check_whole(
    lines: Chunks<impl BufRead>,
    first_line: usize,
    line_error: Failure,
) -> Result<usize, Failure> {
    // Blank lines before the text keep the parser's line numbers right.
    let blank = first_line - 1;
    let mut text = vec![b'\n'; blank];
    lines
        .rest(0)
        .read_to_end(&mut text)
        .map_err(|e| read_failure(e, 0))?;
    match parse(&text, None) {
        Ok(value) => check_value(&value, 0, None),
        // Line-delimited input with a broken first line, rather than one text,
        // unless the text was cut short: then its end is what is wrong.
        Err(e) if !e.eof && is_line_delimited(&text, first_line) => Err(line_error),
        Err(e) => Err(e.into()),
    }
}

/// Whether the next line with text after line `first` is JSON on its own and
/// does not continue that line: read as one text, the lines up to it fail
/// before they end. A feature after `{"type":"FeatureCollection","features":[`
/// continues it. Only those lines are read, so a later problem, such as bytes
/// that are not UTF-8, does not decide it.
fn is_line_delimited(text: &[u8], first: usize) -> bool {
    let mut start = 0;
    for (index, line) in text.split(|&b| b == b'\n').enumerate() {
        let end = start + line.len();
        if index >= first && !line.iter().all(|&b| is_whitespace(b)) {
            return parse(line, None).is_ok() && parse(&text[..end], None).is_err_and(|e| !e.eof);
        }
        start = end + 1;
    }
    false
}

/// `input` split into lines or records, without the ones that are only
/// whitespace.
struct Chunks<R> {
    input: R,
    unit: Unit,
    number: usize,
    /// The chunk last read, as it was read. One buffer for all of them, so
    /// that a run of blank lines costs no allocation each.
    buffer: Vec<u8>,
}

impl<R: BufRead> Chunks<R> {
    fn new(input: R, unit: Unit) -> Self {
        Chunks {
            input,
            unit,
            number: 0,
            buffer: Vec::new(),
        }
    }

    /// The next chunk that is not only whitespace, without the whitespace at
    /// its end.
    fn next_chunk(&mut self) -> io::Result<Option<(Place, &[u8])>> {
        let delimiter = match self.unit {
            // A line ends at `\n`, so `\r\n` ends one too and a lone `\r` does not.
            Unit::Line => b'\n',
            Unit::Record => RECORD_SEPARATOR,
        };
        loop {
            self.buffer.clear();
            if self.input.read_until(delimiter, &mut self.buffer)? == 0 {
                return Ok(None);
            }
            self.number += 1;
            // Without its line ending, a line cut short inside a string reads
            // as a control character in that string, at column 0.
            let end = self
                .buffer
                .iter()
                .rposition(|&b| b != delimiter && !is_whitespace(b))
                .map_or(0, |last| last + 1);
            if end > 0 {
                let place = Place {
                    unit: self.unit,
                    number: self.number,
                };
                return Ok(Some((place, &self.buffer[..end])));
            }
        }
    }

    /// The input again, from `skip` bytes into the chunk last read.
    fn rest(self, skip: usize) -> Chain<Cursor<Vec<u8>>, R> {
        let mut chunk = Cursor::new(self.buffer);
        chunk.set_position(skip as u64);
        chunk.chain(self.input)
    }
}

/// Whitespace as JSON defines it (RFC 8259 §2).
fn is_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

/// Why a text is not JSON.
struct ParseError {
    failure: Failure,
    /// Whether the text ended before its JSON did.
    eof: bool,
}

impl From<ParseError> for Failure {
    fn from(e: ParseError) -> Self {
        e.failure
    }
}

/// `text` as JSON, or why it is not, as a failure at `place`.
fn parse(text: &[u8], place: Option<Place>) -> Result<Value, ParseError> {
    let (reason, eof) = match std::str::from_utf8(text) {
        Ok(text) => match serde_json::from_str(text) {
            Ok(value) => return Ok(value),
            Err(e) => {
                let message = e.to_string();
                let problem = message
                    .rsplit_once(" at line ")
                    .map_or(message.as_str(), |(problem, _)| problem);
                let verdict = if PARSER_LIMITS.contains(&problem) {
                    "it cannot be read"
                } else {
                    "it is not JSON"
                };
                let reason = format!(
                    "{verdict} ({problem} {})",
                    position(place, e.line(), e.column())
                );
                (reason, e.is_eof())
            }
        },
        Err(e) => {
            let before = &text[..e.valid_up_to()];
            let line_start = before
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |newline| newline + 1);
            let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
            let column = before.len() - line_start + 1;
            let reason = format!("it is not valid UTF-8 ({})", position(place, line, column));
            (reason, false)
        }
    };
    Err(ParseError {
        failure: Failure::invalid(None, place, reason),
        eof,
    })
}

/// Where in a text a problem is, as serde_json words it. A line has only
/// one line, so only its column is given.
fn position(place: Option<Place>, line: usize, column: usize) -> String {
    match place {
        Some(Place {
            unit: Unit::Line, ..
        }) => format!("at column {column}"),
        _ => format!("at line {line} column {column}"),
    }
}

/// Checks one GeoJSON text (RFC 7946 §2), whose features are numbered from
/// `first`, and returns how many it holds.
fn check_value(value: &Value, first: usize, place: Option<Place>) -> Result<usize, Failure> {
    let invalid = |index: Option<usize>, reason: String| Failure::invalid(index, place, reason);
    let Value::Object(object) = value else {
        return Err(invalid(
            None,
            format!(
                "it is {}, not a GeoJSON object (RFC 7946 §2)",
                describe(value)
            ),
        ));
    };
    match object.get("type") {
        Some(ty) if ty == "Feature" => check_feature(value)
            .map(|()| 1)
            .map_err(|reason| invalid(Some(first), reason)),
        Some(ty) if ty == "FeatureCollection" => {
            let features = match object.get("features") {
                Some(Value::Array(features)) => features,
                Some(other) => {
                    return Err(invalid(
                        None,
                        format!(
                            "its `features` is {}, not an array (RFC 7946 §3.3)",
                            describe(other)
                        ),
                    ))
                }
                None => {
                    return Err(invalid(
                        None,
                        "it is a FeatureCollection with no `features` (RFC 7946 §3.3)".to_string(),
                    ))
                }
            };
            for (offset, feature) in features.iter().enumerate() {
                check_feature(feature).map_err(|reason| invalid(Some(first + offset), reason))?;
            }
            Ok(features.len())
        }
        // A geometry is a GeoJSON text too, and is read as one feature.
        Some(Value::String(ty)) if GEOMETRY_TYPES.contains(&ty.as_str()) => check_geometry(object)
            .map(|()| 1)
            .map_err(|reason| invalid(Some(first), reason)),
        Some(other) => Err(invalid(
            None,
            format!(
                "its `type` is {}, not a GeoJSON type (RFC 7946 §3)",
                show(other)
            ),
        )),
        None => Err(invalid(
            None,
            "it has no `type`, so it is not a GeoJSON object (RFC 7946 §3)".to_string(),
        )),
    }
}

/// Why `feature` is not a Feature object (RFC 7946 §3.2), if it is not.
/// Nothing inside `properties` or `id`, and no member RFC 7946 does not
/// define, is looked at.
fn check_feature(feature: &Value) -> Result<(), String> {
    let Value::Object(feature) = feature else {
        return Err(format!(
            "it is {}, not a Feature object (RFC 7946 §3.3)",
            describe(feature)
        ));
    };
    match feature.get("type") {
        Some(ty) if ty == "Feature" => {}
        Some(other) => {
            return Err(format!(
                "its `type` is {}, not \"Feature\" (RFC 7946 §3.2)",
                show(other)
            ))
        }
        None => return Err("it has no `type` (RFC 7946 §3.2)".to_string()),
    }
    match feature.get("properties") {
        Some(Value::Object(_) | Value::Null) => {}
        Some(other) => {
            return Err(format!(
                "its `properties` is {}, not an object or null (RFC 7946 §3.2)",
                describe(other)
            ))
        }
        None => return Err("it has no `properties` (RFC 7946 §3.2)".to_string()),
    }
    match feature.get("id") {
        None | Some(Value::String(_) | Value::Number(_)) => {}
        Some(other) => {
            return Err(format!(
                "its `id` is {}, not a string or a number (RFC 7946 §3.2)",
                describe(other)
            ))
        }
    }
    match feature.get("geometry") {
        Some(Value::Object(geometry)) => check_geometry(geometry),
        Some(Value::Null) => Ok(()),
        Some(other) => Err(format!(
            "its `geometry` is {}, not a geometry or null (RFC 7946 §3.2)",
            describe(other)
        )),
        None => Err("it has no `geometry` (RFC 7946 §3.2)".to_string()),
    }
}

/// Why `geometry` is not a Geometry object (RFC 7946 §3.1), if it is not.
/// Neither winding order nor coordinate ranges are checked: §3.1.6 says a
/// parser SHOULD NOT reject a polygon for its winding.
fn check_geometry(geometry: &Map<String, Value>) -> Result<(), String> {
    let ty = match geometry.get("type") {
        Some(Value::String(ty)) if GEOMETRY_TYPES.contains(&ty.as_str()) => ty.as_str(),
        Some(other) => {
            return Err(format!(
                "{} is not a geometry type (RFC 7946 §3.1)",
                show(other)
            ))
        }
        None => return Err("a geometry has no `type` (RFC 7946 §3.1)".to_string()),
    };

    if ty == "GeometryCollection" {
        let members = match geometry.get("geometries") {
            Some(Value::Array(members)) => members,
            Some(other) => {
                return Err(format!(
                    "GeometryCollection: `geometries` is {}, not an array (RFC 7946 §3.1.8)",
                    describe(other)
                ))
            }
            None => {
                return Err(
                    "GeometryCollection: it has no `geometries` (RFC 7946 §3.1.8)".to_string(),
                )
            }
        };
        return members.iter().try_for_each(|member| match member {
            Value::Object(member) => check_geometry(member),
            other => Err(format!(
                "GeometryCollection: a member is {}, not a geometry (RFC 7946 §3.1.8)",
                describe(other)
            )),
        });
    }

    let coordinates = match geometry.get("coordinates") {
        Some(Value::Array(coordinates)) => coordinates,
        Some(other) => {
            return Err(format!(
                "{ty}: `coordinates` is {}, not an array (RFC 7946 §3.1)",
                describe(other)
            ))
        }
        None => return Err(format!("{ty}: it has no `coordinates` (RFC 7946 §3.1)")),
    };
    // §3.1 lets a reader take a geometry with empty `coordinates` as null.
    if coordinates.is_empty() {
        return Ok(());
    }
    match ty {
        "Point" => check_numbers(coordinates),
        "MultiPoint" => coordinates.iter().try_for_each(check_position),
        "LineString" => check_line(coordinates),
        "MultiLineString" => check_each(coordinates, "a line", "§3.1.5", check_line),
        "Polygon" => check_polygon(coordinates),
        _ => check_each(coordinates, "a polygon", "§3.1.7", check_polygon),
    }
    .map_err(|problem| format!("{ty}: {problem}"))
}

fn check_position(value: &Value) -> Result<(), String> {
    match value {
        Value::Array(values) => check_numbers(values),
        other => Err(format!(
            "a position is {}, not an array (RFC 7946 §3.1.1)",
            describe(other)
        )),
    }
}

/// A position's values.
fn check_numbers(values: &[Value]) -> Result<(), String> {
    if values.len() < 2 {
        return Err(format!(
            "a position needs 2 or more numbers, not {} (RFC 7946 §3.1.1)",
            values.len()
        ));
    }
    match values.iter().find(|value| !value.is_number()) {
        Some(other) => Err(format!(
            "a position holds {}, not a number (RFC 7946 §3.1.1)",
            describe(other)
        )),
        None => Ok(()),
    }
}

fn check_line(positions: &[Value]) -> Result<(), String> {
    positions.iter().try_for_each(check_position)?;
    if positions.len() < 2 {
        return Err(format!(
            "a line needs 2 or more positions, not {} (RFC 7946 §3.1.4)",
            positions.len()
        ));
    }
    Ok(())
}

fn check_polygon(rings: &[Value]) -> Result<(), String> {
    check_each(rings, "a linear ring", "§3.1.6", check_ring)
}

fn check_ring(positions: &[Value]) -> Result<(), String> {
    positions.iter().try_for_each(check_position)?;
    if positions.len() < 4 {
        return Err(format!(
            "a linear ring needs 4 or more positions, not {} (RFC 7946 §3.1.6)",
            positions.len()
        ));
    }
    if !same_position(&positions[0], &positions[positions.len() - 1]) {
        return Err("a linear ring does not end where it starts (RFC 7946 §3.1.6)".to_string());
    }
    Ok(())
}

/// Checks each of `values`, which must be arrays, with `check`.
fn check_each(
    values: &[Value],
    what: &str,
    section: &str,
    check: fn(&[Value]) -> Result<(), String>,
) -> Result<(), String> {
    values.iter().try_for_each(|value| match value {
        Value::Array(inner) => check(inner),
        other => Err(format!(
            "{what} is {}, not an array (RFC 7946 {section})",
            describe(other)
        )),
    })
}

/// §3.1.6: a ring's first and last positions "MUST contain identical
/// values". Compared as numbers, so `0` and `0.0` are the same, and with no
/// tolerance.
fn same_position(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter().zip(b).all(|pair| match pair {
                    (Value::Number(a), Value::Number(b)) => same_number(a, b),
                    _ => false,
                })
        }
        _ => false,
    }
}

fn same_number(a: &Number, b: &Number) -> bool {
    match (integer(a), integer(b)) {
        (Some(a), Some(b)) => a == b,
        // At most one is a whole number, which a fraction cannot equal.
        _ => a.as_f64() == b.as_f64(),
    }
}

/// A number with no fractional part, exactly: past 2^53 a float cannot tell
/// neighboring integers apart.
fn integer(number: &Number) -> Option<i128> {
    if let Some(n) = number.as_i64() {
        return Some(n.into());
    }
    if let Some(n) = number.as_u64() {
        return Some(n.into());
    }
    let n = number.as_f64()?;
    (n.fract() == 0.0 && n.abs() < I128_BOUND).then_some(n as i128)
}

/// Gzip-compressed input. `flate2` passes errors reading the input through
/// as they are, which [`Source`] marks, so any other error it raises is gzip
/// that does not decompress.
struct Gunzip<R: Read>(MultiGzDecoder<Source<R>>);

impl<R: Read> Read for Gunzip<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf).map_err(|e| {
            if e.get_ref().is_some_and(|inner| inner.is::<Origin>()) {
                e
            } else {
                io::Error::new(e.kind(), Origin::Gzip(e))
            }
        })
    }
}

/// Input under gzip, with its errors marked as errors reading it.
struct Source<R>(R);

impl<R: Read> Read for Source<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0
            .read(buf)
            .map_err(|e| io::Error::new(e.kind(), Origin::Input(e)))
    }
}

/// Where an error under gzip came from.
#[derive(Debug)]
enum Origin {
    Input(io::Error),
    Gzip(io::Error),
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Origin::Input(e) | Origin::Gzip(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Origin {}

/// What an error reading the input means, after `valid` features passed.
fn read_failure(e: io::Error, valid: usize) -> Failure {
    match e.get_ref().and_then(|inner| inner.downcast_ref::<Origin>()) {
        Some(Origin::Gzip(cause)) if valid == 0 => Failure::invalid(
            None,
            None,
            format!("it starts like gzip but does not decompress ({cause})"),
        ),
        Some(Origin::Gzip(cause)) => Failure::invalid(
            None,
            None,
            format!(
                "its gzip stops decompressing after {valid} valid {} ({cause})",
                features(valid)
            ),
        ),
        _ => Failure::Read(e),
    }
}

fn describe(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// A value as JSON, cut short: it is quoted in a message.
fn show(value: &Value) -> String {
    const LIMIT: usize = 40;
    let text = value.to_string();
    if text.chars().count() <= LIMIT {
        return text;
    }
    let clipped: String = text.chars().take(LIMIT).collect();
    format!("{clipped}…")
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::write::GzEncoder;
    use flate2::Compression;

    use super::*;

    const CORPUS: &str = include_str!("../tests/fixtures/validate_geojson/corpus.json");

    fn verdict(input: &[u8]) -> Result<usize, Invalid> {
        check(input).map_err(|failure| match failure {
            Failure::Invalid(invalid) => invalid,
            Failure::Read(e) => panic!("reading from memory failed: {e}"),
        })
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(bytes).expect("compress");
        encoder.finish().expect("compress")
    }

    /// A case's input, as corpus.json's `about` describes it.
    fn case_input(case: &Value) -> Vec<u8> {
        let mut bytes = if let Some(feature) = case.get("feature") {
            format!(
                "{}\n",
                json!({ "type": "FeatureCollection", "features": [feature] })
            )
            .into_bytes()
        } else if let Some(hex) = case["input_hex"].as_str() {
            (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
                .collect()
        } else {
            case["input"]
                .as_str()
                .expect("`input` is a string")
                .as_bytes()
                .to_vec()
        };
        if case["gzip"] == true {
            bytes = gzip(&bytes);
        }
        if let Some(length) = case["truncate"].as_u64() {
            bytes.truncate(length as usize);
        }
        bytes
    }

    /// Every case gets the verdict corpus.json gives it, with the message it
    /// gives. An invalid case under an RFC 7946 rule must cite that rule, so
    /// that it is refused by the rule it is about and not by another one that
    /// also happens to fail.
    #[test]
    fn verdicts_follow_rfc_7946_and_the_upload_spec() {
        let corpus: Value = serde_json::from_str(CORPUS).expect("corpus.json parses");
        let cases = corpus["cases"].as_array().expect("cases");

        let mut wrong = vec![];
        for case in cases {
            let name = case["name"].as_str().expect("a name");
            let valid = case["valid"].as_bool().expect("a `valid` verdict");
            let ours = verdict(&case_input(case));
            match (&ours, valid) {
                (Ok(_), true) => {}
                (Err(invalid), false) => {
                    let (Some(rule), Some(message)) =
                        (case["rule"].as_str(), case["message"].as_str())
                    else {
                        panic!(
                            "`{name}` is invalid, so it needs a `rule`, a `why` and a `message`"
                        );
                    };
                    assert!(case["why"].is_string(), "`{name}` needs a `why`");
                    if rule.starts_with("RFC 7946") && !message.contains(&format!("({rule})")) {
                        wrong.push(format!("{name}: its `message` does not cite {rule}"));
                    }
                    if invalid.message() != message {
                        wrong.push(format!(
                            "{name}:\n  expected {message}\n  got      {}",
                            invalid.message()
                        ));
                    }
                }
                (ours, _) => wrong.push(format!(
                    "{name}: expected {}, got {:?}",
                    if valid { "valid" } else { "invalid" },
                    ours.as_ref().map_err(Invalid::message)
                )),
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_line_cut_short_says_where() {
        let valid =
            r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"properties":{}}"#;
        for ending in ["\n", "\r\n"] {
            let input = format!("{valid}{ending}{{\"type\":\"Feat{ending}{valid}{ending}");
            assert_eq!(
                verdict(input.as_bytes()).unwrap_err().message(),
                "Line 2 is invalid: it is not JSON (EOF while parsing a string at column 13).",
                "{ending:?}"
            );
        }
    }

    #[test]
    fn every_feature_is_counted() {
        let collection = r#"{"type":"FeatureCollection","features":[
            {"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"properties":{}},
            {"type":"Feature","geometry":null,"properties":null}]}"#;
        assert_eq!(verdict(collection.as_bytes()).unwrap(), 2);
        assert_eq!(verdict(&gzip(collection.as_bytes())).unwrap(), 2);
        assert_eq!(
            verdict(br#"{"type":"FeatureCollection","features":[]}"#).unwrap(),
            0
        );
        // Each line is one GeoJSON text: here a collection of two, then a
        // geometry, which is one.
        let lines = format!(
            "{}\n{{\"type\":\"Point\",\"coordinates\":[0,0]}}\n",
            collection.replace('\n', "")
        );
        assert_eq!(verdict(lines.as_bytes()).unwrap(), 3);
        // Records too, and a text that spans lines in one.
        let records =
            format!("\x1e{collection}\n\x1e{{\"type\":\"Point\",\"coordinates\":[0,0]}}\n");
        assert_eq!(verdict(records.as_bytes()).unwrap(), 3);
    }

    #[test]
    fn input_that_is_not_text_is_invalid_rather_than_unreadable() {
        let invalid = check(&b"{\"type\":\"Feature\",\"name\":\"\xff\"}\n"[..]);
        assert!(matches!(invalid, Err(Failure::Invalid(_))), "{invalid:?}");
    }

    /// Fails after handing out what it holds.
    struct Failing(&'static [u8]);

    impl Read for Failing {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Err(io::Error::other("the disk went away"));
            }
            let n = self.0.len().min(buf.len());
            buf[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }

    /// Input that cannot be read is not a verdict on the GeoJSON, even under
    /// gzip, where the decoder's own errors are.
    #[test]
    fn a_read_error_is_not_corrupt_gzip() {
        for start in [&b"{\"type\":"[..], &[0x1f, 0x8b, 0x08, 0x00][..]] {
            let failed = check(Failing(start));
            assert!(matches!(failed, Err(Failure::Read(_))), "{failed:?}");
        }
        let corrupt = verdict(&[0x1f, 0x8b, 0xde, 0xad, 0xbe, 0xef]).unwrap_err();
        assert!(
            corrupt.message().contains("does not decompress"),
            "{}",
            corrupt.message()
        );
    }
}
