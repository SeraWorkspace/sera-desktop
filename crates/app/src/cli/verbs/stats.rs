use sera_desktop_core::{kernel, Session};

use crate::cli::{open, render, verb::Verb};

fn run(session: &mut Session, args: &[String]) -> Result<String, String> {
    let dataset = open(session, args)?;
    let rows = dataset.table.columns().filter_map(|(name, column)| {
        kernel::stats(column).map(|s| {
            [
                name.to_owned(),
                format!("n={}", s.count),
                format!("min={}", render::number(s.min)),
                format!("max={}", render::number(s.max)),
                format!("mean={}", s.mean().map_or_else(String::new, render::number)),
                format!("sum={}", render::number(s.sum)),
            ]
        })
    });
    Ok(format!(
        "numeric columns of {} (kernel: {})\n{}",
        dataset.name(),
        kernel::best().name(),
        render::grid(rows)
    ))
}

inventory::submit! { Verb("stats", "<dataset>", "Count, min, max, mean and sum of every numeric column", run) }
