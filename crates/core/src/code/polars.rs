use super::{Dialect, Grammar, Reader};

static POLARS: Grammar = Grammar {
    import: "import polars as pl",
    readers: &[
        Reader("csv", "", "pl.read_csv({path})"),
        Reader("text", "", "pl.read_csv({path})"),
        Reader("tsv", "", r#"pl.read_csv({path}, separator="\t")"#),
        Reader("semicolon", "", r#"pl.read_csv({path}, separator=";")"#),
        Reader("pipe", "", r#"pl.read_csv({path}, separator="|")"#),
        Reader("json", "", "pl.read_json({path})"),
        Reader("ndjson", "", "pl.read_ndjson({path})"),
        Reader("parquet", "", "pl.read_parquet({path})"),
        Reader("arrow", "", "pl.read_ipc({path})"),
        Reader("arrows", "", "pl.read_ipc_stream({path})"),
        Reader("excel", "", "pl.read_excel({path}, sheet_name={sheet})"),
        Reader("sqlite", "import sqlite3", "pl.read_database({query}, sqlite3.connect({path}))"),
    ],
    fallback: "pl.read_csv({path})",
    first: "None",
    describe: "print(df[{name}].describe())",
    outliers: "outliers = df.filter((pl.col({name}) < {low}) | (pl.col({name}) > {high}))\nprint(outliers.height, \"outliers\")",
    histogram: "sp.histogram({name}, values=df[{name}].drop_nulls().to_list()).save(\"chart.html\")",
    counts: "counts = df[{name}].cast(pl.Utf8).value_counts(sort=True).head(30)\nsp.bar({name}, labels=counts[{name}].to_list(), values=counts[\"count\"].to_list()).save(\"chart.html\")",
};

inventory::submit! { Dialect("polars", "Polars", &POLARS) }
