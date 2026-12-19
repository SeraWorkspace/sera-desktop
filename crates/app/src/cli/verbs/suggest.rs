use sera_desktop_core::{chart, Session};

use crate::cli::{open, render, verb::Verb};

fn run(session: &mut Session, args: &[String]) -> Result<String, String> {
    let dataset = open(session, args)?;
    let specs = chart::suggest(&dataset.table);
    match specs.is_empty() {
        true => Ok(format!("no chart fits the columns of {}", dataset.name())),
        false => Ok(format!(
            "charts for {}\n{}",
            dataset.name(),
            render::grid(
                specs
                    .iter()
                    .map(|s| [s.family.id().to_owned(), s.describe()])
            )
        )),
    }
}

inventory::submit! { Verb("suggest", "<dataset>", "Rank the chart families that fit the data", run) }
