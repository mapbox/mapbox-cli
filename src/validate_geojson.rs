//! `mapbox datasources validate-geojson`: checks GeoJSON before it is
//! uploaded, and stops at the first feature that is not valid.
//!
//! The rules come from two places. The Datasources API's upload spec
//! (`initUploadV3` in `openapi/api-sources/`) says what input it reads as
//! GeoJSON: one GeoJSON text or line-delimited GeoJSON, either one
//! gzip-compressed, and not an empty body. RFC 7946 says what a valid
//! feature and geometry are. The API drops a feature it cannot ingest with a
//! `DW1xx` warning rather than failing the upload, so this is the way to hear
//! about one first. It does not predict what the API repairs (`DW2xx`) or
//! changes in properties (`DW3xx`).
//!
//! Where both are silent, nothing is reported: blank lines, a geometry or a
//! FeatureCollection on a line of its own, RFC 8142 record separators and a
//! byte order mark all pass. `tests/fixtures/validate_geojson/corpus.json`
//! holds a case for each rule, with the section it comes from.
//!
//! Local only: it reads a file or stdin, makes no request and needs no token,
//! which is why `main` answers it ahead of the `datasources` API commands.

use std::io::{self, BufRead, BufReader, Cursor, IsTerminal, Read};

use anyhow::Result;
use clap::{Arg, ArgMatches, Command};
use flate2::read::MultiGzDecoder;
use serde_json::{json, Map, Number, Value};

use crate::output::{self, CliError, Mode};

/// The API command group this command is attached to.
pub const GROUP: &str = "datasources";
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
        Some(path) => std::fs::File::open(path)
            .map_err(Failure::Read)
            .and_then(check),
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

    let noun = if count == 1 { "feature" } else { "features" };
    output::emit(
        mode,
        &format!("Valid: {count} {noun}."),
        json!({ "valid": true, "feature_count": count }),
    )
}

#[derive(Debug)]
enum Failure {
    Read(io::Error),
    Invalid(Invalid),
}

#[derive(Debug)]
struct Invalid {
    /// The first invalid feature, counted from 0 across the whole input.
    /// `None` when what failed is the input around the features.
    index: Option<usize>,
    /// Where in line-delimited input or a sequence, such as "line 3".
    place: Option<String>,
    reason: String,
}

impl Invalid {
    fn message(&self) -> String {
        let subject = match (self.index, &self.place) {
            (Some(index), Some(place)) => format!("Feature {index} ({place})"),
            (Some(index), None) => format!("Feature {index}"),
            (None, Some(place)) => {
                let mut place = place.clone();
                place[..1].make_ascii_uppercase();
                place
            }
            (None, None) => "The input".to_string(),
        };
        format!("{subject} is invalid: {}.", self.reason)
    }
}

fn input_error(reason: impl Into<String>) -> Failure {
    Failure::Invalid(Invalid {
        index: None,
        place: None,
        reason: reason.into(),
    })
}

/// The number of features in `raw`, if every one is valid.
fn check(raw: impl Read) -> Result<usize, Failure> {
    let mut raw = Source(raw);
    let mut start = Vec::with_capacity(GZIP_MAGIC.len());
    (&mut raw)
        .take(GZIP_MAGIC.len() as u64)
        .read_to_end(&mut start)
        .map_err(failure)?;
    let gzip = start == GZIP_MAGIC;
    let raw = Cursor::new(start).chain(raw);
    if gzip {
        check_text(BufReader::new(MultiGzDecoder::new(raw)))
    } else {
        check_text(BufReader::new(raw))
    }
}

