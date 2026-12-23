use super::{fill, literal, number, Grammar};
use crate::{
    process::{self, Process, Window},
    store::{Cell, Kind, Table},
};

pub struct Test(pub &'static str, pub &'static str);

pub struct Cast(pub &'static str, pub &'static str);

const SEARCHES: &[&str] = &["contains", "starts"];

fn amount(text: &str) -> Option<f64> {
    match Cell::parse(text.trim()) {
        Cell::Number(n) => Some(n),
        _ => None,
    }
}

fn items(value: &str) -> Vec<&str> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect()
}

fn list(entries: impl Iterator<Item = String>) -> String {
    format!("[{}]", entries.collect::<Vec<_>>().join(", "))
}

fn bounds(value: &str) -> (String, String) {
    let day = |moment: f64| {
        let (y, m, d) = crate::store::date::civil_from_days((moment / 86_400_000.0).floor() as i64);
        format!("{y}, {m}, {d}")
    };
    Window::parse(value, process::today())
        .map(|window| (day(window.0), day(window.1)))
        .unwrap_or_default()
}

fn truth(flag: bool) -> &'static str {
    match flag {
        true => "True",
        false => "False",
    }
}

fn folded(text: &str) -> String {
    literal(&text.trim().to_lowercase())
}

impl Grammar {
    fn test(&self, table: &Table, process: &Process) -> Option<String> {
        let template = self.tests.iter().find(|t| t.0 == process.operator)?.1;
        let name = literal(&process.column);
        let raw = fill(self.numeric, &[("name", &name)]);
        let parts = items(&process.value);
        let numeric = table.kind(&process.column) == Some(Kind::Numeric)
            && !SEARCHES.contains(&process.operator.as_str())
            && match process.operator.as_str() {
                "in" => !parts.is_empty() && parts.iter().all(|item| amount(item).is_some()),
                _ => amount(&process.value).is_some(),
            };
        let (column, value, entries) = match numeric {
            true => (
                raw.clone(),
                amount(&process.value).map(number).unwrap_or_default(),
                list(parts.iter().filter_map(|item| amount(item)).map(number)),
            ),
            false => (
                fill(self.text, &[("name", &name)]),
                folded(&process.value),
                list(parts.iter().map(|item| folded(item))),
            ),
        };
        let (start, end) = bounds(&process.value);
        Some(fill(
            template,
            &[
                ("col", &column),
                ("raw", &raw),
                ("value", &value),
                ("list", &entries),
                ("start", &start),
                ("end", &end),
            ],
        ))
    }

    pub(super) fn row(&self, table: &Table, process: &Process) -> Option<String> {
        let rows = || list(process.rows.iter().map(usize::to_string));
        match process.action.as_str() {
            "keep_where" => self
                .test(table, process)
                .map(|test| fill(self.keep, &[("test", &test)])),
            "drop_where" => self
                .test(table, process)
                .map(|test| fill(self.drop, &[("test", &test)])),
            "hide_rows" => Some(fill(self.hide_rows, &[("rows", &rows())])),
            "show_rows" => Some(fill(self.show_rows, &[("rows", &rows())])),
            _ => None,
        }
    }

    fn order(&self, table: &Table, processes: &[&Process]) -> Option<String> {
        let mut keys: Vec<(&str, bool)> = Vec::new();
        processes
            .iter()
            .filter(|p| p.action == "sort_rows" && table.kind(&p.column).is_some())
            .for_each(|p| {
                keys.retain(|(name, _)| *name != p.column);
                keys.push((&p.column, p.value == "desc"));
            });
        let text = |name: &str| table.kind(name) == Some(Kind::Categorical);
        let expressions = keys.iter().map(|(name, _)| {
            let template = match text(name) {
                true => self.text_key,
                false => self.key,
            };
            fill(template, &[("name", &literal(name))])
        });
        let flags = keys
            .iter()
            .map(|(_, descending)| truth(*descending != self.ascending).to_owned());
        let fold = match keys.iter().any(|(name, _)| text(name)) {
            true => self.fold,
            false => "",
        };
        (!keys.is_empty()).then(|| {
            fill(
                self.sort,
                &[
                    ("keys", &list(expressions)),
                    ("flags", &list(flags)),
                    ("fold", fold),
                ],
            )
        })
    }

    fn casts(&self, processes: &[&Process]) -> Vec<String> {
        let mut kinds: Vec<(&str, &str)> = Vec::new();
        processes
            .iter()
            .filter(|p| p.action == "set_kind")
            .for_each(|p| {
                kinds.retain(|(name, _)| *name != p.column);
                kinds.push((&p.column, &p.value));
            });
        kinds
            .into_iter()
            .filter_map(|(name, kind)| {
                let cast = self.casts.iter().find(|cast| cast.0 == kind)?;
                Some(fill(cast.1, &[("name", &literal(name))]))
            })
            .collect()
    }

    fn columns(&self, table: &Table, processes: &[&Process]) -> Option<String> {
        let names = table.names();
        let mut kept = vec![true; names.len()];
        processes.iter().for_each(|p| {
            let named = |i: usize| p.targets.contains(&names[i]);
            match p.action.as_str() {
                "hide_columns" => (0..names.len())
                    .filter(|&i| named(i))
                    .for_each(|i| kept[i] = false),
                "show_columns" => (0..names.len())
                    .filter(|&i| named(i))
                    .for_each(|i| kept[i] = true),
                "only_columns" => (0..names.len()).for_each(|i| kept[i] = named(i)),
                _ => {}
            }
        });
        let picked = names
            .iter()
            .zip(&kept)
            .filter(|(_, kept)| **kept)
            .map(|(name, _)| literal(name));
        (!kept.iter().all(|k| *k)).then(|| fill(self.select, &[("names", &list(picked))]))
    }

