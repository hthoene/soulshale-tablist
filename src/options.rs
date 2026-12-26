//! The settings a plugin that connects AI agents may read and change: what `load` reads through
//! [`Options`] is noted with its limits, and a change is checked against the same limits and
//! written to `config.toml`. As a change by hand, it counts after a restart.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use soulshale_plugin::calls::Data;
use soulshale_plugin::calls::tools::Reply;
use soulshale_plugin::{Config, Result, data};

/// What a setting may be, and what it is when `config.toml` says nothing valid.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Switch { default: bool },
    Whole { min: i64, max: i64, default: i64 },
    Text { max: usize },
}

impl Kind {
    /// What `config.toml` says; `Err` when it is not allowed.
    fn read(self, config: Config, key: &str) -> Result<Data, &'static str> {
        let found = match self {
            Kind::Switch { .. } => config.bool(key).ok().map(Data::Bool),
            Kind::Whole { .. } => config.int(key).ok().map(Data::Int),
            Kind::Text { .. } => config.string(key).ok().map(Data::Text),
        };
        match found {
            None => Ok(self.default()),
            // The limit is only for changes by a tool.
            Some(text @ Data::Text(_)) => Ok(text),
            Some(value) => self.accept(&value).ok_or("not allowed"),
        }
    }

    fn default(self) -> Data {
        match self {
            Kind::Switch { default } => default.into(),
            Kind::Whole { default, .. } => default.into(),
            Kind::Text { .. } => "".into(),
        }
    }

    /// `value` when the setting may be that.
    fn accept(self, value: &Data) -> Option<Data> {
        match (self, value) {
            (Kind::Switch { .. }, Data::Bool(v)) => Some((*v).into()),
            (Kind::Whole { min, max, .. }, Data::Int(v)) => {
                (min..=max).contains(v).then(|| (*v).into())
            }
            (Kind::Text { max }, Data::Text(v)) => {
                (v.chars().count() <= max).then(|| v.as_str().into())
            }
            _ => None,
        }
    }

    /// What it has to be, in words.
    fn limits(self) -> String {
        match self {
            Kind::Switch { .. } => "true or false".to_owned(),
            Kind::Whole { min, max, .. } => format!("a whole number from {min} to {max}"),
            Kind::Text { max } => format!("a text of at most {max} letters"),
        }
    }

    /// The JSON Schema of it.
    fn schema(self, text: String) -> Data {
        match self {
            Kind::Switch { .. } => data!({ "type": "boolean", "description": text }),
            Kind::Whole { min, max, .. } => data!({
                "type": "integer", "minimum": min, "maximum": max, "description": text,
            }),
            Kind::Text { max } => data!({
                "type": "string", "maxLength": i64::try_from(max).unwrap_or(i64::MAX),
                "description": text,
            }),
        }
    }
}

/// A setting that was read.
#[derive(Clone, Debug)]
struct Known {
    key: &'static str,
    kind: Kind,
    /// What the plugin runs with.
    now: Data,
}

impl Known {
    /// What the plugin runs with after a restart.
    fn next(&self, config: Config) -> Data {
        (self.kind.read(config, self.key)).unwrap_or_else(|_| self.kind.default())
    }
}

/// The settings read so far.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    config: Config,
    known: Vec<Known>,
}

impl Options {
    pub(crate) fn new(config: Config) -> Options {
        Options {
            config,
            known: Vec::new(),
        }
    }

    /// Reads and notes a setting; one that is not allowed counts as the default, with a warning.
    fn read(&mut self, key: &'static str, kind: Kind) -> Data {
        let now = kind.read(self.config, key).unwrap_or_else(|_| {
            soulshale_plugin::warn!("{key} is not {}, using the default", kind.limits());
            kind.default()
        });
        self.known.push(Known {
            key,
            kind,
            now: now.clone(),
        });
        now
    }

    pub(crate) fn switch(&mut self, key: &'static str, default: bool) -> bool {
        self.read(key, Kind::Switch { default })
            .to()
            .unwrap_or(default)
    }

