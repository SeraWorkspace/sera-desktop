use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
    sync::OnceLock,
};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::store::{Kind, Table};

use super::{
    dump::Entry,
    family::{title, words, Axis, Family, Param, Variant},
    fit::{self, Fit},
    literal,
    plan::{base, Bound, Plan, SEPARATOR},
    ChartSpec, Dump, Form, Method, Purpose,
};

pub const SUPPLIED: [&str; 3] = ["title", "width", "height"];
pub const SELECTOR: &str = "variant";
pub const GROUP: &str = "group";
const HINTS: usize = 12;
pub(super) const PLACES: [(&str, &[&str]); 2] = [
    ("lat", &["lat", "lats", "latitude"]),
    ("lon", &["lon", "lons", "lng", "long", "longitude"]),
];

fn place(name: &str) -> Option<&'static [&'static str]> {
    PLACES
        .iter()
        .find(|(token, _)| {
            name.split('_')
                .any(|part| part.trim_end_matches('s') == *token)
        })
        .map(|(_, names)| *names)
}

fn locates(param: &Param, column: &str) -> bool {
    param.purpose == Purpose::Place
        && place(&param.name).is_some_and(|names| names.contains(&column.to_lowercase().as_str()))
}

fn located(table: &Table) -> bool {
    PLACES.iter().all(|(_, names)| {
        table
            .names()
            .iter()
            .any(|column| names.contains(&column.to_lowercase().as_str()))
    })
}

const ENGINE: &str = include_str!("engine.json");

