//! What the page with the settings shows.

use crate::panel::{Field, Page, Section};

pub(crate) const PAGE: Page = Page {
    title: "Player list",
    help: "The numbers below the player list.",
    sections: &[
        Section {
            id: "numbers",
            title: "Numbers",
            fields: &[
                Field::new("ram", "Show the memory"),
                Field::new("cpu", "Show the CPU"),
                Field::new("mspt", "Show the tick time"),
                Field {
                    unit: "seconds",
                    ..Field::new("interval", "Time between updates")
                },
            ],
        },
        Section {
            id: "above",
            title: "Above the list",
            fields: &[Field {
                look: "long-text",
                ..Field::new("header", "Header")
            }],
        },
    ],
};
