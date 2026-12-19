use sera_desktop_core::Session;

use crate::cli::{open, render, verb::Verb};

fn run(session: &mut Session, args: &[String]) -> Result<String, String> {
    let dataset = open(session, args)?;
    let table = &dataset.table;
    let (rows, cols) = table.shape();
    let columns = render::grid(table.columns().map(|(name, column)| {
        [
            name.to_owned(),
            column.kind().label().to_owned(),
            format!("{} nulls", column.validity().nulls()),
            render::bytes(column.bytes()),
        ]
    }));
    Ok(format!(
        "{} — {rows} rows × {cols} columns, {} in memory\n{columns}",
        dataset.name(),
        render::bytes(table.bytes())
    ))
}

inventory::submit! { Verb("describe", "<dataset>", "Column kinds, nulls and memory footprint", run) }
