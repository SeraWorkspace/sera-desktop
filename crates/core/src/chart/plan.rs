use serde::Serialize;
use serde_json::{Map, Number, Value};

use crate::shape::{Series, Shaped};
use crate::store::Kind;

use super::{Form, Param, Purpose};

pub const COLUMNS: &str = "columns";
pub const SEPARATOR: char = '#';

pub struct Input(
    pub &'static [Purpose],
    pub &'static [Form],
    pub &'static str,
    pub &'static [Kind],
    pub &'static [Purpose],
);

#[derive(Clone, Copy)]
pub enum Target {
    Bound(&'static str),
    Purpose(Purpose),
}

#[derive(Clone, Copy)]
pub struct Output(pub &'static str, pub Target);

pub struct Shaping(
    pub &'static str,
    pub u8,
    pub &'static [Input],
    pub &'static [Input],
    pub &'static [Output],
);

inventory::collect!(Shaping);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plan {
    pub shaper: &'static str,
    pub bindings: Vec<(String, String)>,
    pub outputs: Vec<(String, String)>,
}

pub struct Bound<'a> {
    pub key: &'a str,
    pub param: &'a Param,
    pub column: &'a str,
    pub kind: Kind,
}

pub fn base(key: &str) -> &str {
    key.split(SEPARATOR).next().unwrap_or(key)
}

fn order(key: &str) -> usize {
    key.split(SEPARATOR)
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or_default()
}

impl Input {
    fn fits(&self, bound: &Bound<'_>) -> bool {
        self.0.contains(&bound.param.purpose)
            && (self.1.is_empty() || self.1.contains(&bound.param.form))
            && self.3.contains(&bound.kind)
    }