pub struct Choice(pub &'static str, pub fn(&Dump) -> Vec<(String, String)>);

inventory::collect!(Choice);

fn regions(dump: &Dump) -> Vec<(String, String)> {
    dump.regions
        .regions
        .iter()
        .map(|region| {
            let label = match region.display_name.is_empty() {
                true => words(&region.key),
                false => region.display_name.clone(),
            };
            (region.key.clone(), label)
        })
        .collect()
}

inventory::submit! { Choice("map", regions) }

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Catalog {
    pub version: String,
    pub families: Vec<Family>,
    pub signatures: Vec<Vec<Param>>,
    pub examples: Vec<Map<String, Value>>,
    pub methods: Vec<Method>,
    pub vocabulary: Vec<Param>,
    pub choices: BTreeMap<String, Vec<(String, String)>>,
    pub hints: BTreeMap<String, Vec<String>>,
    pub variants: usize,
}

type Demos = HashMap<(String, String), Map<String, Value>>;

fn parse(code: &str) -> Option<Map<String, Value>> {
    literal::call(code)
        .map(|call| call.kwargs)
        .or_else(|_| literal::kwargs(code))
        .ok()
        .filter(|kwargs| !kwargs.is_empty())
}

fn demos(dump: &Dump) -> Demos {
    let all: Vec<(&String, &String, &String)> = dump
        .demos
        .iter()
        .flat_map(|(family, variants)| variants.iter().map(move |(v, code)| (family, v, code)))
        .collect();
    crate::pool::map(&all, |(family, variant, code)| {
        parse(code).map(|kwargs| (((*family).clone(), (*variant).clone()), kwargs))
    })
    .into_iter()
    .flatten()
    .collect()
}

fn vocabulary(demos: &Demos) -> BTreeMap<String, Form> {
    let mut forms: BTreeMap<String, Form> = BTreeMap::new();
    let mut sorted: Vec<_> = demos.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    sorted
        .into_iter()
        .flat_map(|(_, kwargs)| kwargs.iter())
        .filter(|(name, _)| !SUPPLIED.contains(&name.as_str()))
        .for_each(|(name, value)| {
            let form = Form::of(value);
            let known = forms.entry(name.clone()).or_insert(form);
            if *known == Form::Any {
                *known = form;
            }
        });
    forms
}

fn hints(demos: &Demos) -> BTreeMap<String, Vec<String>> {
    let mut seen: BTreeMap<&str, (usize, Vec<&str>)> = BTreeMap::new();
    demos
        .values()
        .flat_map(|kwargs| kwargs.iter())
        .filter(|(name, _)| !SUPPLIED.contains(&name.as_str()))
        .filter_map(|(name, value)| Some((name.as_str(), value.as_str()?)))
        .filter(|(_, text)| Form::of(&Value::String((*text).to_owned())) == Form::Text)
        .for_each(|(name, text)| {
            let (count, values) = seen.entry(name).or_default();
            *count += 1;
            if !values.contains(&text) {
                values.push(text);
            }
        });
    seen.into_iter()
        .filter(|(_, (count, values))| (2..=HINTS).contains(&values.len()) && *count > values.len())
        .map(|(name, (_, mut values))| {
            values.sort_unstable();
            (
                name.to_owned(),
                values.into_iter().map(str::to_owned).collect(),
            )
        })
        .collect()
}

fn selected(id: &str, entry: &Entry, demos: &Demos) -> Option<String> {
    entry
        .variants
        .iter()
        .filter(|variant| variant.key != entry.default)
        .find_map(|variant| {
            demos
                .get(&(id.to_owned(), variant.key.clone()))?
                .iter()
                .find(|(_, value)| value.as_str() == Some(variant.key.as_str()))
                .map(|(name, _)| name.clone())
        })
}

fn signature(
    example: &Map<String, Value>,
    required: &[String],
    vocabulary: &BTreeMap<String, Form>,
    skipped: &[&str],
) -> Vec<Param> {
    let listed: Vec<(&str, Form)> = example
        .iter()
        .map(|(name, value)| (name.as_str(), Form::of(value)))
        .collect();
    let named = |name: &str| listed.iter().any(|(n, _)| *n == name);
    let demanded = |name: &str| required.iter().any(|r| r == name);
    let missing: Vec<(&str, Form)> = required
        .iter()
        .map(String::as_str)
        .filter(|name| !named(name) && !skipped.contains(name))
        .map(|name| (name, vocabulary.get(name).copied().unwrap_or(Form::Any)))
        .collect();
    let mut needed: Vec<&str> = listed
        .iter()
        .filter(|(name, _)| demanded(name))
        .map(|(name, _)| *name)
        .collect();
    missing.iter().for_each(|(_, form)| {
        let stand = listed.iter().find(|(name, f)| {
            f.data() && !demanded(name) && !needed.contains(name) && f.widened() == form.widened()
        });
        if let Some((name, _)) = stand {
            needed.push(name);
        }
    });
    let data = |name: &&str| listed.iter().any(|(n, f)| n == name && f.data());
    if !needed.iter().any(data) {
        needed.extend(listed.iter().filter(|(_, f)| f.data()).map(|(n, _)| *n));
    }
    listed
        .iter()
        .map(|(name, form)| Param::new(name, *form, needed.contains(name)))
        .chain(
            missing
                .iter()
                .map(|(name, form)| Param::new(name, *form, false)),
        )
        .collect()
}

#[derive(Default)]
struct Interner<T> {
    items: Vec<T>,
    seen: HashMap<String, usize>,
}

impl<T: Serialize> Interner<T> {
    fn intern(&mut self, item: T) -> usize {
        let key = serde_json::to_string(&item).unwrap_or_default();
        *self.seen.entry(key).or_insert_with(|| {
            self.items.push(item);
            self.items.len() - 1
        })
    }
}

fn ideal(params: &[Param]) -> &'static str {
    let bound: Vec<Bound<'_>> = params
        .iter()
        .filter(|p| p.required && p.data())
        .filter_map(|p| {
            Some(Bound {
                key: &p.name,
                param: p,
                column: &p.name,
                kind: *p.prefers.first().or(p.kinds.first())?,
            })
        })
        .collect();
    Plan::choose(params, &bound).shaper
}

