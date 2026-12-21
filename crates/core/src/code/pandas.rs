use super::{Dialect, Grammar, Reader};

static PANDAS: Grammar = Grammar {
    import: "import pandas as pd",
    readers: &[
        Reader("csv", "", "pd.read_csv({path})"),
        Reader("text", "", r#"pd.read_csv({path}, sep=None, engine="python")"#),
        Reader("tsv", "", r#"pd.read_csv({path}, sep="\t")"#),
        Reader("semicolon", "", r#"pd.read_csv({path}, sep=";")"#),
        Reader("pipe", "", r#"pd.read_csv({path}, sep="|")"#),
        Reader("json", "", "pd.read_json({path})"),
        Reader("ndjson", "", "pd.read_json({path}, lines=True)"),
        Reader("parquet", "", "pd.read_parquet({path})"),
        Reader("arrow", "", "pd.read_feather({path})"),
        Reader("arrows", "import pyarrow as pa", "pa.ipc.open_stream({path}).read_pandas()"),
        Reader("excel", "", "pd.read_excel({path}, sheet_name={sheet})"),
        Reader("sqlite", "import sqlite3", "pd.read_sql({query}, sqlite3.connect({path}))"),
    ],
    fallback: "pd.read_csv({path})",
    first: "0",
    describe: "print(df[{name}].describe())",
    outliers: "outliers = df[(df[{name}] < {low}) | (df[{name}] > {high})]\nprint(len(outliers), \"outliers\")",
    histogram: "sp.histogram({name}, values=df[{name}].dropna().tolist()).save(\"chart.html\")",
    counts: "counts = df[{name}].value_counts().head(30)\nsp.bar({name}, labels=counts.index.astype(str).tolist(), values=counts.tolist()).save(\"chart.html\")",
};

inventory::submit! { Dialect("pandas", "pandas", &PANDAS) }
