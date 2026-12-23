#[derive(Debug)]
pub struct Kind(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub &'static [&'static str],
    pub &'static [&'static str],
    pub u32,
);

inventory::collect!(Kind);

pub static GENERIC: Kind = Kind("call", "Call", "pointer", &[], &[], u32::MAX);

const ROLE: char = '@';
const ANY: char = '*';

impl Kind {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn label(&self) -> &'static str {
        self.1
    }

    pub fn icon(&self) -> &'static str {
        self.2
    }

    pub fn expects(&self, probe: &str) -> bool {
        self.4.contains(&probe)
    }

    fn plays(&self, role: &str) -> bool {
        self.3
            .iter()
            .any(|pattern| pattern.strip_prefix(ROLE) == Some(role))
    }

    fn names(&self, name: &str) -> bool {
        self.3
            .iter()
            .any(|pattern| match pattern.strip_suffix(ANY) {
                Some(prefix) => name.starts_with(prefix) && name.len() > prefix.len(),
                None => !pattern.starts_with(ROLE) && *pattern == name,
            })
    }
}

pub fn all() -> Vec<&'static Kind> {
    let mut found: Vec<&'static Kind> = inventory::iter::<Kind>
        .into_iter()
        .chain(std::iter::once(&GENERIC))
        .collect();
    found.sort_by_key(|kind| kind.5);
    found
}

pub fn classify(role: &str, name: &str) -> &'static Kind {
    let kinds = all();
    kinds
        .iter()
        .find(|kind| kind.plays(role))
        .or_else(|| kinds.iter().find(|kind| kind.names(name)))
        .copied()
        .unwrap_or(&GENERIC)
}

const SHAPE: &[&str] = &["rows", "columns", "types", "duplicates"];
const COLUMNS: &[&str] = &["columns"];
const TYPES: &[&str] = &["columns", "types"];
const ROWS: &[&str] = &["rows"];

inventory::submit! { Kind("source", "Input", "upload", &["@source"], &[], 1) }
inventory::submit! { Kind("function", "Function", "code", &["@function"], &[], 2) }
inventory::submit! { Kind("statement", "Statement", "note", &["@statement"], &[], 3) }
inventory::submit! { Kind("filter", "Filter", "filter", &["@filter", "query", "filter", "where", "mask", "dropna", "drop_nulls", "drop_nans", "drop_duplicates", "unique", "distinct"], &[], 10) }
inventory::submit! { Kind("select", "Select", "table", &["@column", "@item", "select", "loc", "get", "drop", "pop", "exclude", "get_column", "to_series", "xs"], COLUMNS, 11) }
inventory::submit! { Kind("derive", "Derive", "plus", &["@store", "assign", "with_columns", "with_column", "insert", "apply", "map", "transform", "eval", "pipe", "cumsum", "cumprod", "diff", "shift", "pct_change", "map_elements", "applymap", "map_rows"], COLUMNS, 12) }
inventory::submit! { Kind("compute", "Compute", "pulse", &["@operator", "isin", "isna", "isnull", "notna", "notnull", "is_null", "is_not_null", "is_in", "between", "abs", "log", "log1p", "exp", "sqrt", "power"], TYPES, 13) }
inventory::submit! { Kind("cast", "Convert", "swap", &["astype", "cast", "to_datetime", "to_numeric", "to_timedelta", "convert_dtypes", "infer_objects", "to_frame", "to_numpy", "to_list", "to_pandas", "from_pandas", "from_arrow", "to_arrow", "to_dict", "lazy", "collect", "copy", "clone"], TYPES, 14) }
inventory::submit! { Kind("load", "Load", "folder", &["read_*", "scan_*", "load", "load_*", "from_*", "DataFrame", "Series", "LazyFrame", "array"], SHAPE, 15) }
inventory::submit! { Kind("save", "Save", "download", &["to_csv", "to_parquet", "to_excel", "to_json", "to_sql", "to_feather", "to_pickle", "to_html", "write_*", "sink_*", "save", "savefig", "dump"], SHAPE, 16) }
inventory::submit! { Kind("sample", "Sample", "eye-off", &["head", "tail", "sample", "nlargest", "nsmallest", "limit", "slice", "take", "iloc"], ROWS, 17) }
inventory::submit! { Kind("clean", "Clean", "check", &["fillna", "fill_null", "fill_nan", "replace", "interpolate", "clip", "ffill", "bfill", "forward_fill", "backward_fill", "round", "strip", "lower", "upper", "strip_chars", "to_lowercase", "to_uppercase"], &[], 18) }
inventory::submit! { Kind("combine", "Combine", "link", &["merge", "join", "concat", "append", "combine_first", "update", "hstack", "vstack", "merge_asof", "join_asof", "union"], COLUMNS, 19) }
inventory::submit! { Kind("group", "Group", "grid", &["groupby", "group_by", "rolling", "resample", "expanding", "ewm", "group_by_dynamic", "over"], SHAPE, 20) }
inventory::submit! { Kind("aggregate", "Aggregate", "pie", &["agg", "aggregate", "sum", "mean", "median", "min", "max", "count", "size", "std", "var", "nunique", "n_unique", "describe", "value_counts", "quantile", "prod", "mode", "first", "last", "corr", "cov"], SHAPE, 21) }
inventory::submit! { Kind("reshape", "Reshape", "swap", &["pivot", "pivot_table", "melt", "unpivot", "stack", "unstack", "explode", "transpose", "reset_index", "set_index", "wide_to_long", "crosstab", "get_dummies", "to_dummies"], SHAPE, 22) }
inventory::submit! { Kind("sort", "Sort", "arrow-down", &["sort_values", "sort_index", "sort", "sort_by", "argsort", "rank"], &[], 23) }
inventory::submit! { Kind("rename", "Rename", "note", &["rename", "set_axis", "add_prefix", "add_suffix", "rename_axis", "alias"], COLUMNS, 24) }
inventory::submit! { Kind("chart", "Chart", "chart", &["show", "plot", "figure", "bar", "line", "scatter", "hist", "heatmap", "box", "area"], SHAPE, 25) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_win_over_names_and_unknown_calls_stay_generic() {
        assert_eq!(classify("function", "merge").id(), "function");
        assert_eq!(classify("call", "merge").id(), "combine");
        assert_eq!(classify("call", "read_parquet").id(), "load");
        assert_eq!(classify("call", "read_").id(), "call");
        assert_eq!(classify("call", "from_pandas").id(), "cast");
        assert_eq!(classify("operator", "truediv").id(), "compute");
        assert_eq!(classify("filter", "[]").id(), "filter");
        assert_eq!(classify("call", "my_own_step").id(), "call");
        assert!(classify("column", "[]").expects("columns"));
        let ids: Vec<_> = all().iter().map(|kind| kind.id()).collect();
        assert_eq!(ids.last(), Some(&"call"));
        assert_eq!(
            ids.len(),
            ids.iter().collect::<std::collections::HashSet<_>>().len()
        );
    }
}
