use std::{path::Path, process::ExitCode};

use sera_desktop_core::{chart, command, source, Table};

fn describe(table: &Table) -> String {
    let (rows, cols) = table.shape();
    let columns = table
        .columns
        .iter()
        .map(|c| {
            format!(
                "  {c:<24} {:?}",
                table.kind(c).unwrap_or(sera_desktop_core::Kind::Empty)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let suggestions = chart::suggest(table)
        .iter()
        .map(|spec| {
            let roles = spec
                .bindings
                .iter()
                .map(|(role, column)| format!("{role}={column}"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("  {:<12} {roles}", spec.family.id())
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{rows} rows × {cols} columns\n{columns}\n\nSuggested charts\n{suggestions}")
}

fn usage() -> String {
    let mut sources = source::all()
        .flat_map(|s| s.extensions().iter().map(|e| format!(".{e}")))
        .collect::<Vec<_>>();
    sources.sort();
    let sources = sources.join(" ");
    let commands = command::all()
        .iter()
        .map(|c| {
            format!(
                "  {:<16} {:<36} {}",
                c.id(),
                c.title(),
                c.shortcut().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "sera-desktop {}\n\nusage: sera-desktop <dataset>\nreads: {sources}\n\ncommands\n{commands}",
        env!("CARGO_PKG_VERSION")
    )
}

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        None | Some("-h" | "--help") => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        Some("-V" | "--version") => {
            println!("sera-desktop {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(path) => match source::open(Path::new(path)) {
            Ok(table) => {
                println!("{}", describe(&table));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("sera-desktop: {path}: {error}");
                ExitCode::FAILURE
            }
        },
    }
}