    /// A whole number within `min..=max`.
    pub(crate) fn whole(&mut self, key: &'static str, (min, max): (i64, i64), default: i64) -> i64 {
        self.read(key, Kind::Whole { min, max, default })
            .to()
            .unwrap_or(default)
    }

    /// A text; a tool may set one of at most `max` letters.
    pub(crate) fn text(&mut self, key: &'static str, max: usize) -> String {
        self.read(key, Kind::Text { max }).to().unwrap_or_default()
    }

    /// The JSON Schema of a change: every setting with the comment `defaults`, the default
    /// `config.toml`, has above it.
    pub(crate) fn schema(&self, defaults: &str) -> Data {
        let all = self.known.iter().map(|known| {
            let text = comment(defaults, known.key);
            (known.key.to_owned(), known.kind.schema(text))
        });
        data!({ "type": "object", "properties": Data::Fields(all.collect()) })
    }

    /// The settings in force, and those that are different after a restart.
    pub(crate) fn list(&self) -> Data {
        let mut settings = BTreeMap::new();
        let mut waiting = BTreeMap::new();
        for known in &self.known {
            settings.insert(known.key.to_owned(), known.now.clone());
            let next = known.next(self.config);
            if next != known.now {
                waiting.insert(known.key.to_owned(), next);
            }
        }
        data!({ "settings": Data::Fields(settings), "after_restart": Data::Fields(waiting) })
    }

    /// Writes the settings of `request` to `config.toml`: all of them, or none when one is not
    /// allowed. `caller` is the plugin that asks.
    pub(crate) fn change(&self, caller: &str, request: &Data) -> Result<Reply> {
        let empty = BTreeMap::new();
        let wanted = match request {
            Data::Fields(fields) => fields,
            _ => &empty,
        };
        let mut changes = Vec::new();
        for (key, value) in wanted.iter().filter(|(_, value)| **value != Data::Null) {
            let Some(known) = self.known.iter().find(|known| known.key == key) else {
                let text = format!("There is no setting {key:?} that can be changed here.");
                return Ok(Reply::refused("not-found", text));
            };
            let Some(new) = known.kind.accept(value) else {
                let text = format!("{key} has to be {}.", known.kind.limits());
                return Ok(Reply::refused("limit", text));
            };
            changes.push((known.key, known.next(self.config), new));
        }
        if changes.is_empty() {
            return Ok(Reply::refused("nothing", "Name at least one setting."));
        }
        let set = |key: &str, value: &Data| self.config.set(key, &toml(value));
        let saved = (changes.iter())
            .try_for_each(|(key, _, new)| set(key, new))
            .and_then(|()| self.config.save());
        if let Err(e) = saved {
            // A later change must not write these, too.
            for (key, old, _) in &changes {
                let _ = set(key, old);
            }
            return Err(e);
        }
        let keys: Vec<&str> = changes.iter().map(|(key, ..)| *key).collect();
        soulshale_plugin::info!(
            "{caller} changed {} in config.toml, which counts after a restart",
            keys.join(", ")
        );
        let changed = changes
            .into_iter()
            .map(|(key, old, new)| (key.to_owned(), data!({ "old": old, "new": new })));
        Ok(Reply::done(data!({
            "changed": Data::Fields(changed.collect()), "restart_needed": true,
        })))
    }
}

/// The comment above `key` in a `config.toml`, as one line.
fn comment(defaults: &str, key: &str) -> String {
    let mut lines = Vec::new();
    for line in defaults.lines() {
        if let Some(text) = line.strip_prefix('#') {
            lines.push(text.trim());
        } else if line.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
            break;
        } else {
            lines.clear();
        }
    }
    lines.join(" ")
}

/// A value of a setting in TOML.
fn toml(value: &Data) -> String {
    match value {
        Data::Bool(v) => v.to_string(),
        Data::Int(v) => v.to_string(),
        Data::Text(v) => quoted(v),
        _ => String::new(),
    }
}

/// `text` as a TOML string of one line.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
