//! A JSON request body's schema as `--help` text, for the commands that take
//! `--data`.
//!
//! One line per field — its type, whether it is required, and its length,
//! range and size limits — indented to show nesting, then the spec's
//! example. Descriptions and patterns are left to `--schema`, which carries
//! the whole JSON Schema: a sentence per field outgrew the rest of the page,
//! and clap wraps a long line without the indent that shows which object a
//! field belongs to.
//!
//! The schema arrives as YAML rather than JSON so fields list in the spec's
//! order; `serde_json::Value` sorts them.

use clap::builder::styling::Style;
use serde_yaml::{Mapping, Value};

use crate::spec::BodyExample;

/// Deep enough for every bundled spec's bodies; past it a field shows its
/// type and no children.
const MAX_DEPTH: usize = 6;

/// Wider names push their own type out of line rather than every row's.
const MAX_NAME_COLUMN: usize = 24;

/// In a terminal too narrow for this, clap's own wrapping takes over.
const MIN_DETAIL_WIDTH: usize = 20;

/// The `Request body` section, and `Example` when the spec has one.
///
/// `width` is the help's: a long line wraps here, under its own column,
/// rather than in clap, back at the left margin.
pub fn section(
    schema: &Value,
    example: Option<&BodyExample>,
    header: Style,
    width: usize,
) -> String {
    let mut rows = vec![];
    let root = flatten(schema);
    if has_children(&root) {
        children(&root, 0, &mut rows);
    } else {
        rows.push(Row {
            depth: 0,
            name: String::new(),
            detail: details(&root, false),
        });
        children(&root, 1, &mut rows);
    }

    let column = rows
        .iter()
        .map(Row::width)
        .filter(|name_width| *name_width <= MAX_NAME_COLUMN)
        .max()
        .unwrap_or(0);
    let mut out = format!("{header}Request body (--data):{header:#}\n");
    for row in &rows {
        let name = format!("{}{}", "  ".repeat(row.depth), row.name);
        let lead = if row.name.is_empty() {
            format!("  {name}")
        } else {
            format!("  {name:column$}  ")
        };
        let lead_width = lead.chars().count();
        let indent = " ".repeat(lead_width);
        let detail_width = width.saturating_sub(lead_width + 1).max(MIN_DETAIL_WIDTH);
        for (i, line) in wrap(&row.detail, detail_width).iter().enumerate() {
            let line = format!("{}{line}", if i == 0 { &lead } else { &indent });
            out.push_str(line.trim_end());
            out.push('\n');
        }
    }

    // An example JSON cannot hold (a mapping with a non-string key) is left
    // out rather than shown as a title with nothing under it.
    let example = example.and_then(|example| {
        let json = serde_json::to_string_pretty(&example.value).ok()?;
        Some((example, json))
    });
    if let Some((example, json)) = example {
        let title = match &example.summary {
            Some(summary) => format!("Example ({summary}):"),
            None => "Example:".to_string(),
        };
        // The blank line goes inside the styled title: clap 4.6 re-wraps
        // `after_help` one styled piece at a time, and a plain piece ending
        // in a blank line turns each break it adds to the next piece into
        // another blank line.
        out.push_str(&format!("{header}\n{title}{header:#}\n"));
        for line in json.lines() {
            out.push_str(&format!("  {line}\n"));
        }
    }

    out.push_str("\n--schema shows the full JSON Schema, with each field's description.");
    out
}

/// `text` in lines of at most `width` characters, broken between words. A
/// word longer than `width` gets a line of its own.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let line = lines.last_mut().expect("starts with one line");
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(word.to_string());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

struct Row {
    depth: usize,
    name: String,
    detail: String,
}

impl Row {
    fn width(&self) -> usize {
        self.depth * 2 + self.name.chars().count()
    }
}