    fn usable(&self, params: &[Param]) -> bool {
        self.4
            .iter()
            .all(|needed| params.iter().any(|p| p.purpose == *needed))
    }
}

impl Shaping {
    fn assign(&self, params: &[Param], bound: &[Bound<'_>]) -> Option<Vec<(&'static str, usize)>> {
        let mut taken: Vec<(&'static str, usize)> = Vec::new();
        for input in self.2 {
            let at = (0..bound.len())
                .find(|at| !taken.iter().any(|(_, t)| t == at) && input.fits(&bound[*at]))?;
            taken.push((input.2, at));
        }
        for (at, item) in bound.iter().enumerate() {
            if taken.iter().any(|(_, t)| *t == at) {
                continue;
            }
            let extra = self.3.iter().find(|input| {
                input.fits(item)
                    && input.usable(params)
                    && !taken.iter().any(|(role, _)| *role == input.2)
            })?;
            taken.push((extra.2, at));
        }
        Some(taken)
    }

    fn plan(&self, params: &[Param], bound: &[Bound<'_>]) -> Option<Plan> {
        let taken = self.assign(params, bound)?;
        let named = |role: &str| {
            taken
                .iter()
                .find(|(r, _)| *r == role)
                .map(|(_, at)| bound[*at].param.name.clone())
        };
        let mapped = self.4.iter().filter_map(|Output(key, target)| {
            let param = match target {
                Target::Bound(role) => named(role),
                Target::Purpose(purpose) => params
                    .iter()
                    .find(|p| p.purpose == *purpose)
                    .map(|p| p.name.clone()),
            }?;
            Some(((*key).to_owned(), param))
        });
        let echoed = taken
            .iter()
            .filter(|(role, _)| !self.4.iter().any(|Output(key, _)| key == role))
            .map(|(role, at)| ((*role).to_owned(), bound[*at].param.name.clone()));
        Some(Plan {
            shaper: self.0,
            bindings: taken
                .iter()
                .map(|(role, at)| ((*role).to_owned(), bound[*at].column.to_owned()))
                .collect(),
            outputs: mapped.chain(echoed).collect(),
        })
    }
}

impl Plan {
    pub fn columns(bound: &[Bound<'_>]) -> Plan {
        Plan {
            shaper: COLUMNS,
            bindings: bound
                .iter()
                .map(|b| (b.key.to_owned(), b.column.to_owned()))
                .collect(),
            outputs: bound
                .iter()
                .map(|b| (b.key.to_owned(), b.key.to_owned()))
                .collect(),
        }
    }

    pub fn choose(params: &[Param], bound: &[Bound<'_>]) -> Plan {
        let complete = params
            .iter()
            .filter(|p| p.required && p.data())
            .all(|p| bound.iter().any(|b| b.param.name == p.name));
        let single = bound.iter().all(|b| {
            bound
                .iter()
                .filter(|o| o.param.name == b.param.name)
                .count()
                == 1
        });
        let mut shapings: Vec<&Shaping> = inventory::iter::<Shaping>.into_iter().collect();
        shapings.sort_by_key(|s| std::cmp::Reverse(s.1));
        shapings
            .into_iter()
            .filter(|_| complete && single && !bound.is_empty())
            .find_map(|shaping| shaping.plan(params, bound))
            .unwrap_or_else(|| Plan::columns(bound))
    }

    pub fn aggregated(&self) -> bool {
        self.shaper == "category" || self.shaper == "series"
    }

    pub fn zoomable(&self) -> bool {
        self.shaper == "series"
    }

    pub fn assemble(&self, shaped: Shaped, params: &[Param]) -> Map<String, Value> {
        let renamed = shaped.into_iter().filter_map(|(key, series)| {
            self.outputs
                .iter()
                .find(|(output, _)| *output == key)
                .map(|(_, param)| (param.clone(), series))
        });
        let mut grouped: Vec<(String, Vec<(usize, Series)>)> = Vec::new();
        renamed.for_each(|(key, series)| {
            let name = base(&key).to_owned();
            match grouped.iter_mut().find(|(n, _)| *n == name) {
                Some((_, parts)) => parts.push((order(&key), series)),
                None => grouped.push((name, vec![(order(&key), series)])),
            }
        });
        grouped
            .into_iter()
            .map(|(name, mut parts)| {
                let form = params
                    .iter()
                    .find(|p| p.name == name)
                    .map_or(Form::Any, |p| p.form);
                parts.sort_by_key(|(at, _)| *at);
                let value = match (form.multiple(), parts.len()) {
                    (true, _) if parts.iter().all(|(_, s)| !matches!(s, Series::Matrix(_))) => {
                        let row = match form {
                            Form::Grid => Form::Texts,
                            _ => Form::Numbers,
                        };
                        Value::Array(parts.into_iter().map(|(_, s)| cast(s, row)).collect())
                    }
                    _ => parts
                        .into_iter()
                        .next()
                        .map_or(Value::Null, |(_, s)| cast(s, form)),
                };
                (name, value)
            })
            .collect()
    }
}

fn number(value: f64) -> Value {
    Number::from_f64(value).map_or(Value::Null, Value::Number)
}

fn text(value: f64) -> Value {
    match value.fract() == 0.0 && value.abs() < 1e15 {
        true => Value::String(format!("{}", value as i64)),
        false => Value::String(value.to_string()),
    }
}

pub fn cast(series: Series, form: Form) -> Value {
    match (series, form) {
        (Series::Numbers(n), Form::Integers) => n
            .into_iter()
            .map(|v| Value::from(v.round() as i64))
            .collect(),
        (Series::Numbers(n), Form::Texts) => n.into_iter().map(text).collect(),
        (Series::Numbers(n), Form::Matrix) => {
            Value::Array(vec![n.into_iter().map(number).collect()])
        }
        (Series::Numbers(n), _) => n.into_iter().map(number).collect(),
        (Series::Labels(l), Form::Numbers | Form::Integers) => l
            .into_iter()
            .map(|v| v.trim().parse::<f64>().map_or(Value::Null, number))
            .collect(),
        (Series::Labels(l), Form::Grid) => {
            Value::Array(vec![l.into_iter().map(Value::String).collect()])
        }
        (Series::Labels(l), _) => l.into_iter().map(Value::String).collect(),
        (Series::Matrix(m), Form::Numbers) => {
            let width = m.iter().map(Vec::len).max().unwrap_or_default();
            (0..width)
                .flat_map(|row| {
                    m.iter()
                        .map(move |column| column.get(row).copied().unwrap_or(0.0))
                })
                .map(number)
                .collect()
        }
        (Series::Matrix(m), _) => m
            .into_iter()
            .map(|row| Value::Array(row.into_iter().map(number).collect()))
            .collect(),
    }
}

const LABELS: &[Kind] = &[Kind::Categorical, Kind::Date, Kind::Numeric];
const TEXT: &[Kind] = &[Kind::Categorical];
const ORDERED: &[Kind] = &[Kind::Date, Kind::Numeric];
const NUMBER: &[Kind] = &[Kind::Numeric];
const COLORS: &[Kind] = &[Kind::Categorical, Kind::Numeric];
const TEXTS: &[Form] = &[Form::Texts];
const NUMBERS: &[Form] = &[Form::Numbers];
const MEASURES: &[Form] = &[Form::Numbers, Form::Matrix];
const GROUPED: &[Purpose] = &[Purpose::Series, Purpose::Names];
const MEASURE: &[Purpose] = &[Purpose::Measure, Purpose::Series];
const PIVOT: &[Output] = &[
    Output("series", Target::Purpose(Purpose::Series)),
    Output("series_names", Target::Purpose(Purpose::Names)),
];

inventory::submit! {
    Shaping(
        "category",
        4,
        &[
            Input(&[Purpose::Category], TEXTS, "labels", LABELS, &[]),
            Input(&[Purpose::Measure], NUMBERS, "values", NUMBER, &[]),
            Input(&[Purpose::Category, Purpose::Axis], TEXTS, "group", TEXT, &[]),
        ],
        &[],
        &[
            Output("labels", Target::Bound("labels")),
            Output("series", Target::Bound("values")),
            Output("series_names", Target::Bound("group")),
        ],
    )
}

inventory::submit! {
    Shaping(
        "series",
        3,
        &[
            Input(&[Purpose::Axis], TEXTS, "x", ORDERED, &[]),
            Input(MEASURE, MEASURES, "y", NUMBER, &[]),
        ],
        &[Input(&[Purpose::Group, Purpose::Names], TEXTS, "group", TEXT, GROUPED)],
        &[
            Output("labels", Target::Bound("x")),
            Output("values", Target::Bound("y")),
            PIVOT[0],
            PIVOT[1],
        ],
    )
}

inventory::submit! {
    Shaping(
        "category",
        2,
        &[
            Input(&[Purpose::Category, Purpose::Axis], TEXTS, "labels", LABELS, &[]),
            Input(MEASURE, MEASURES, "values", NUMBER, &[]),
        ],
        &[Input(&[Purpose::Group, Purpose::Names], TEXTS, "group", TEXT, GROUPED)],
        &[
            Output("labels", Target::Bound("labels")),
            Output("values", Target::Bound("values")),
            PIVOT[0],
            PIVOT[1],
        ],
    )
}

inventory::submit! {
    Shaping(
        "points",
        1,
        &[
            Input(&[Purpose::Axis], NUMBERS, "x", NUMBER, &[]),
            Input(&[Purpose::Measure], NUMBERS, "y", NUMBER, &[]),
        ],
        &[
            Input(&[Purpose::Depth], NUMBERS, "z", NUMBER, &[]),
            Input(&[Purpose::Size], NUMBERS, "size", NUMBER, &[]),
            Input(&[Purpose::Color, Purpose::Group, Purpose::Category], &[], "color", COLORS, &[]),
        ],
        &[
            Output("color_values", Target::Bound("color")),
            Output("categories", Target::Bound("color")),
        ],
    )
}

inventory::submit! {
    Shaping(
        "distribution",
        0,
        &[Input(&[Purpose::Measure], NUMBERS, "values", NUMBER, &[])],
        &[],
        &[],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bound<'a>(param: &'a Param, column: &'a str, kind: Kind) -> Bound<'a> {
        Bound {
            key: &param.name,
            param,
            column,
            kind,
        }
    }

    fn params(list: &[(&str, Form, bool)]) -> Vec<Param> {
        list.iter()
            .map(|(name, form, required)| Param::new(name, *form, *required))
            .collect()
    }

    #[test]
    fn aggregates_categories_and_renames_the_outputs() {
        let line = params(&[
            ("x_labels", Form::Texts, true),
            ("values", Form::Numbers, true),
        ]);
        let category = Plan::choose(
            &line,
            &[
                bound(&line[0], "region", Kind::Categorical),
                bound(&line[1], "sales", Kind::Numeric),
            ],
        );
        assert_eq!(category.shaper, "category");
        assert!(category
            .outputs
            .contains(&("labels".into(), "x_labels".into())));
        let series = Plan::choose(
            &line,
            &[
                bound(&line[0], "day", Kind::Date),
                bound(&line[1], "sales", Kind::Numeric),
            ],
        );
        assert_eq!(series.shaper, "series");
        assert_eq!(series.bindings[0], ("x".into(), "day".into()));
        assert!(series.zoomable() && series.aggregated());
    }

    #[test]
    fn groups_only_when_the_variant_has_series_to_receive_them() {
        let grouped = params(&[
            ("labels", Form::Texts, true),
            ("series", Form::Matrix, true),
            ("series_names", Form::Texts, false),
        ]);
        let plan = Plan::choose(
            &grouped,
            &[
                bound(&grouped[0], "month", Kind::Categorical),
                bound(&grouped[1], "revenue", Kind::Numeric),
                bound(&grouped[2], "region", Kind::Categorical),
            ],
        );
        assert_eq!(plan.shaper, "category");
        assert!(plan.bindings.contains(&("group".into(), "region".into())));
        assert!(plan.outputs.contains(&("series".into(), "series".into())));
        let plain = params(&[
            ("labels", Form::Texts, true),
            ("values", Form::Numbers, true),
            ("group", Form::Texts, false),
        ]);
        let columns = Plan::choose(
            &plain,
            &[
                bound(&plain[0], "month", Kind::Categorical),
                bound(&plain[1], "revenue", Kind::Numeric),
                bound(&plain[2], "region", Kind::Categorical),
            ],
        );
        assert_eq!(columns.shaper, COLUMNS);
    }

    #[test]
    fn crosses_two_categories_into_a_grid() {
        let heat = params(&[
            ("labels", Form::Texts, true),
            ("col_labels", Form::Texts, true),
            ("values", Form::Numbers, true),
        ]);
        let plan = Plan::choose(
            &heat,
            &[
                bound(&heat[0], "day", Kind::Categorical),
                bound(&heat[1], "hour", Kind::Categorical),
                bound(&heat[2], "load", Kind::Numeric),
            ],
        );
        assert_eq!(plan.shaper, "category");
        assert!(plan.bindings.contains(&("group".into(), "hour".into())));
        assert!(plan
            .outputs
            .contains(&("series_names".into(), "col_labels".into())));
        assert!(plan.outputs.contains(&("series".into(), "values".into())));
    }

    #[test]
    fn falls_back_to_columns_and_rebuilds_matrices() {
        let heat = params(&[
            ("labels", Form::Texts, true),
            ("matrix", Form::Matrix, true),
        ]);
        let first = Bound {
            key: "matrix#1",
            ..bound(&heat[1], "b", Kind::Numeric)
        };
        let second = Bound {
            key: "matrix#0",
            ..bound(&heat[1], "a", Kind::Numeric)
        };
        let plan = Plan::choose(
            &heat,
            &[bound(&heat[0], "name", Kind::Categorical), first, second],
        );
        assert_eq!(plan.shaper, COLUMNS);
        let shaped = vec![
            ("labels".into(), Series::Labels(vec!["x".into()])),
            ("matrix#1".into(), Series::Numbers(vec![2.0])),
            ("matrix#0".into(), Series::Numbers(vec![1.0])),
        ];
        let kwargs = plan.assemble(shaped, &heat);
        assert_eq!(
            Value::Object(kwargs),
            json!({ "labels": ["x"], "matrix": [[1.0], [2.0]] })
        );
    }

    #[test]
    fn casts_to_the_form_the_library_expects() {
        assert_eq!(
            cast(Series::Numbers(vec![1.0, 2.6]), Form::Integers),
            json!([1, 3])
        );
        assert_eq!(
            cast(Series::Numbers(vec![2024.0, 1.5]), Form::Texts),
            json!(["2024", "1.5"])
        );
        assert_eq!(
            cast(Series::Labels(vec!["4".into(), "x".into()]), Form::Numbers),
            json!([4.0, null])
        );
        assert_eq!(
            cast(Series::Numbers(vec![1.0]), Form::Matrix),
            json!([[1.0]])
        );
        let columns = Series::Matrix(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        assert_eq!(cast(columns, Form::Numbers), json!([1.0, 3.0, 2.0, 4.0]));
    }

    #[test]
    fn scatters_numeric_pairs_and_samples_lone_measures() {
        let scatter = params(&[
            ("x", Form::Numbers, true),
            ("y", Form::Numbers, true),
            ("sizes", Form::Numbers, false),
        ]);
        let points = Plan::choose(
            &scatter,
            &[
                bound(&scatter[0], "a", Kind::Numeric),
                bound(&scatter[1], "b", Kind::Numeric),
                bound(&scatter[2], "c", Kind::Numeric),
            ],
        );
        assert_eq!(points.shaper, "points");
        assert!(points.outputs.contains(&("size".into(), "sizes".into())));
        let histogram = params(&[("values", Form::Numbers, true)]);
        let spread = Plan::choose(&histogram, &[bound(&histogram[0], "v", Kind::Numeric)]);
        assert_eq!(spread.shaper, "distribution");
        let missing = Plan::choose(&scatter, &[bound(&scatter[0], "a", Kind::Numeric)]);
        assert_eq!(missing.shaper, COLUMNS);
    }
}