/// Reads `input` as an RFC 8142 sequence when it starts with a record
/// separator, as one GeoJSON text per line when its first line is JSON on
/// its own, and otherwise as one GeoJSON text, such as pretty-printed JSON.
/// Lines and records are read one at a time, so input of any size is checked
/// without holding it all.
fn check_text(mut input: impl BufRead) -> Result<usize, Failure> {
    let mut start = Vec::new();
    input.read_until(b'\n', &mut start).map_err(failure)?;
    if let Some(rest) = start.strip_prefix(BYTE_ORDER_MARK) {
        start = rest.to_vec();
    }
    let mut lines = Chunks::new(Cursor::new(start).chain(input), b'\n', "line");
    // The API rejects an empty body; one of blank lines holds no GeoJSON either.
    let Some(first) = lines.next()? else {
        return Err(input_error("it is empty"));
    };
    if let Ok(value) = serde_json::from_slice::<Value>(&first.text) {
        let count = check_value(&value, 0, Some(&format!("line {}", first.number)))?;
        return check_each(lines, count);
    }

    // The first line again, with the line ending `next` took off.
    let mut line = first.text;
    if first.ended {
        line.push(b'\n');
    }
    if line[0] == RECORD_SEPARATOR {
        let records = Cursor::new(line[1..].to_vec()).chain(lines.input);
        return check_each(Chunks::new(records, RECORD_SEPARATOR, "record"), 0);
    }

    // Blank lines before the text keep the parser's line numbers right.
    let mut whole = vec![b'\n'; first.number - 1];
    whole.extend(line);
    lines.input.read_to_end(&mut whole).map_err(failure)?;
    let value: Value =
        serde_json::from_slice(&whole).map_err(|e| input_error(format!("it is not JSON ({e})")))?;
    check_value(&value, 0, None)
}

/// Checks each line or record as one GeoJSON text, after `count` features.
fn check_each(mut chunks: Chunks<impl BufRead>, mut count: usize) -> Result<usize, Failure> {
    while let Some(chunk) = chunks.next()? {
        let place = format!("{} {}", chunks.unit, chunk.number);
        let value: Value = serde_json::from_slice(&chunk.text).map_err(|e| {
            Failure::Invalid(Invalid {
                index: None,
                place: Some(place.clone()),
                reason: format!("it is not JSON ({})", json_problem(&e)),
            })
        })?;
        count += check_value(&value, count, Some(&place))?;
    }
    Ok(count)
}

struct Chunk {
    number: usize,
    text: Vec<u8>,
    /// Whether the delimiter ended it, rather than the end of the input.
    ended: bool,
}

/// `input` split at `delimiter`, without the chunks that are only whitespace.
struct Chunks<R> {
    input: R,
    delimiter: u8,
    unit: &'static str,
    number: usize,
}

impl<R: BufRead> Chunks<R> {
    fn new(input: R, delimiter: u8, unit: &'static str) -> Self {
        Chunks {
            input,
            delimiter,
            unit,
            number: 0,
        }
    }

    fn next(&mut self) -> Result<Option<Chunk>, Failure> {
        loop {
            let mut text = Vec::new();
            if self
                .input
                .read_until(self.delimiter, &mut text)
                .map_err(failure)?
                == 0
            {
                return Ok(None);
            }
            self.number += 1;
            let ended = text.last() == Some(&self.delimiter);
            // Without its line ending, a line cut short inside a string reads
            // as a control character in that string, at column 0. Only `\n`
            // ends a line, so `\r\n` does and a lone `\r` does not.
            while text
                .last()
                .is_some_and(|&b| b == self.delimiter || matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
            {
                text.pop();
            }
            if !text.is_empty() {
                return Ok(Some(Chunk {
                    number: self.number,
                    text,
                    ended,
                }));
            }
        }
    }
}

/// Checks one GeoJSON text (RFC 7946 §2), whose features are numbered from
/// `first`, and returns how many it holds.
fn check_value(value: &Value, first: usize, place: Option<&str>) -> Result<usize, Failure> {
    let invalid = |index: Option<usize>, reason: String| {
        Failure::Invalid(Invalid {
            index,
            place: place.map(str::to_string),
            reason,
        })
    };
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
        Some(ty) if ty == "Feature" => feature_errors(value)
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
                feature_errors(feature).map_err(|reason| invalid(Some(first + offset), reason))?;
            }
            Ok(features.len())
        }
        // A geometry is a GeoJSON text too, and is read as one feature.
        Some(Value::String(ty)) if GEOMETRY_TYPES.contains(&ty.as_str()) => geometry_errors(object)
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
fn feature_errors(feature: &Value) -> Result<(), String> {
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
        Some(Value::Object(geometry)) => geometry_errors(geometry),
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
fn geometry_errors(geometry: &Map<String, Value>) -> Result<(), String> {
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
            Value::Object(member) => geometry_errors(member),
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
        "Point" => position_values(coordinates),
        "MultiPoint" => coordinates.iter().try_for_each(position),
        "LineString" => line(coordinates),
        "MultiLineString" => each(coordinates, "a line", "§3.1.5", line),
        "Polygon" => polygon(coordinates),
        _ => each(coordinates, "a polygon", "§3.1.7", polygon),
    }
    .map_err(|problem| format!("{ty}: {problem}"))
}

