use sera_desktop_core::{Catalog, Session};

use crate::cli::{open, render, verb::Verb};

fn run(session: &mut Session, args: &[String]) -> Result<String, String> {
    let dataset = open(session, args)?;
    let catalog = Catalog::engine();
    let specs = catalog.suggest(&dataset.table);
    match specs.is_empty() {
        true => Ok(format!("no chart fits the columns of {}", dataset.name())),
        false => Ok(format!(
            "charts for {} from SeraPlot {}\n{}",
            dataset.name(),
            catalog.version,
            render::grid(
                specs
                    .iter()
                    .map(|s| [s.family.id().to_owned(), s.describe()])
            )
        )),
    }
}

inventory::submit! { Verb("suggest", "<dataset>", "Rank the SeraPlot charts that fit the data", run) }