/// The rows under `schema`: its properties, or the entries of a map, or the
/// same for the items of an array, however deeply nested.
fn children(schema: &Value, depth: usize, rows: &mut Vec<Row>) {
    if depth > MAX_DEPTH {
        return;
    }
    let mut target = schema.clone();
    loop {
        target = match target.get("items") {
            Some(items) if type_names(&target).contains(&"array") => flatten(items),
            _ => break,
        };
    }
    let required: Vec<&str> = target
        .get("required")
        .and_then(Value::as_sequence)
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    if let Some(properties) = target.get("properties").and_then(Value::as_mapping) {
        for (name, property) in properties {
            let Some(name) = name.as_str() else { continue };
            let property = flatten(property);
            rows.push(Row {
                depth,
                name: name.to_string(),
                detail: details(&property, required.contains(&name)),
            });
            children(&property, depth + 1, rows);
        }
    }
    if let Some(value) = map_values(&target) {
        let value = flatten(value);
        rows.push(Row {
            depth,
            name: "<name>".to_string(),
            detail: details(&value, false),
        });
        children(&value, depth + 1, rows);
    }
}

fn has_children(schema: &Value) -> bool {
    schema.get("properties").is_some() || map_values(schema).is_some()
}

/// The schema of a map's values, for an object keyed by names the caller
/// picks (`layers` in a recipe).
fn map_values(schema: &Value) -> Option<&Value> {
    schema
        .get("additionalProperties")
        .filter(|value| value.is_mapping())
}

/// One field's line: its type, then `required`, then its limits.
fn details(schema: &Value, required: bool) -> String {
    let mut out = vec![kind(schema)];
    if required {
        out.push("required".to_string());
    }
    if let Some(value) = schema.get("const") {
        out.push(format!("must be {}", literal(value)));
    }
    if let Some(value) = schema.get("default") {
        out.push(format!("default {}", literal(value)));
    }
    out.extend(range(schema, "minimum", "maximum", ""));
    out.extend(range(schema, "minLength", "maxLength", " characters"));
    out.extend(range(schema, "minItems", "maxItems", " items"));
    out.extend(range(schema, "minProperties", "maxProperties", " entries"));
    if schema.get("additionalProperties") == Some(&Value::Bool(true))
        && schema.get("properties").is_some()
    {
        out.push("other fields allowed".to_string());
    }
    out.join(", ")
}

