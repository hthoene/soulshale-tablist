//! The settings other plugins may read and change, for AI agents (`tools.rs`) and for a panel
//! (`panel.rs`): what `load` reads through [`Options`] is noted with its limits, and a change is
//! checked against the same limits and written to `config.toml`. As a change by hand, it counts
//! after a restart.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::sync::{Mutex, MutexGuard, PoisonError};

use soulshale_plugin::calls::Data;
use soulshale_plugin::calls::tools::Reply;
use soulshale_plugin::{Config, Ctx, Result, data, data_dir, raw};

/// What a setting may be, and what it is when `config.toml` says nothing valid.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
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

    pub(crate) fn default(self) -> Data {
        match self {
            Kind::Switch { default } => default.into(),
            Kind::Whole { default, .. } => default.into(),
            Kind::Text { .. } => "".into(),
        }
    }

    /// `value` when the setting may be that.
    pub(crate) fn accept(self, value: &Data) -> Option<Data> {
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
    pub(crate) fn limits(self) -> String {
        match self {
            Kind::Switch { .. } => "true or false".to_owned(),
            Kind::Whole { min, max, .. } => format!("a whole number from {min} to {max}"),
            Kind::Text { max } => format!("a text of at most {max} letters"),
        }
    }

    /// What it may be, in the words of a panel.
    pub(crate) fn shape(self) -> Data {
        match self {
            Kind::Switch { .. } => data!({ "kind": "yes-no" }),
            Kind::Whole { min, max, .. } => data!({ "kind": "whole", "from": min, "to": max }),
            Kind::Text { max } => data!({
                "kind": "text", "most": i64::try_from(max).unwrap_or(i64::MAX),
                "markup": "minimessage",
            }),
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
#[derive(Debug)]
pub(crate) struct Known {
    pub(crate) key: &'static str,
    pub(crate) kind: Kind,
    /// What the plugin runs with.
    pub(crate) now: Data,
    /// Why nobody can change it in `config.toml`.
    pub(crate) fixed: Option<String>,
}

impl Known {
    /// What the plugin runs with after a restart.
    pub(crate) fn next(&self, options: &Options) -> Data {
        (self.kind.read(options.config, self.key)).unwrap_or_else(|_| self.kind.default())
    }
}

/// The settings read so far.
#[derive(Debug)]
pub(crate) struct Options {
    config: Config,
    /// The default `config.toml`.
    defaults: &'static str,
    known: Vec<Known>,
    /// Held while `config.toml` is read again and changed.
    changing: Mutex<()>,
}

impl Options {
    pub(crate) fn new(config: Config, defaults: &'static str) -> Options {
        Options {
            config,
            defaults,
            known: Vec::new(),
            changing: Mutex::new(()),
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
            fixed: None,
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

    pub(crate) fn find(&self, key: &str) -> Option<&Known> {
        self.known.iter().find(|known| known.key == key)
    }

    /// The JSON Schema of a change: every setting with its explanation.
    pub(crate) fn schema(&self) -> Data {
        let all = self.known.iter().map(|known| {
            let text = self.comment(known.key);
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
            let next = known.next(self);
            if next != known.now {
                waiting.insert(known.key.to_owned(), next);
            }
        }
        data!({ "settings": Data::Fields(settings), "after_restart": Data::Fields(waiting) })
    }

    /// Reads `config.toml` again, so that a change somebody has made by hand is seen. Nobody else
    /// changes it until the guard is gone.
    pub(crate) fn fresh(&self) -> Result<MutexGuard<'_, ()>> {
        let guard = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        raw::data::config_load(self.defaults)?;
        Ok(guard)
    }

    /// Writes these settings to `config.toml`, all or none. Whether they are on the disk for sure,
    /// also after a loss of power. `caller` is the plugin that asks.
    pub(crate) fn store(
        &self,
        _changing: &MutexGuard<'_, ()>,
        caller: &str,
        changes: &BTreeMap<&'static str, Data>,
    ) -> Result<bool> {
        if changes.is_empty() {
            return Ok(true);
        }
        let set = |key: &str, value: &Data| self.config.set(key, &toml(value));
        let known = self.known.iter().filter(|k| changes.contains_key(k.key));
        let old: Vec<_> = known.map(|known| (known.key, known.next(self))).collect();
        let saved = (changes.iter())
            .try_for_each(|(key, new)| set(key, new))
            .and_then(|()| self.config.save());
        if let Err(e) = saved {
            // A later change must not write these, too.
            for (key, old) in &old {
                let _ = set(key, old);
            }
            return Err(e);
        }
        let keys: Vec<&str> = changes.keys().copied().collect();
        soulshale_plugin::info!(
            "{caller} changed {} in config.toml, which counts after a restart",
            keys.join(", ")
        );
        Ok(synced())
    }

    /// Writes the settings of `request` to `config.toml`: all of them, or none when one is not
    /// allowed. `caller` is the plugin that asks.
    pub(crate) fn change(&self, ctx: &Ctx<'_>, caller: &str, request: &Data) -> Result<Reply> {
        let empty = BTreeMap::new();
        let wanted = match request {
            Data::Fields(fields) => fields,
            _ => &empty,
        };
        let changing = self.fresh()?;
        let (mut changes, mut changed) = (BTreeMap::new(), BTreeMap::new());
        for (key, value) in wanted.iter().filter(|(_, value)| **value != Data::Null) {
            let Some(known) = self.find(key) else {
                let text = format!("There is no setting {key:?} that can be changed here.");
                return Ok(Reply::refused("not-found", text));
            };
            let Some(new) = known.kind.accept(value) else {
                let text = format!("{key} has to be {}.", known.kind.limits());
                return Ok(Reply::refused("limit", text));
            };
            let one = data!({ "old": known.next(self), "new": new.clone() });
            changed.insert(key.clone(), one);
            changes.insert(known.key, new);
        }
        if changes.is_empty() {
            return Ok(Reply::refused("nothing", "Name at least one setting."));
        }
        self.store(&changing, caller, &changes)?;
        drop(changing);
        crate::panel::changed(ctx, caller, changes.into_keys().collect());
        Ok(Reply::done(data!({
            "changed": Data::Fields(changed), "restart_needed": true,
        })))
    }

    /// The comment above `key` in the default `config.toml`, as one line.
    pub(crate) fn comment(&self, key: &str) -> String {
        comment(self.defaults, key)
    }
}

/// Waits until `config.toml` is on the disk.
fn synced() -> bool {
    let Ok(folder) = data_dir() else {
        return false;
    };
    // Windows syncs only what is open for writing.
    let file =
        (OpenOptions::new().read(true).write(cfg!(windows))).open(folder.join("config.toml"));
    let is_synced = file.and_then(|file| file.sync_all()).is_ok();
    // The new name of the file; not every file system can do it.
    if cfg!(unix) {
        let _ = File::open(folder).and_then(|folder| folder.sync_all());
    }
    is_synced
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