fn position(value: &Value) -> Result<(), String> {
    match value {
        Value::Array(values) => position_values(values),
        other => Err(format!(
            "a position is {}, not an array (RFC 7946 §3.1.1)",
            describe(other)
        )),
    }
}

fn position_values(values: &[Value]) -> Result<(), String> {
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

fn line(positions: &[Value]) -> Result<(), String> {
    positions.iter().try_for_each(position)?;
    if positions.len() < 2 {
        return Err(format!(
            "a line needs 2 or more positions, not {} (RFC 7946 §3.1.4)",
            positions.len()
        ));
    }
    Ok(())
}

fn polygon(rings: &[Value]) -> Result<(), String> {
    each(rings, "a linear ring", "§3.1.6", ring)
}

fn ring(positions: &[Value]) -> Result<(), String> {
    positions.iter().try_for_each(position)?;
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

fn each(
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
/// values". Compared as numbers, so `0` and `0.0` are the same, and exactly:
/// no tolerance, and no integer rounded to a float.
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
    (n.fract() == 0.0 && n.abs() < 1e38).then_some(n as i128)
}

/// Marks an error from reading the input itself. `flate2` passes those
/// through as they are, so any other error under gzip is gzip that does not
/// decompress.
struct Source<R>(R);

impl<R: Read> Read for Source<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0
            .read(buf)
            .map_err(|e| io::Error::new(e.kind(), Unreadable(e)))
    }
}

#[derive(Debug)]
struct Unreadable(io::Error);

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Unreadable {}

fn failure(e: io::Error) -> Failure {
    if e.get_ref().is_some_and(|inner| inner.is::<Unreadable>()) {
        Failure::Read(e)
    } else {
        input_error(format!("it starts like gzip but does not decompress ({e})"))
    }
}

/// How a JSON error reads for one line, where its "line 1" says nothing.
fn json_problem(e: &serde_json::Error) -> String {
    let text = e.to_string();
    let problem = text
        .rsplit_once(" at line ")
        .map_or(text.as_str(), |(p, _)| p);
    format!("{problem} at column {}", e.column())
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

    /// Every case gets the verdict corpus.json gives it, for the reason it
    /// gives: an invalid case under an RFC 7946 rule must be refused by that
    /// rule, not by some other one that also happens to fail.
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
                    let rule = case["rule"].as_str();
                    assert!(
                        rule.is_some() && case["why"].is_string(),
                        "`{name}` is invalid, so it needs a `rule` and a `why`"
                    );
                    let rule = rule.unwrap_or_default();
                    if rule.starts_with("RFC 7946")
                        && !invalid.message().contains(&format!("({rule})"))
                    {
                        wrong.push(format!(
                            "{name}: expected {rule}, got {}",
                            invalid.message()
                        ));
                    }
                    if let Some(index) = case["index"].as_u64() {
                        if invalid.index != Some(index as usize) {
                            wrong.push(format!(
                                "{name}: expected feature {index}, got {}",
                                invalid.message()
                            ));
                        }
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
    fn a_line_is_named_alongside_the_feature() {
        let input = "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[0,0]},\"properties\":{}}\n\
                     {\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[0]},\"properties\":{}}\n";
        let invalid = verdict(input.as_bytes()).unwrap_err();
        assert_eq!(invalid.index, Some(1));
        assert_eq!(
            invalid.message(),
            "Feature 1 (line 2) is invalid: Point: a position needs 2 or more numbers, not 1 (RFC 7946 §3.1.1)."
        );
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
    }

    #[test]
    fn input_that_is_not_text_is_invalid_rather_than_unreadable() {
        let invalid = check(&b"{\"type\":\"Feature\",\"name\":\"\xff\"}\n"[..]);
        assert!(matches!(invalid, Err(Failure::Invalid(_))), "{invalid:?}");
    }

    /// Fails after handing out `start`.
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
    /// gzip, where any other error is gzip that does not decompress.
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