/// `string`, `string or null`, `array of object`, `public | private`,
/// `(integer, 0 to 30) or {field}`.
fn kind(schema: &Value) -> String {
    if let Some(values) = schema.get("enum").and_then(Value::as_sequence) {
        return values.iter().map(scalar).collect::<Vec<_>>().join(" | ");
    }
    if let Some(alternatives) = schema
        .get("oneOf")
        .or_else(|| schema.get("anyOf"))
        .and_then(Value::as_sequence)
    {
        return alternatives
            .iter()
            .map(|alternative| {
                let alternative = flatten(alternative);
                // An alternative has no row of its own to list fields under,
                // so an object names them inline.
                if let Some(fields) = alternative.get("properties").and_then(Value::as_mapping) {
                    let names: Vec<&str> = fields.keys().filter_map(Value::as_str).collect();
                    return format!("{{{}}}", names.join(", "));
                }
                let detail = details(&alternative, false);
                if detail.contains(", ") {
                    format!("({detail})")
                } else {
                    detail
                }
            })
            .collect::<Vec<_>>()
            .join(" or ");
    }
    let mut types = type_names(schema);
    if types.is_empty() {
        types = if has_children(schema) {
            vec!["object"]
        } else {
            // A `$ref` still here is one that refers to itself further up.
            match schema.get("$ref").and_then(Value::as_str) {
                Some(reference) => vec![reference.rsplit('/').next().unwrap_or(reference)],
                None => vec!["any"],
            }
        };
    }
    types
        .iter()
        .map(|name| match (*name, schema.get("items")) {
            ("array", Some(items)) => {
                let item = kind(&flatten(items));
                // `array of p | q` reads as `(array of p) or q`.
                if item.contains(" | ") || item.contains(" or ") {
                    format!("array of ({item})")
                } else {
                    format!("array of {item}")
                }
            }
            _ => name.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" or ")
}

/// `0 to 16`, `at most 64 characters`, `not empty`.
fn range(schema: &Value, min: &str, max: &str, unit: &str) -> Option<String> {
    let (low, high) = (schema.get(min), schema.get(max));
    Some(match (low.map(scalar), high.map(scalar)) {
        (Some(low), Some(high)) => format!("{low} to {high}{unit}"),
        (Some(low), None) if low == "1" && !unit.is_empty() => "not empty".to_string(),
        (Some(low), None) => format!("at least {low}{unit}"),
        (None, Some(high)) => format!("at most {high}{unit}"),
        (None, None) => return None,
    })
}

/// A value as it would be written in `--data`: a string quoted, so an empty
/// one still shows.
fn literal(value: &Value) -> String {
    match value {
        Value::String(text) => serde_json::to_string(text).unwrap_or_default(),
        other => scalar(other),
    }
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Null => "null".to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// `schema` with each `allOf` part merged in, so `allOf: [$ref, {default}]`
/// reads as one schema. The schema's own keys win; `properties` and
/// `required` are combined.
fn flatten(schema: &Value) -> Value {
    let Some(parts) = schema.get("allOf").and_then(Value::as_sequence) else {
        return schema.clone();
    };
    let mut merged = Mapping::new();
    for part in parts.iter().map(flatten) {
        let Value::Mapping(part) = part else { continue };
        for (key, value) in part {
            merge(&mut merged, key, value);
        }
    }
    let own = schema.as_mapping().into_iter().flatten();
    for (key, value) in own.filter(|(key, _)| key.as_str() != Some("allOf")) {
        merge(&mut merged, key.clone(), value.clone());
    }
    Value::Mapping(merged)
}

/// `properties` and `required` combine; any other key replaces.
fn merge(into: &mut Mapping, key: Value, value: Value) {
    match (key.as_str(), into.get_mut(&key), value) {
        (Some("properties"), Some(Value::Mapping(existing)), Value::Mapping(more)) => {
            existing.extend(more)
        }
        (Some("required"), Some(Value::Sequence(existing)), Value::Sequence(more)) => {
            existing.extend(more)
        }
        (_, _, value) => {
            into.insert(key, value);
        }
    }
}

/// `type` as a list: JSON Schema allows one name or several.
fn type_names(schema: &Value) -> Vec<&str> {
    match schema.get("type") {
        Some(Value::String(name)) => vec![name.as_str()],
        Some(Value::Sequence(names)) => names.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 100;

    fn plain(schema: &str, example: Option<BodyExample>) -> String {
        let schema: Value = serde_yaml::from_str(schema).expect("valid YAML");
        section(&schema, example.as_ref(), Style::new(), WIDTH)
    }

    #[test]
    fn nested_fields_are_indented_under_their_parent_in_spec_order() {
        let text = plain(
            r#"
type: object
required: [recipe]
properties:
  name: {type: string, maxLength: 64}
  visibility:
    allOf: [{type: string, enum: [public, private]}]
    default: private
  attribution:
    type: array
    maxItems: 3
    items:
      type: object
      required: [text]
      properties:
        text: {type: string, minLength: 1}
        link: {type: [string, "null"]}
  recipe:
    type: object
    additionalProperties: true
    required: [layers]
    properties:
      version: {type: integer, const: 1}
      layers:
        type: object
        additionalProperties:
          type: object
          properties:
            minzoom: {type: integer, minimum: 0, maximum: 16}
"#,
            None,
        );
        let expected = "\
Request body (--data):
  name           string, at most 64 characters
  visibility     public | private, default \"private\"
  attribution    array of object, at most 3 items
    text         string, required, not empty
    link         string or null
  recipe         object, required, other fields allowed
    version      integer, must be 1
    layers       object, required
      <name>     object
        minzoom  integer, 0 to 16

--schema shows the full JSON Schema, with each field's description.";
        assert_eq!(text, expected);
    }

    #[test]
    fn a_body_that_is_not_an_object_is_described_on_one_line() {
        let text = plain("{type: array, items: {type: string}}", None);
        assert!(
            text.starts_with("Request body (--data):\n  array of string\n"),
            "{text}"
        );
    }

    #[test]
    fn the_example_follows_as_indented_json_in_spec_order() {
        let example = BodyExample {
            summary: Some("Blank tileset".to_string()),
            value: serde_yaml::from_str("{name: Trees, description: Street trees}").unwrap(),
        };
        let text = plain("{type: object, properties: {}}", Some(example));
        assert!(
            text.contains(
                "\nExample (Blank tileset):\n  {\n    \"name\": \"Trees\",\n    \
                 \"description\": \"Street trees\"\n  }\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_long_line_wraps_under_its_own_column() {
        let values: Vec<String> = (0..30).map(|i| format!("value{i}")).collect();
        let schema = format!(
            "{{type: object, properties: {{kind: {{enum: [{}]}}}}}}",
            values.join(", ")
        );
        let schema: Value = serde_yaml::from_str(&schema).unwrap();
        for width in [100, 40] {
            let text = section(&schema, None, Style::new(), width);
            let lines: Vec<&str> = text.lines().skip(1).take_while(|l| !l.is_empty()).collect();
            assert!(lines.len() > 1, "{text}");
            for line in &lines {
                assert!(line.len() < width, "{line}");
            }
            for line in &lines[1..] {
                let indent = line.len() - line.trim_start().len();
                assert_eq!(indent, "  kind  ".len(), "{line}");
            }
        }
    }

    #[test]
    fn a_terminal_too_narrow_for_the_column_still_renders() {
        let text = section(
            &serde_yaml::from_str("{properties: {kind: {enum: [a, b, c, d, e, f, g, h, i]}}}")
                .unwrap(),
            None,
            Style::new(),
            5,
        );
        assert!(text.contains("\n  kind  a | b | c"), "{text}");
    }

    #[test]
    fn nested_arrays_list_their_innermost_fields() {
        let text = plain(
            "{type: array, items: {type: array, items: {properties: {x: {type: number}}}}}",
            None,
        );
        assert!(
            text.contains("  array of array of object\n    x  number\n"),
            "{text}"
        );
    }

    #[test]
    fn each_alternative_keeps_its_limits_and_fields() {
        let text = plain(
            "{properties: {zoom: {anyOf: [{type: integer, minimum: 0, maximum: 30}, \
             {type: object, properties: {field: {type: string}}}, {type: 'null'}]}}}",
            None,
        );
        assert!(
            text.contains("  zoom  (integer, 0 to 30) or {field} or null\n"),
            "{text}"
        );
    }

    #[test]
    fn a_string_default_is_quoted_so_an_empty_one_shows() {
        let text = plain(
            "{properties: {a: {type: string, default: ''}, b: {type: string, const: x}}}",
            None,
        );
        assert!(text.contains("  a  string, default \"\"\n"), "{text}");
        assert!(text.contains("  b  string, must be \"x\"\n"), "{text}");
    }

    #[test]
    fn an_array_of_alternatives_is_bracketed() {
        let text = plain(
            "{properties: {tags: {type: array, items: {enum: [p, q]}}}}",
            None,
        );
        assert!(text.contains("  tags  array of (p | q)\n"), "{text}");
    }

    #[test]
    fn an_example_json_cannot_hold_is_left_out() {
        let example = BodyExample {
            summary: None,
            // A sequence as a key: JSON keys are strings, and serde_json
            // turns only numbers and booleans into one.
            value: serde_yaml::from_str("? [a, b]\n: ok").unwrap(),
        };
        let text = plain("{properties: {a: {type: string}}}", Some(example));
        assert!(!text.contains("Example"), "{text}");
    }

    #[test]
    fn all_of_parts_and_own_properties_combine() {
        let text = plain(
            "{allOf: [{properties: {a: {type: string}}, required: [a]}], \
             properties: {b: {type: integer}}, required: [b]}",
            None,
        );
        assert!(
            text.contains("\n  a  string, required\n  b  integer, required\n"),
            "{text}"
        );
    }

    #[test]
    fn a_leftover_ref_shows_its_name() {
        let text = plain(
            "{type: object, properties: {child: {$ref: '#/components/schemas/Node'}}}",
            None,
        );
        assert!(text.contains("\n  child  Node\n"), "{text}");
    }
}
