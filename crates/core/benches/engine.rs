use std::{hint::black_box, path::PathBuf, time::Duration};

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};

use sera_desktop_core::{
    insight, kernel, pivot,
    process::{self, Form},
    profile,
    shape::{self, Aggregate, Calculation, Calendar, Quick, Request},
    sink, source, Process, Table, TableBuilder,
};

const ROWS: usize = 100_000;
const BINS: usize = 64;
const REGIONS: [&str; 5] = ["North", "South", "East", "West", "Central"];
const CHANNELS: [&str; 3] = ["Online", "Store", "Partner"];

struct Field(&'static str, fn(usize) -> String);

const FIELDS: &[Field] = &[
    Field("region", |i| REGIONS[i % REGIONS.len()].to_owned()),
    Field("channel", |i| CHANNELS[(i / 7) % CHANNELS.len()].to_owned()),
    Field("day", |i| {
        format!("2024-{:02}-{:02}", 1 + i % 12, 1 + (i / 12) % 28)
    }),
    Field("amount", |i| {
        format!("{:.2}", ((i * 7919) % 100_000) as f64 / 37.0)
    }),
    Field("units", |i| ((i * 31) % 97 + 1).to_string()),
    Field("margin", |i| {
        format!("{:.3}", ((i * 13) % 1000) as f64 / 1000.0)
    }),
];

const BINDINGS: &[(&str, &str)] = &[
    ("labels", "region"),
    ("group", "channel"),
    ("values", "amount"),
    ("x", "units"),
    ("y", "amount"),
    ("size", "margin"),
    ("columns", "amount"),
];

fn table() -> Table {
    let mut builder = TableBuilder::new(FIELDS.iter().map(|f| f.0));
    (0..ROWS).for_each(|i| builder.push_row(FIELDS.iter().map(|f| (f.1)(i))));
    builder.finish()
}

fn folder() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sera-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    dir
}

fn parsing(c: &mut Criterion) {
    let data = table();
    let dir = folder();
    let mut group = c.benchmark_group("parse");
    for sink in sink::all() {
        if source::for_extension(sink.extension()).is_none() {
            continue;
        }
        let path = dir.join(format!("data.{}", sink.extension()));
        std::fs::write(&path, sink.bytes(&data).expect("the sink writes")).expect("a data file");
        group.bench_function(sink.extension(), |b| {
            b.iter(|| source::open(black_box(&path)).expect("the source reads"))
        });
    }
    group.finish();
    let _ = std::fs::remove_dir_all(dir);
}

fn kernels(c: &mut Criterion) {
    let data = table();
    let values = data
        .column("amount")
        .and_then(|column| column.numbers())
        .expect("a numeric column");
    let mut group = c.benchmark_group("kernel");
    for k in kernel::all().filter(|k| k.available()) {
        group.bench_function(BenchmarkId::new("sum", k.name()), |b| {
            b.iter(|| k.sum(black_box(values)))
        });
        group.bench_function(BenchmarkId::new("min_max", k.name()), |b| {
            b.iter(|| k.min_max(black_box(values)))
        });
        let (min, max) = k.min_max(values);
        let scale = BINS as f64 / (max - min).max(f64::MIN_POSITIVE);
        group.bench_function(BenchmarkId::new("histogram", k.name()), |b| {
            b.iter(|| {
                let mut counts = [0u32; BINS];
                k.bin(black_box(values), min, scale, &mut counts);
                counts
            })
        });
    }
    group.finish();
}

fn request<'a>(data: &'a Table, aggregate: &'a str) -> Request<'a> {
    Request {
        table: data,
        bindings: BINDINGS.to_vec(),
        aggregate,
        budget: 0,
        detail: Default::default(),
        calendar: Default::default(),
        quick: Default::default(),
    }
}

fn binding(c: &mut Criterion) {
    let data = table();
    let mut group = c.benchmark_group("bind");
    for shaper in shape::all() {
        if shaper.shape(&request(&data, "sum")).is_err() {
            continue;
        }
        group.bench_function(shaper.id(), |b| {
            b.iter(|| shaper.shape(black_box(&request(&data, "sum"))))
        });
    }
    group.finish();
}

fn aggregation(c: &mut Criterion) {
    let data = table();
    let mut group = c.benchmark_group("aggregate");
    for aggregate in inventory::iter::<Aggregate> {
        group.bench_function(aggregate.id(), |b| {
            b.iter(|| shape::shape("category", black_box(&request(&data, aggregate.id()))))
        });
    }
    group.bench_function("profile", |b| b.iter(|| profile(black_box(&data)).len()));
    group.finish();
}

fn condition(operator: &str, column: &str, value: String) -> Process {
    Process {
        action: "keep_where".into(),
        enabled: true,
        column: column.into(),
        operator: operator.into(),
        value,
        ..Default::default()
    }
}

