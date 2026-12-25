use serde_json::{Map, Value};

use super::timestamp::{self, Millis};
use super::{Field, Level};
use crate::sanitize::strip_controls;

const TIME_KEYS: [&str; 4] = ["time", "timestamp", "@timestamp", "ts"];
const LEVEL_KEYS: [&str; 4] = ["level", "severity", "lvl", "levelname"];
const MESSAGE_KEYS: [&str; 2] = ["message", "msg"];
/// Rust's `tracing` nests the message in this object.
const NESTED_FIELDS_KEY: &str = "fields";

/// Whether the time, the level or the message is read from this field.
#[cfg(feature = "gui")]
pub fn is_known_key(name: &str) -> bool {
    TIME_KEYS.contains(&name) || LEVEL_KEYS.contains(&name) || MESSAGE_KEYS.contains(&name)
}

pub struct Record {
    pub time: Option<String>,
    pub stamp: Option<Millis>,
    pub level: Option<Level>,
    /// The level as written, when it is not one of the known ones.
    pub unknown_level: Option<String>,
    pub message: Option<String>,
    pub fields: Box<[Field]>,
}

/// Returns `None` when the line is not a JSON object.
pub fn recognise(line: &str) -> Option<Record> {
    if !line.trim_start().starts_with('{') {
        return None;
    }
    let object: Map<String, Value> = serde_json::from_str(line).ok()?;
    let nested = object.get(NESTED_FIELDS_KEY).and_then(Value::as_object);
    let level = find(&object, &LEVEL_KEYS, read_level);
    let written_level = || find(&object, &LEVEL_KEYS, read_unknown_level);
    Some(Record {
        time: find(&object, &TIME_KEYS, read_time),
        stamp: find(&object, &TIME_KEYS, read_stamp),
        level,
        unknown_level: if level.is_none() { written_level() } else { None },
        message: find(&object, &MESSAGE_KEYS, read_message)
            .or_else(|| find(nested?, &MESSAGE_KEYS, read_message)),
        fields: object.iter().map(to_field).collect(),
    })
}

fn find<T>(object: &Map<String, Value>, keys: &[&str], read: fn(&Value) -> Option<T>) -> Option<T> {
    keys.iter().filter_map(|key| object.get(*key)).find_map(read)
}

fn to_field((name, value): (&String, &Value)) -> Field {
    let value = match value {
        Value::String(text) => text.split('\n').map(strip_controls).collect::<Vec<_>>().join("\n"),
        other => strip_controls(&other.to_string()),
    };
    Field { name: strip_controls(name), value }
}

fn read_time(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(strip_controls(text)),
        Value::Number(number) => timestamp::format_epoch(number.as_f64()?),
        _ => None,
    }
}

fn read_stamp(value: &Value) -> Option<Millis> {
    match value {
        Value::String(text) => timestamp::parse(text.trim()),
        Value::Number(number) => timestamp::from_epoch(number.as_f64()?),
        _ => None,
    }
}

fn read_level(value: &Value) -> Option<Level> {
    match value {
        Value::String(name) => Level::from_name(name.trim()),
        Value::Number(number) => Level::from_number(number.as_u64()?),
        _ => None,
    }
}

fn read_unknown_level(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(name) => Some(strip_controls(name)),
        other => Some(strip_controls(&other.to_string())),
    }
    .filter(|name| !name.trim().is_empty())
}

fn read_message(value: &Value) -> Option<String> {
    value.as_str().map(strip_controls)
}
