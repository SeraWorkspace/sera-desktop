use sera_desktop_core::{cache::Usage, command, kernel, source, Session};

use crate::cli::{render, verb::Verb};

fn formats(_: &mut Session, _: &[String]) -> Result<String, String> {
    Ok(render::grid(source::all().map(|s| {
        [
            s.id().to_owned(),
            s.extensions()
                .iter()
                .map(|e| format!(".{e}"))
                .collect::<Vec<_>>()
                .join(" "),
        ]
    })))
}

fn commands(_: &mut Session, _: &[String]) -> Result<String, String> {
    Ok(render::grid(command::all().iter().map(|c| {
        [
            c.id().to_owned(),
            c.title().to_owned(),
            c.shortcut().unwrap_or_default().to_owned(),
        ]
    })))
}

fn engine(session: &mut Session, _: &[String]) -> Result<String, String> {
    let kernels = render::grid(kernel::all().map(|k| {
        let state = match (k.available(), k.name() == kernel::best().name()) {
            (true, true) => "active",
            (true, false) => "available",
            (false, _) => "unsupported",
        };
        [
            k.name().to_owned(),
            format!("rank {}", k.rank()),
            state.to_owned(),
        ]
    }));
    let Usage {
        entries,
        used,
        budget,
        hits,
        misses,
    } = session.usage();
    Ok(format!(
        "kernels\n{kernels}\n\ncache\n  {entries} tables, {} of {}, {hits} hits, {misses} misses\n  files of {} or more are memory-mapped",
        render::bytes(used),
        render::bytes(budget),
        render::bytes(source::MAP_THRESHOLD as usize),
    ))
}

inventory::submit! { Verb("formats", "", "Data formats the studio can open", formats) }
inventory::submit! { Verb("commands", "", "Every studio command and its shortcut", commands) }
inventory::submit! { Verb("engine", "", "Active SIMD kernel and cache budget", engine) }