impl Catalog {
    pub fn derive(dump: &Dump) -> Catalog {
        let demos = demos(dump);
        let vocabulary = vocabulary(&demos);
        let fallback = demos
            .iter()
            .flat_map(|((_, variant), kwargs)| {
                kwargs
                    .iter()
                    .filter(move |(_, v)| v.as_str() == Some(variant.as_str()))
                    .map(|(name, _)| name.clone())
            })
            .fold(BTreeMap::<String, usize>::new(), |mut counts, name| {
                *counts.entry(name).or_default() += 1;
                counts
            })
            .into_iter()
            .max_by_key(|(name, count)| (*count, Reverse(name.clone())))
            .map_or_else(|| SELECTOR.to_owned(), |(name, _)| name);
        let mut signatures = Interner::default();
        let mut examples = Interner::default();
        let families = dump
            .families
            .iter()
            .map(|(id, entry)| {
                let selector = selected(id, entry, &demos).unwrap_or_else(|| fallback.clone());
                let mut skipped: Vec<&str> = SUPPLIED.to_vec();
                skipped.push(&selector);
                skipped.extend(entry.axes.keys().map(String::as_str));
                let empty = Map::new();
                let base = std::iter::once(&entry.default)
                    .chain(entry.variants.iter().map(|variant| &variant.key))
                    .find_map(|key| demos.get(&(id.clone(), key.clone())));
                let variants: Vec<Variant> = entry
                    .variants
                    .iter()
                    .map(|key| {
                        let own = demos.get(&(id.clone(), key.key.clone()));
                        let demo = own.or(base).unwrap_or(&empty);
                        let example: Map<String, Value> = demo
                            .iter()
                            .filter(|(name, _)| !skipped.contains(&name.as_str()))
                            .map(|(name, value)| (name.clone(), value.clone()))
                            .collect();
                        let params =
                            signature(&example, dump.required(id, &key.key), &vocabulary, &skipped);
                        Variant {
                            key: key.key.clone(),
                            aliases: key.aliases.clone(),
                            signature: signatures.intern(params),
                            example: examples.intern(example),
                            demo: own.is_some(),
                        }
                    })
                    .collect();
                let default = variants
                    .iter()
                    .find(|v| v.key == entry.default)
                    .or(variants.first())
                    .map_or(0, |v| v.signature);
                Family {
                    id: id.clone(),
                    title: title(id),
                    kind: match entry.kind.is_empty() {
                        true => "2d".into(),
                        false => entry.kind.clone(),
                    },
                    default: entry.default.clone(),
                    selector,
                    shaper: signatures
                        .items
                        .get(default)
                        .map_or(super::plan::COLUMNS, |p| ideal(p)),
                    lineage: dump
                        .families
                        .keys()
                        .filter(|other| *other != id && other.starts_with(id.as_str()))
                        .count(),
                    variants,
                    axes: entry
                        .axes
                        .iter()
                        .map(|(name, axis)| Axis {
                            name: name.clone(),
                            default: axis.default.clone(),
                            keys: axis.keys.clone(),
                        })
                        .collect(),
                }
            })
            .collect();
        Catalog {
            version: dump.version.clone(),
            families,
            signatures: signatures.items,
            examples: examples.items,
            methods: Method::derive(dump),
            vocabulary: vocabulary
                .iter()
                .map(|(name, form)| Param::new(name, *form, false))
                .collect(),
            choices: inventory::iter::<Choice>
                .into_iter()
                .map(|Choice(name, options)| ((*name).to_owned(), options(dump)))
                .filter(|(_, options)| !options.is_empty())
                .collect(),
            hints: hints(&demos),
            variants: dump.variants(),
        }
    }