    pub fn processes(&self, table: &Table, processes: &[Process]) -> Vec<String> {
        let enabled: Vec<&Process> = processes.iter().filter(|p| p.enabled).collect();
        let rows: Vec<String> = enabled.iter().filter_map(|p| self.row(table, p)).collect();
        let filtered = (!rows.is_empty()).then(|| {
            [
                vec![self.start.to_owned()],
                rows,
                vec![self.filter.to_owned()],
            ]
            .concat()
        });
        filtered
            .into_iter()
            .flatten()
            .chain(self.order(table, &enabled))
            .chain(self.casts(&enabled))
            .chain(self.columns(table, &enabled))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{code::find, store::TableBuilder};

    fn table() -> Table {
        let mut builder = TableBuilder::new(["region", "sales", "day"]);
        builder.push_row(["North", "3", "2024-01-02"]);
        builder.push_row(["South", "", "2024-01-03"]);
        builder.finish()
    }

    fn step(action: &str, column: &str, operator: &str, value: &str) -> Process {
        Process {
            action: action.into(),
            enabled: true,
            column: column.into(),
            operator: operator.into(),
            value: value.into(),
            ..Process::default()
        }
    }

    fn lines(dialect: &str, processes: &[Process]) -> Vec<String> {
        find(dialect)
            .unwrap()
            .grammar()
            .processes(&table(), processes)
    }

    #[test]
    fn writes_nothing_for_an_untouched_table() {
        assert!(lines("pandas", &[]).is_empty());
        let mut off = step("keep_where", "sales", "gt", "2");
        off.enabled = false;
        assert!(lines("polars", &[off]).is_empty());
    }

    #[test]
    fn translates_conditions_with_the_app_rules() {
        let pandas = lines(
            "pandas",
            &[
                step("keep_where", "sales", "gt", "2"),
                step("drop_where", "region", "eq", " North "),
                step("keep_where", "region", "in", "north, south"),
                step("keep_where", "sales", "in", "1, 3"),
                step("drop_where", "sales", "empty", ""),
                step("keep_where", "region", "contains", "TH"),
            ],
        );
        assert_eq!(pandas[0], "keep = pd.Series(True, index=df.index)");
        assert_eq!(pandas[1], r#"keep &= (df["sales"] > 2.0).fillna(False)"#);
        assert_eq!(
            pandas[2],
            r#"keep &= ~((df["region"].astype("string").str.lower() == "north").fillna(False))"#
        );
        assert!(pandas[3].contains(r#".isin(["north", "south"])"#));
        assert!(pandas[4].contains(r#"df["sales"].isin([1.0, 3.0])"#));
        assert_eq!(pandas[5], r#"keep &= ~(df["sales"].isna())"#);
        assert!(pandas[6].contains(r#".str.contains("th", regex=False)"#));
        assert_eq!(pandas.last().unwrap(), "df = df[keep]");
        let polars = lines("polars", &[step("keep_where", "sales", "ne", "3")]);
        assert_eq!(polars[0], "keep = pl.lit(True)");
        assert_eq!(
            polars[1],
            r#"keep = keep & (pl.col("sales") != 3.0).fill_null(True)"#
        );
        assert_eq!(polars[2], "df = df.filter(keep)");
        let recent = step("keep_where", "sales", "period", "last_days 7");
        let pandas = lines("pandas", std::slice::from_ref(&recent));
        assert!(pandas[1].starts_with(r#"keep &= (df["sales"] >= pd.Timestamp("#));
        assert!(lines("polars", &[recent])[1].contains("closed=\"left\""));
    }

    #[test]
    fn translates_rows_sorts_casts_and_columns() {
        let mut hide = step("hide_rows", "", "", "");
        hide.rows = vec![0, 4];
        let mut only = step("only_columns", "", "", "");
        only.targets = vec!["sales".into(), "region".into()];
        let processes = [
            hide,
            step("sort_rows", "region", "", "asc"),
            step("sort_rows", "sales", "", "desc"),
            step("sort_rows", "region", "", "desc"),
            step("set_kind", "sales", "", "categorical"),
            only,
        ];
        let pandas = lines("pandas", &processes);
        assert_eq!(pandas[1], "keep &= ~df.index.isin([0, 4])");
        assert_eq!(
            pandas[3],
            r#"df = df.sort_values(["sales", "region"], ascending=[False, False], na_position="last", key=lambda s: s.str.lower() if s.dtype == object else s)"#
        );
        assert_eq!(pandas[4], r#"df["sales"] = df["sales"].astype("string")"#);
        assert_eq!(pandas[5], r#"df = df[["region", "sales"]]"#);
        let polars = lines("polars", &processes);
        assert_eq!(
            polars[1],
            "keep = keep & ~pl.int_range(pl.len()).is_in([0, 4])"
        );
        assert_eq!(
            polars[3],
            r#"df = df.sort([pl.col("sales"), pl.col("region").cast(pl.Utf8).str.to_lowercase()], descending=[True, True], nulls_last=True)"#
        );
        assert_eq!(polars[5], r#"df = df.select(["region", "sales"])"#);
    }
}