fn processing(c: &mut Criterion) {
    let data = table();
    let mut group = c.benchmark_group("process");
    let conditions = process::actions().filter(|a| a.form() == Form::Condition);
    for action in conditions {
        for operator in process::operators() {
            let mut picked = FIELDS.iter().map(|field| {
                let mut step = condition(operator.id(), field.0, (field.1)(ROWS / 2));
                step.action = action.id().into();
                step
            });
            let Some(step) = picked.find(|step| {
                process::apply(&data, std::slice::from_ref(step))
                    .faults
                    .is_empty()
            }) else {
                continue;
            };
            group.bench_function(BenchmarkId::new(action.id(), operator.id()), |b| {
                b.iter(|| process::apply(black_box(&data), std::slice::from_ref(&step)))
            });
        }
    }
    for field in FIELDS {
        let step = Process {
            action: "sort_rows".into(),
            enabled: true,
            column: field.0.into(),
            value: "desc".into(),
            ..Default::default()
        };
        group.bench_function(BenchmarkId::new("sort_rows", field.0), |b| {
            b.iter(|| process::apply(black_box(&data), std::slice::from_ref(&step)))
        });
    }
    group.finish();
}

fn insights(c: &mut Criterion) {
    let data = table();
    let mut group = c.benchmark_group("insight");
    for detector in insight::all() {
        group.bench_function(detector.id(), |b| {
            b.iter(|| {
                detector
                    .detect(black_box(&insight::Frame::new(&data)))
                    .len()
            })
        });
    }
    group.bench_function("all", |b| {
        b.iter(|| insight::insights(black_box(&data)).len())
    });
    group.finish();
}

fn calculating(c: &mut Criterion) {
    let data = table();
    let mut group = c.benchmark_group("calculate");
    for calculation in Calculation::all() {
        let step = Process {
            action: "calculate".into(),
            enabled: true,
            column: "amount".into(),
            operator: calculation.id().into(),
            value: "7".into(),
            targets: vec!["day".into(), "region".into()],
            ..Default::default()
        };
        group.bench_function(BenchmarkId::new("rows", calculation.id()), |b| {
            b.iter(|| process::apply(black_box(&data), std::slice::from_ref(&step)))
        });
        let monthly = Request {
            bindings: vec![("x", "day"), ("y", "amount")],
            calendar: Calendar {
                grain: "month",
                ..Default::default()
            },
            quick: Quick {
                id: calculation.id(),
                span: 3,
            },
            ..request(&data, "sum")
        };
        group.bench_function(BenchmarkId::new("series", calculation.id()), |b| {
            b.iter(|| shape::shape("series", black_box(&monthly)))
        });
    }
    group.finish();
}

const FORMULAS: &[(&str, &str)] = &[
    ("arithmetic", "amount * units - margin"),
    ("branch", "if(amount > 1000, \"large\", region)"),
    ("dates", "year(day) * 100 + month(day)"),
    ("text", "upper(left(region, 3)) & \"-\" & channel"),
];

fn formulating(c: &mut Criterion) {
    let data = table();
    let mut group = c.benchmark_group("formula");
    for (id, text) in FORMULAS {
        let step = Process {
            action: "formula".into(),
            enabled: true,
            column: "derived".into(),
            value: (*text).into(),
            ..Default::default()
        };
        group.bench_function(*id, |b| {
            b.iter(|| process::apply(black_box(&data), std::slice::from_ref(&step)))
        });
    }
    group.finish();
}

fn field(column: &str, grain: &str) -> pivot::Field {
    pivot::Field {
        column: column.into(),
        grain: grain.into(),
    }
}

fn pivoting(c: &mut Criterion) {
    let data = table();
    let mut group = c.benchmark_group("pivot");

    let sums = pivot::Spec {
        rows: vec![
            field("region", ""),
            field("channel", ""),
            field("units", ""),
        ],
        columns: vec![field("day", "month")],
        values: vec![pivot::Value {
            column: "amount".into(),
            aggregate: "sum".into(),
            show: String::new(),
        }],
        ..pivot::Spec::default()
    };

    let medians = pivot::Spec {
        values: vec![pivot::Value {
            column: "amount".into(),
            aggregate: "median".into(),
            show: "total".into(),
        }],
        ..sums.clone()
    };

    for (id, spec) in [("sum", &sums), ("median", &medians)] {
        group.bench_function(id, |b| b.iter(|| pivot::compute(black_box(&data), spec)));
    }

    group.finish();
}

fn settings() -> Criterion {
    Criterion::default()
        .sample_size(20)
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(2))
        .noise_threshold(0.05)
        .configure_from_args()
}

criterion_group! {
    name = engine;
    config = settings();
    targets =
        parsing,
        kernels,
        binding,
        aggregation,
        processing,
        insights,
        calculating,
        pivoting,
        formulating
}
criterion_main!(engine);
