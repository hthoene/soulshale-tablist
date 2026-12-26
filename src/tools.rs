//! Functions for plugins that connect AI agents: `soulshale-tablist:tools`.

use std::sync::Arc;

use soulshale_plugin::calls::Data;
use soulshale_plugin::calls::tools::{Bound, Reply, Tool};
use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, data};

use crate::options::Options;
use crate::{Numbers, TabListPlugin};

/// Offers them.
pub(crate) fn offer(load: &mut Load<TabListPlugin, Concurrent>, options: Options) -> Result<()> {
    let options = Arc::new(options);
    let read = Arc::clone(&options);
    let schema = options.schema(include_str!("../config.toml"));
    load.offer_tools()
        .guide(
            "The plugin shows numbers of the server below the player list. Changed settings count \
             after a restart of the server.",
        )
        .tool(
            Tool::read(
                "get_numbers",
                "Tells the numbers players see below the player list, as of the last update: \
                 memory in MiB, CPU in cores, milliseconds per tick (below 50 the server keeps \
                 up). A number that is turned off or cannot be read is missing.",
            ),
            |this, _ctx, _call| Ok(Reply::done(numbers(&this.shared.state().numbers))),
        )
        .tool(
            Tool::read(
                "get_settings",
                "Tells the settings of the player list in force, and under after_restart those \
                 that will be different after a restart.",
            ),
            move |_this, _ctx, _call| Ok(Reply::done(read.list())),
        )
        .tool(
            Tool::change(
                "change_settings",
                "Changes settings of the player list in config.toml. They count after a restart \
                 of the server. Name only the settings to change. Answers the old and the new \
                 values.",
            )
            .undo()
            // It changes no blocks.
            .heeds([Bound::Blocks])
            .input(schema),
            move |_this, _ctx, call| options.change(call.caller(), call.data()),
        )
        .later_on(Owner::Background)
        .register()?;
    Ok(())
}

fn numbers(n: &Numbers) -> Data {
    let mib = |bytes: u64| i64::try_from(bytes >> 20).unwrap_or(i64::MAX);
    data!({
        "ram_mib": n.ram.map(|(used, _)| mib(used)),
        "ram_limit_mib": n.ram.and_then(|(_, limit)| limit).map(mib),
        "cpu_cores": n.cpu.map(|(used, _)| used),
        "cpu_cores_limit": n.cpu.map(|(_, cores)| cores),
        "ms_per_tick": n.mspt,
    })
}
