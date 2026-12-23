use std::{path::Path, time::Instant};

use sera_desktop_core::{
    insight, kernel, profile,
    shape::{self, Request, Series},
    source, Kind, Session, Table,
};

use crate::cli::{render, verb::Verb};

const RUNS: usize = 3;

fn best<T, E>(mut run: impl FnMut() -> Result<T, E>) -> Result<(f64, T), E> {
    let mut fastest = f64::MAX;
    let mut last = None;
    for _ in 0..RUNS {
        let started = Instant::now();
        let value = run()?;
        fastest = fastest.min(started.elapsed().as_secs_f64() * 1e3);
        last = Some(value);
    }
    Ok((fastest, last.expect("at least one run")))
}

fn columns(table: &Table, kind: Kind) -> Vec<&str> {
    table
        .names()
        .iter()
        .map(String::as_str)
        .filter(|name| table.kind(name) == Some(kind))
        .collect()
}

fn plans(table: &Table) -> Vec<(&'static str, Vec<(&'static str, &str)>)> {
    let (text, numbers) = (
        columns(table, Kind::Categorical),
        columns(table, Kind::Numeric),
    );
    let candidates = [
        (
            "category",
            vec![("labels", text.first()), ("values", numbers.first())],
        ),
        (
            "series",
            vec![("x", numbers.first()), ("y", numbers.get(1))],
        ),
        (
            "points",
            vec![("x", numbers.first()), ("y", numbers.get(1))],
        ),
        ("distribution", vec![("values", numbers.first())]),
    ];
    candidates
        .into_iter()
        .filter_map(|(shaper, roles)| {
            roles
                .into_iter()
                .map(|(role, column)| column.map(|c| (role, *c)))
                .collect::<Option<Vec<_>>>()
                .map(|bound| (shaper, bound))
        })
        .collect()
}

fn points(shaped: &shape::Shaped) -> usize {
    shaped.first().map_or(0, |(_, series)| match series {
        Series::Numbers(n) => n.len(),
        Series::Labels(l) => l.len(),
        Series::Matrix(m) => m.iter().map(Vec::len).sum(),
    })
}

const BINS: usize = 64;

fn kernels(table: &Table) -> Vec<[String; 3]> {
    let Some(values) = columns(table, Kind::Numeric)
        .into_iter()
        .filter_map(|name| table.column(name))
        .find(|column| column.validity().is_dense())
        .and_then(|column| column.numbers())
    else {
        return Vec::new();
    };
    let rate = |ms: f64| format!("{:.1} GB/s", (values.len() * 8) as f64 / 1e6 / ms);
    kernel::all()
        .filter(|k| k.available())
        .flat_map(|k| {
            let (sum, _) = best(|| Ok::<_, ()>(k.sum(values))).expect("kernels cannot fail");
            let (span, (min, max)) =
                best(|| Ok::<_, ()>(k.min_max(values))).expect("kernels cannot fail");
            let scale = BINS as f64 / (max - min).max(f64::MIN_POSITIVE);
            let (bin, _) = best(|| {
                let mut counts = [0u32; BINS];
                k.bin(values, min, scale, &mut counts);
                Ok::<_, ()>(counts)
            })
            .expect("kernels cannot fail");
            [("sum", sum), ("min/max", span), ("histogram", bin)].map(|(stage, ms)| {
                [
                    format!("{stage} · {}", k.name()),
                    format!("{ms:.2} ms"),
                    rate(ms),
                ]
            })
        })
        .collect()
}

fn run(_: &mut Session, args: &[String]) -> Result<String, String> {
    let path = Path::new(args.first().ok_or("missing <dataset> argument")?);
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len() as f64;
    let (parse, table) = best(|| source::open(path)).map_err(|e| e.to_string())?;
    let mut rows = vec![[
        "parse".to_owned(),
        format!("{parse:.1} ms"),
        format!("{:.0} MB/s", size / 1e6 / (parse / 1e3)),
    ]];
    let (took, profiled) = best(|| Ok::<_, String>(profile(&table).len()))?;
    rows.push([
        "profile".into(),
        format!("{took:.1} ms"),
        format!("{profiled} columns"),
    ]);
    let (took, found) = best(|| Ok::<_, String>(insight::insights(&table).len()))?;
    rows.push([
        "insights".into(),
        format!("{took:.1} ms"),
        format!("{found} findings"),
    ]);
    rows.extend(kernels(&table));
    for (shaper, bindings) in plans(&table) {
        let request = Request {
            table: &table,
            bindings,
            aggregate: "sum",
            budget: 0,
            detail: Default::default(),
            calendar: Default::default(),
            quick: Default::default(),
        };
        let (took, shaped) = best(|| shape::shape(shaper, &request)).map_err(|e| e.to_string())?;
        rows.push([
            shaper.into(),
            format!("{took:.1} ms"),
            format!("{} points", points(&shaped)),
        ]);
    }
    let (count, width) = table.shape();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    Ok(format!(
        "{} — {count} rows × {width} columns, {}, best of {RUNS} on {threads} threads\n{}",
        path.display(),
        render::bytes(size as usize),
        render::grid(rows)
    ))
}

inventory::submit! { Verb("bench", "<dataset>", "Time parsing, profiling, insights and chart shaping", run) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_every_stage_that_fits_the_data() {
        let path = std::env::temp_dir().join(format!("sera-bench-{}.csv", std::process::id()));
        std::fs::write(&path, "region,sales,margin\nnorth,3,0.2\nsouth,5,0.3\n").unwrap();
        let report = run(&mut Session::default(), &[path.display().to_string()]).unwrap();
        [
            "parse",
            "profile",
            "insights",
            "category",
            "series",
            "points",
            "distribution",
            "sum · scalar",
            "histogram · scalar",
        ]
        .iter()
        .for_each(|stage| assert!(report.contains(stage), "{stage} missing from\n{report}"));
        assert!(run(&mut Session::default(), &[]).is_err());
    }
}
