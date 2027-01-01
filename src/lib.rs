//! The tab-list numbers plugin: live server numbers (RAM, CPU, tick time) in the footer of
//! every player's tab list, updated on a timer and sent to each player who joins.
//!
//! It only reads the server (its control group or process, `stats`) and sends what only
//! clients see (the tab-list header and footer), so it changes nothing a session replay
//! compares. Between updates it does nothing: no work per tick.

mod options;
mod pages;
mod panel;
mod tools;
mod usage;

use std::fmt::Write as _;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulshale_plugin::prelude::*;
use soulshale_plugin::scheduler::{self, TaskId};
use soulshale_plugin::{Concurrent, ConcurrentPlugin};

use crate::options::Options;
use crate::usage::{Sample, Source};

/// Ticks per second at the normal tick rate: the timer counts ticks.
const TICKS_PER_SECOND: u64 = 20;
/// Seconds between updates without `interval`: short enough that the numbers follow load changes.
const DEFAULT_INTERVAL_SECONDS: i64 = 10;
/// The longest header a tool may set, in letters.
const MAX_HEADER: usize = 1000;
/// Seconds from the start to the first update: the CPU needs a span to measure.
const FIRST_UPDATE_SECONDS: u64 = 5;

/// The `config.toml` of the first start.
const DEFAULTS: &str = include_str!("../config.toml");

/// What the footer shows, from `config.toml`.
#[derive(Clone, Debug)]
struct Settings {
    interval_seconds: u64,
    ram: bool,
    cpu: bool,
    mspt: bool,
    header: Text,
}

impl Settings {
    fn read(options: &mut Options) -> Settings {
        let header = options.text("header", MAX_HEADER);
        Settings {
            interval_seconds: options
                .whole("interval", (5, 3600), DEFAULT_INTERVAL_SECONDS)
                .unsigned_abs(),
            ram: options.switch("ram", true),
            cpu: options.switch("cpu", true),
            mspt: options.switch("mspt", false),
            header: if header.is_empty() {
                Text::plain("")
            } else {
                Text::mini(&header)
            },
        }
    }
}

/// The numbers of an update: the configured ones that can be read here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Numbers {
    /// Memory in use and its limit, in bytes.
    ram: Option<(u64, Option<u64>)>,
    /// Cores in use and those the server may use.
    cpu: Option<(f64, f64)>,
    /// Milliseconds per tick.
    mspt: Option<f64>,
}

/// What the timer, the join handler and the tools share.
#[derive(Debug)]
struct Shared {
    settings: Settings,
    source: Source,
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    /// The CPU time of the last update (or of the start).
    last: Option<Sample>,
    /// The footer of the last update; `None` before the first.
    footer: Option<Text>,
    /// The numbers in it.
    numbers: Numbers,
    task: Option<TaskId>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the numbers, keeps the footer for players who join and sends it to everyone.
    fn update(&self) -> Result<()> {
        let footer = {
            let mut state = self.state();
            let sample = self.source.sample();
            let cpu = match (state.last, sample) {
                (Some(old), Some(new)) => usage::cpu_between(old, new),
                _ => None,
            };
            if sample.is_some() {
                state.last = sample;
            }
            state.numbers = self.numbers(cpu);
            let footer = state.numbers.footer();
            state.footer.clone_from(&footer);
            footer
        };
        if let Some(footer) = footer {
            for player in Player::online()? {
                // A player who just left is no error.
                let _ = player.tab_list(&self.settings.header, &footer);
            }
        }
        Ok(())
    }

    fn numbers(&self, cpu: Option<f64>) -> Numbers {
        let settings = &self.settings;
        let ram = settings.ram.then(|| self.source.memory()).flatten();
        let cpu = cpu
            .filter(|_| settings.cpu)
            .map(|cpu| (cpu, self.source.cores()));
        // Without RAM and CPU (not Linux) the tick time stands in, so the footer is not empty.
        let mspt = (settings.mspt || (ram.is_none() && cpu.is_none()))
            .then(|| soulshale_plugin::server::stats().ok())
            .flatten()
            .map(|stats| stats.mspt);
        Numbers { ram, cpu, mspt }
    }
}

impl Numbers {
    /// The footer that shows them, `None` without any.
    fn footer(&self) -> Option<Text> {
        let mut parts = Vec::new();
        if let Some((used, limit)) = self.ram {
            let mut ram = format!("{}", used >> 20);
            if let Some(limit) = limit {
                let _ = write!(ram, " / {}", limit >> 20);
            }
            parts.push(("RAM", ram + " MiB"));
        }
        if let Some((used, cores)) = self.cpu {
            parts.push(("CPU", format!("{used:.1} / {cores} cores")));
        }
        if let Some(mspt) = self.mspt {
            parts.push(("MSPT", format!("{mspt:.1}")));
        }
        (!parts.is_empty()).then(|| Text::mini(&markup(&parts)))
    }
}

/// `<gold>RAM </gold><white>812 MiB</white><dark_gray> · </dark_gray>...`
fn markup(parts: &[(&str, String)]) -> String {
    let mut out = String::new();
    for (i, (label, value)) in parts.iter().enumerate() {
        if i > 0 {
            out.push_str("<dark_gray> · </dark_gray>");
        }
        let _ = write!(out, "<gold>{label} </gold><white>{value}</white>");
    }
    out
}

struct TabListPlugin {
    shared: Arc<Shared>,
}

impl ConcurrentPlugin for TabListPlugin {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let config = load.config(DEFAULTS)?;
        let mut options = Options::new(config, DEFAULTS);
        let shared = Arc::new(Shared {
            settings: Settings::read(&mut options),
            source: Source::find(),
            state: Mutex::new(State::default()),
        });
        load.on::<event::PlayerJoin>().handle(|this, _ctx, e| {
            let footer = this.shared.state().footer.clone();
            if let Some(footer) = footer {
                let _ = Player::new(e.player()).tab_list(&this.shared.settings.header, &footer);
            }
            Ok(())
        })?;
        let options = Arc::new(options);
        // An older server cannot offer them; the plugin works without.
        if let Err(e) = panel::offer(load, &options, &pages::PAGE) {
            soulshale_plugin::warn!("No page for panels: {e}");
        }
        if let Err(e) = tools::offer(load, options) {
            soulshale_plugin::warn!("No functions for AI agents: {e}");
        }
        Ok(TabListPlugin { shared })
    }

    fn enable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        let shared = Arc::clone(&self.shared);
        let task = scheduler::every(
            Owner::Global,
            FIRST_UPDATE_SECONDS * TICKS_PER_SECOND,
            self.shared.settings.interval_seconds * TICKS_PER_SECOND,
            move |_ctx| shared.update(),
        )?;
        let mut state = self.shared.state();
        state.last = self.shared.source.sample();
        state.task = Some(task);
        Ok(())
    }

    fn disable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        let mut state = self.shared.state();
        if let Some(task) = state.task.take() {
            let _ = task.cancel();
        }
        *state = State::default();
        Ok(())
    }
}

soulshale_plugin::export_plugin!(concurrent TabListPlugin);

#[cfg(test)]
mod agent;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_labelled_and_separated() {
        let parts = [
            ("RAM", "812 MiB".to_owned()),
            ("CPU", "0.4 / 2 cores".to_owned()),
        ];
        assert_eq!(
            markup(&parts),
            "<gold>RAM </gold><white>812 MiB</white><dark_gray> · </dark_gray>\
             <gold>CPU </gold><white>0.4 / 2 cores</white>"
        );
    }
}