    pub fn engine() -> &'static Catalog {
        static BUNDLED: OnceLock<Catalog> = OnceLock::new();
        BUNDLED.get_or_init(|| {
            Dump::parse(ENGINE)
                .map(|dump| Catalog::derive(&dump))
                .unwrap_or_default()
        })
    }

    pub fn engine_dump() -> Dump {
        Dump::parse(ENGINE).unwrap_or_default()
    }

    pub fn find(&self, id: &str) -> Option<&Family> {
        self.families.iter().find(|family| family.id == id)
    }

    pub fn params(&self, variant: &Variant) -> &[Param] {
        self.signatures
            .get(variant.signature)
            .map_or(&[], Vec::as_slice)
    }

    pub fn example(&self, variant: &Variant) -> Option<&Map<String, Value>> {
        self.examples.get(variant.example)
    }

    pub fn bind<'a>(
        &'a self,
        family: &'a Family,
        variant: &'a Variant,
        table: &Table,
        optional: bool,
    ) -> Option<ChartSpec<'a>> {
        let params = self.params(variant);
        let ordered = params.iter().filter(|p| p.data() && p.required).chain(
            params
                .iter()
                .filter(|p| p.data() && !p.required && optional),
        );
        let mut taken: Vec<&str> = Vec::new();
        let mut bindings = Vec::new();
        for param in ordered {
            let kinds = match optional {
                true => &param.kinds,
                false => &param.prefers,
            };
            let column = kinds.iter().find_map(|kind| {
                table
                    .names()
                    .iter()
                    .map(String::as_str)
                    .filter(|c| !taken.contains(c) && table.kind(c) == Some(*kind))
                    .min_by_key(|c| (!locates(param, c), !fit::readable(table, c)))
            });
            match (column, param.required) {
                (Some(column), _) => {
                    taken.push(column);
                    let key = match param.multiple {
                        true => format!("{}{SEPARATOR}0", param.name),
                        false => param.name.clone(),
                    };
                    bindings.push((key, column.to_owned()));
                }
                (None, true) => return None,
                (None, false) => {}
            }
        }
        (!bindings.is_empty()).then(|| {
            let shaper = self.plan(variant, &bindings, table).shaper;
            let score = Fit::of(table, family, params, &bindings, shaper).score();
            ChartSpec {
                family,
                variant,
                bindings,
                score,
            }
        })
    }

    pub fn suggest(&self, table: &Table) -> Vec<ChartSpec<'_>> {
        let placed = located(table);
        let mut ranked: Vec<ChartSpec<'_>> = self
            .families
            .iter()
            .filter_map(|family| {
                let default = family.variant(&family.default)?;
                family
                    .variants
                    .iter()
                    .filter(|variant| {
                        placed
                            && self
                                .params(variant)
                                .iter()
                                .any(|p| p.purpose == Purpose::Place)
                    })
                    .filter_map(|variant| self.bind(family, variant, table, false))
                    .max_by_key(|spec| spec.score)
                    .or_else(|| self.bind(family, default, table, false))
            })
            .collect();
        ranked.sort_by(|a, b| {
            (Reverse(a.score), Reverse(a.bindings.len()), a.family.id()).cmp(&(
                Reverse(b.score),
                Reverse(b.bindings.len()),
                b.family.id(),
            ))
        });
        ranked
    }

    fn receives(&self, variant: &Variant) -> Option<(&Param, &Param)> {
        let params = self.params(variant);
        let find = |purpose| params.iter().find(|p| p.purpose == purpose);
        Some((find(Purpose::Series)?, find(Purpose::Names)?))
    }

    fn purpose(&self, variant: &Variant, name: &str) -> Option<Purpose> {
        self.params(variant)
            .iter()
            .chain(&self.vocabulary)
            .find(|p| p.name == name)
            .map(|p| p.purpose)
    }

    pub fn regroup<'a>(
        &'a self,
        family: &'a Family,
        variant: &'a Variant,
        bindings: Vec<(String, String)>,
    ) -> (&'a Variant, Vec<(String, String)>) {
        let own = |name: &str| self.params(variant).iter().any(|p| p.name == name);
        let grouped = bindings.iter().any(|(key, _)| base(key) == GROUP);
        let target = match grouped && !own(GROUP) {
            true => std::iter::once(variant)
                .chain(&family.variants)
                .find_map(|v| self.receives(v).map(|pair| (v, pair))),
            false => None,
        };
        let Some((target, (series, names))) = target else {
            return (variant, bindings);
        };
        let kept = |name: &str| self.params(target).iter().any(|p| p.name == name);
        let filled = bindings.iter().any(|(key, _)| base(key) == series.name);
        let moved = bindings
            .into_iter()
            .filter_map(|(key, column)| match base(&key) {
                GROUP => Some((names.name.clone(), column)),
                name if kept(name) => Some((key, column)),
                name if !filled && self.purpose(variant, name) == Some(Purpose::Measure) => {
                    let key = match series.multiple {
                        true => format!("{}{SEPARATOR}0", series.name),
                        false => series.name.clone(),
                    };
                    Some((key, column))
                }
                _ => None,
            })
            .fold(
                Vec::new(),
                |mut all: Vec<(String, String)>, (key, column)| {
                    if !all.iter().any(|(k, _)| *k == key) {
                        all.push((key, column));
                    }
                    all
                },
            );
        (target, moved)
    }

    pub fn plan(&self, variant: &Variant, bindings: &[(String, String)], table: &Table) -> Plan {
        let params = self.params(variant);
        let bound: Vec<Bound<'_>> = bindings
            .iter()
            .filter_map(|(key, column)| {
                let name = super::plan::base(key);
                Some(Bound {
                    key,
                    param: params.iter().find(|p| p.name == name)?,
                    column,
                    kind: table.kind(column).filter(|kind| *kind != Kind::Empty)?,
                })
            })
            .collect();
        Plan::choose(params, &bound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table(columns: &[&str], rows: &[&[&str]]) -> Table {
        let mut builder = TableBuilder::new(columns.iter().copied());
        rows.iter()
            .for_each(|r| builder.push_row(r.iter().copied()));
        builder.finish()
    }

    fn fixture() -> Dump {
        Dump::parse(include_str!("fixture.json")).unwrap()
    }

    #[test]
    fn derives_every_family_and_variant_from_the_dump() {
        let dump = fixture();
        let catalog = Catalog::derive(&dump);
        assert_eq!(catalog.families.len(), dump.families.len());
        assert_eq!(catalog.variants, dump.variants());
        let line = catalog.find("line").unwrap();
        assert_eq!(
            (line.title.as_str(), line.selector.as_str(), line.shaper),
            ("Line", "variant", "series")
        );
        let params = catalog.params(line.variant("basic").unwrap());
        let required: Vec<_> = params
            .iter()
            .filter(|p| p.required)
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(required, vec!["x_labels", "values"]);
        assert!(params.iter().any(|p| p.name == "labels" && !p.required));
        assert!(line.variant("basic").unwrap().demo);
        let example = catalog.example(line.variant("basic").unwrap()).unwrap();
        assert!(!example.contains_key("variant") && example.contains_key("values"));
        let deep = catalog.find("bar_3d").unwrap();
        assert_eq!((deep.title.as_str(), deep.axes.len()), ("3D bar", 3));
        let methods: Vec<_> = catalog.methods.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(methods, vec!["grid_x", "highlight", "outline", "playback"]);
        assert_eq!(catalog.methods[1].aliases, vec!["mark", "spotlight"]);
        assert_eq!(catalog.methods[1].group, "Chart");
        assert_eq!(catalog.choices["map"][0].0, "world");
    }

    #[test]
    fn shares_identical_signatures_and_examples() {
        let catalog = Catalog::derive(&fixture());
        let bar = catalog.find("bar").unwrap();
        assert_eq!(bar.variants[0].signature, bar.variants[1].signature);
        assert!(catalog.signatures.len() < catalog.variants);
    }

    #[test]
    fn suggests_from_role_shapes_for_any_family() {
        let catalog = Catalog::derive(&fixture());
        let ids = |data: &Table| -> Vec<String> {
            catalog
                .suggest(data)
                .iter()
                .map(|s| s.family.id.clone())
                .collect()
        };
        let sales = table(
            &["region", "sales"],
            &[&["north", "3"], &["south", "5"], &["east", "2"]],
        );
        let ranked = ids(&sales);
        assert_eq!(ranked.first().map(String::as_str), Some("bar"));
        assert!(!ranked.contains(&"scatter".to_owned()));
        let days = table(
            &["day", "sales"],
            &[
                &["2024-01-01", "3"],
                &["2024-01-02", "5"],
                &["2024-01-03", "4"],
            ],
        );
        assert_eq!(ids(&days).first().map(String::as_str), Some("line"));
        let cloud = table(&["x", "y", "z"], &[&["1", "2", "3"], &["2", "3", "1"]]);
        let points = ids(&cloud);
        assert_eq!(points.first().map(String::as_str), Some("scatter"));
        assert!(!points.contains(&"bar".to_owned()));
        let spec = &catalog.suggest(&sales)[0];
        assert_eq!(spec.describe(), "labels=region, values=sales");
    }

    #[test]
    fn suggests_sensible_first_charts_from_the_bundled_registry() {
        let engine = Catalog::engine();
        let first = |data: &Table| engine.suggest(data).first().map(|s| s.family.id.clone());
        let sales = table(
            &["region", "sales"],
            &[&["north", "3"], &["south", "5"], &["east", "2"]],
        );
        assert_eq!(first(&sales).as_deref(), Some("bar"));
        let days = table(
            &["day", "sales"],
            &[
                &["2024-01-01", "3"],
                &["2024-01-02", "5"],
                &["2024-01-03", "4"],
            ],
        );
        assert_eq!(first(&days).as_deref(), Some("line"));
        let cloud = table(&["x", "y", "z"], &[&["1", "2", "3"], &["2", "3", "1"]]);
        assert_eq!(first(&cloud).as_deref(), Some("scatter"));
        let crossed = table(
            &["day", "hour", "load"],
            &[
                &["mon", "8h", "3"],
                &["mon", "9h", "4"],
                &["tue", "8h", "5"],
            ],
        );
        let ranked: Vec<_> = engine
            .suggest(&crossed)
            .iter()
            .map(|s| s.family.id.clone())
            .collect();
        assert_eq!(ranked.first().map(String::as_str), Some("bar"));
        assert!(ranked.contains(&"heatmap".to_owned()));
    }

    #[test]
    fn large_tables_open_on_a_chart_that_shapes_every_row() {
        let engine = Catalog::engine();
        let regions = ["north", "south", "east", "west"];
        let months = ["jan", "feb", "mar"];
        let cells: Vec<[String; 4]> = (0..crate::shape::ROWS * 2)
            .map(|i| {
                [
                    regions[i % 4].to_owned(),
                    months[i % 3].to_owned(),
                    (i % 97).to_string(),
                    (i % 13).to_string(),
                ]
            })
            .collect();
        let rows: Vec<Vec<&str>> = cells
            .iter()
            .map(|row| row.iter().map(String::as_str).collect())
            .collect();
        let slices: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
        let orders = table(&["region", "month", "revenue", "units"], &slices);
        let first = engine.suggest(&orders).into_iter().next().unwrap();
        let shaper = engine.plan(first.variant, &first.bindings, &orders).shaper;
        assert_ne!(shaper, crate::chart::plan::COLUMNS, "{}", first.family.id);
    }

    #[test]
    fn plans_the_shaper_from_the_bound_columns() {
        let catalog = Catalog::derive(&fixture());
        let bar = catalog.find("bar").unwrap();
        let sales = table(&["region", "sales"], &[&["north", "3"]]);
        let plan = catalog.plan(
            bar.variant("basic").unwrap(),
            &[
                ("labels".into(), "region".into()),
                ("values".into(), "sales".into()),
            ],
            &sales,
        );
        assert_eq!(plan.shaper, "category");
    }

    #[test]
    fn a_group_column_moves_the_chart_to_a_variant_that_draws_series() {
        let engine = Catalog::engine();
        let pairs = |list: &[(&str, &str)]| -> Vec<(String, String)> {
            list.iter()
                .map(|(k, c)| ((*k).to_owned(), (*c).to_owned()))
                .collect()
        };
        let grouped = pairs(&[
            ("labels", "region"),
            ("values", "revenue"),
            ("group", "channel"),
        ]);
        let bar = engine.find("bar").unwrap();
        let (variant, bindings) =
            engine.regroup(bar, bar.variant("basic").unwrap(), grouped.clone());
        assert_eq!(variant.key, "grouped");
        assert_eq!(
            bindings,
            pairs(&[
                ("labels", "region"),
                ("series#0", "revenue"),
                ("series_names", "channel")
            ])
        );
        let (stacked, _) = engine.regroup(bar, bar.variant("stacked").unwrap(), grouped.clone());
        assert_eq!(stacked.key, "stacked");
        let line = engine.find("line").unwrap();
        let (multi, lines) = engine.regroup(
            line,
            line.variant("basic").unwrap(),
            pairs(&[
                ("x_labels", "month"),
                ("values", "revenue"),
                ("group", "channel"),
            ]),
        );
        assert_eq!(multi.key, "multi");
        assert!(lines.contains(&("series_names".into(), "channel".into())));
        let area = engine.find("area").unwrap();
        let (basic, areas) = engine.regroup(area, area.variant("basic").unwrap(), grouped);
        assert_eq!(basic.key, "basic");
        assert!(areas.iter().any(|(key, _)| key.starts_with("series")));
        let plain = pairs(&[("labels", "region"), ("values", "revenue")]);
        let (same, kept) = engine.regroup(bar, bar.variant("basic").unwrap(), plain.clone());
        assert_eq!((same.key.as_str(), kept), ("basic", plain));
    }

    #[test]
    fn the_bundled_engine_registry_lists_every_family() {
        let engine = Catalog::engine();
        let dump = Catalog::engine_dump();
        assert_eq!(engine.families.len(), dump.families.len());
        assert_eq!(engine.variants, dump.variants());
        assert!(engine.families.len() > 50 && !engine.methods.is_empty());
        let documented = dump
            .docs
            .iter()
            .filter(|doc| {
                std::iter::once(&doc.name)
                    .chain(&doc.aliases)
                    .any(|name| dump.methods.contains(name))
            })
            .count();
        assert_eq!(engine.methods.len(), documented);
        assert!(!engine.hints.contains_key("title"));
        let empty = engine
            .families
            .iter()
            .flat_map(|f| f.variants.iter().map(move |v| (f, v)))
            .filter(|(_, v)| engine.params(v).iter().all(|p| !p.data()))
            .count();
        assert!(
            empty * 10 < engine.variants,
            "{empty} variants without data"
        );
    }

    #[test]
    fn points_with_coordinates_land_on_a_map_variant_that_places_them() {
        let engine = Catalog::engine();
        let points = table(
            &["name", "pop", "longitude", "latitude"],
            &[
                &["A", "10", "2.35", "48.85"],
                &["B", "20", "4.83", "45.76"],
                &["C", "5", "7.26", "43.70"],
            ],
        );
        let suggested = engine.suggest(&points);
        let bubbles = suggested
            .iter()
            .find(|spec| spec.family.id() == "bubble_map")
            .expect("a bubble map for points");
        assert!(engine
            .params(bubbles.variant)
            .iter()
            .any(|p| p.purpose == Purpose::Place));
        let bound = |name: &str| {
            bubbles
                .bindings
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, column)| column.as_str())
        };
        assert_eq!(bound("lats"), Some("latitude"));
        assert_eq!(bound("lons"), Some("longitude"));
        let regions = table(&["country", "sales"], &[&["FR", "1"], &["DE", "2"]]);
        let filled = engine
            .suggest(&regions)
            .into_iter()
            .find(|spec| spec.family.id() == "bubble_map")
            .map(|spec| spec.variant.key.clone());
        assert_eq!(filled.as_deref(), Some("proportional"));
    }
}
