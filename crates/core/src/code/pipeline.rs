use super::{fill, literal, number, Grammar};
use crate::{
    clean,
    formula::Formula,
    process::{self, Process, Window},
    store::{Cell, Kind, Table},
};

pub struct Test(pub &'static str, pub &'static str);

pub struct Cast(pub &'static str, pub &'static str);

const SEARCHES: &[&str] = &["contains", "starts"];

const SAMPLE: usize = 1000;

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

    fn calculation(&self, process: &Process) -> Option<String> {
        let template = self
            .calculations
            .iter()
            .find(|t| t.0 == process.operator)?
            .1;
        let order = process::calculation_order(process);
        let partition = process::calculation_partition(process);
        let frame = match order {
            "" => self.unordered.to_owned(),
            name => fill(self.ordered, &[("order", &literal(name))]),
        };
        let by = match partition.is_empty() {
            true => self.everyone.to_owned(),
            false => list(partition.iter().map(|name| literal(name))),
        };
        let cols: String = partition
            .iter()
            .map(|name| format!("{}, ", literal(name)))
            .collect();
        let keys = list(
            partition
                .iter()
                .map(String::as_str)
                .chain([order])
                .map(literal),
        );
        let span = process::calculated_span(process).unwrap_or(1).to_string();
        Some(fill(
            template,
            &[
                ("frame", &frame),
                ("by", &by),
                ("cols", &cols),
                ("keys", &keys),
                ("order", &literal(order)),
                ("col", &literal(&process.column)),
                ("n", &span),
                ("name", &literal(&process::calculated(process))),
            ],
        ))
    }

    fn formula(&self, name: &str, text: &str) -> Option<String> {
        let name = name.trim();
        let formula = Formula::parse(text).ok()?;
        let template = self.phrase("derive")?;
        (!name.is_empty()).then(|| {
            fill(
                template,
                &[
                    ("name", &literal(name)),
                    ("expr", &formula.code(self.language)),
                ],
            )
        })
    }

    fn derived(&self, process: &Process) -> Vec<String> {
        if process.action == process::FORMULA {
            return self
                .formula(&process.column, &process.value)
                .into_iter()
                .collect();
        }
        let Some(cleaner) = clean::find(&process.operator) else {
            return Vec::new();
        };
        let Ok(step) = clean::Step::read(&process.column, &process.value, &process.targets) else {
            return Vec::new();
        };
        match cleaner.expressions(&step) {
            Some(Ok(pairs)) => pairs
                .iter()
                .filter_map(|(name, text)| self.formula(name, text))
                .collect(),
            Some(Err(_)) => Vec::new(),
            None => cleaner.lines(&step, self.language).unwrap_or_default(),
        }
    }

    fn formulas(&self, processes: &[&Process]) -> Vec<String> {
        let lines: Vec<String> = processes
            .iter()
            .filter(|p| process::derives(p))
            .flat_map(|p| self.derived(p))
            .collect();
        let imports: Vec<String> = self
            .requires
            .iter()
            .filter(|need| lines.iter().any(|line| line.contains(need.0)))
            .map(|need| need.1.to_owned())
            .collect();
        [imports, lines].concat()
    }

    pub fn processes(&self, table: &Table, processes: &[Process]) -> Vec<String> {
        let enabled: Vec<&Process> = processes.iter().filter(|p| p.enabled).collect();
        let typed = enabled
            .iter()
            .any(|p| process::derives(p))
            .then(|| {
                let (rows, width) = table.shape();
                let sample: Vec<u32> = (0..rows.min(SAMPLE) as u32).collect();
                let every: Vec<usize> = (0..width).collect();
                process::derive(&table.select(Some(&sample), &every), processes).table
            })
            .flatten();
        let table = typed.as_ref().unwrap_or(table);
        let rows: Vec<String> = enabled.iter().filter_map(|p| self.row(table, p)).collect();
        let filtered = (!rows.is_empty()).then(|| {
            [
                vec![self.start.to_owned()],
                rows,
                vec![self.filter.to_owned()],
            ]
            .concat()
        });
        self.formulas(&enabled)
            .into_iter()
            .chain(filtered.into_iter().flatten())
            .chain(
                enabled
                    .iter()
                    .filter(|p| p.action == "calculate")
                    .filter_map(|p| self.calculation(p)),
            )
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
    fn translates_formula_columns_before_the_filters() {
        let steps = [
            step("keep_where", "double", "gt", "4"),
            step("formula", "double", "", "sales * 2"),
            step("formula", "band", "", "if(sales > 2, \"high\", \"low\")"),
            step("formula", "", "", "sales"),
            step("formula", "broken", "", "sales +"),
        ];
        assert_eq!(
            lines("pandas", &steps)[..5],
            [
                "import numpy as np",
                r#"df["double"] = (df["sales"] * 2)"#,
                r#"df["band"] = np.where((df["sales"] > 2), "high", "low")"#,
                "keep = pd.Series(True, index=df.index)",
                r#"keep &= (df["double"] > 4.0).fillna(False)"#,
            ]
        );
        assert_eq!(
            lines("polars", &steps)[..2],
            [
                r#"df = df.with_columns((pl.col("sales") * 2).alias("double"))"#,
                r#"df = df.with_columns(pl.when((pl.col("sales") > 2)).then(pl.lit("high")).otherwise(pl.lit("low")).alias("band"))"#,
            ]
        );
    }

    #[test]
    fn translates_cleaning_steps_in_their_order() {
        let clean = |operator: &str, column: &str, options: &str, targets: &[&str]| Process {
            targets: targets.iter().map(|t| t.to_string()).collect(),
            ..step("clean", column, operator, options)
        };
        let steps = [
            clean("parse_numbers", "sales", r#"{"locale":"fr"}"#, &[]),
            clean("fill_down", "region", "", &[]),
            clean(
                "cap_outliers",
                "sales",
                r#"{"method":"percentile","low":5,"high":95}"#,
                &[],
            ),
            clean("unpivot", "", "", &["sales"]),
        ];
        let pandas = lines("pandas", &steps);
        assert!(pandas[0].contains("def parse_number(value, locale=\"auto\"):"));
        assert_eq!(
            pandas[1..],
            [
                r#"df["sales"] = df["sales"].map(lambda v: parse_number(v, "fr"))"#,
                r#"df["region"] = df["region"].ffill()"#,
                r#"low, high = df["sales"].quantile([0.05, 0.95])"#,
                r#"df["sales"] = df["sales"].clip(low, high)"#,
                concat!(
                    r#"df = df.melt(id_vars=[c for c in df.columns if c not in ["sales"]], "#,
                    r#"value_vars=["sales"], var_name="variable", value_name="value")"#,
                ),
            ]
        );
        let polars = lines("polars", &steps);
        assert_eq!(
            polars[2],
            r#"df = df.with_columns(pl.col("region").fill_null(strategy="forward"))"#
        );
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
    fn translates_calculated_columns() {
        let mut rolling = step("calculate", "sales", "rolling_mean", "7");
        rolling.targets = vec!["day".into(), "region".into()];
        let pandas = lines("pandas", std::slice::from_ref(&rolling));
        assert_eq!(
            pandas,
            [
                r#"df["sales_rolling_mean_7"] = df.sort_values("day", kind="stable").groupby(["region"])["sales"].transform(lambda s: s.rolling(7).mean())"#
            ]
        );
        let polars = lines("polars", &[rolling]);
        assert_eq!(
            polars,
            [
                r#"df = df.with_columns(pl.col("sales").rolling_mean(7).over(["region"], order_by=pl.col("day")).alias("sales_rolling_mean_7"))"#
            ]
        );
        let total = step("calculate", "sales", "running_total", "");
        assert!(lines("pandas", std::slice::from_ref(&total))[0]
            .contains("df.groupby(lambda _: 0)[\"sales\"]"));
        let mut yoy = step("calculate", "sales", "yoy", "");
        yoy.targets = vec!["day".into()];
        let polars = lines("polars", &[yoy]);
        assert!(polars[0].contains(r#"on=["day"], how="left")"#));
        assert!(polars[0].contains(r#"df.select(pl.col("day").dt.offset_by("1y")"#));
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
