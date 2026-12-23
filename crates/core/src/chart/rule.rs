use serde::Serialize;

use crate::store::Kind;

use super::Form;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    Category,
    Measure,
    Axis,
    Depth,
    Size,
    Color,
    Group,
    Names,
    Link,
    Parent,
    Place,
    Words,
    Bound,
    Series,
    Setting,
}

const PREFERENCES: [(Purpose, &[Kind], &[Kind]); 14] = [
    (
        Purpose::Category,
        &[Kind::Categorical, Kind::Date],
        &[Kind::Numeric],
    ),
    (Purpose::Measure, &[Kind::Numeric], &[]),
    (
        Purpose::Axis,
        &[Kind::Date, Kind::Numeric, Kind::Categorical],
        &[],
    ),
    (Purpose::Depth, &[Kind::Numeric], &[]),
    (Purpose::Size, &[Kind::Numeric], &[]),
    (Purpose::Color, &[Kind::Categorical, Kind::Numeric], &[]),
    (Purpose::Group, &[Kind::Categorical], &[Kind::Date]),
    (Purpose::Names, &[Kind::Categorical], &[]),
    (Purpose::Link, &[Kind::Numeric], &[]),
    (Purpose::Parent, &[Kind::Categorical], &[]),
    (Purpose::Place, &[Kind::Numeric], &[]),
    (Purpose::Words, &[Kind::Categorical], &[]),
    (Purpose::Bound, &[Kind::Numeric, Kind::Date], &[]),
    (Purpose::Series, &[Kind::Numeric], &[]),
];

const DEFAULTS: [(Form, Purpose); 5] = [
    (Form::Texts, Purpose::Category),
    (Form::Numbers, Purpose::Measure),
    (Form::Integers, Purpose::Measure),
    (Form::Matrix, Purpose::Series),
    (Form::Grid, Purpose::Category),
];

const INDEXES: [Purpose; 1] = [Purpose::Link];

#[derive(Clone, Copy, Debug)]
pub enum Match {
    Name(&'static str),
    Prefix(&'static str),
    Suffix(&'static str),
    Token(&'static str),
}

impl Match {
    fn rank(&self, name: &str) -> Option<u8> {
        match *self {
            Match::Name(exact) => (name == exact).then_some(3),
            Match::Prefix(start) => name.starts_with(start).then_some(2),
            Match::Suffix(end) => name.ends_with(end).then_some(2),
            Match::Token(token) => name.split('_').any(|part| part == token).then_some(1),
        }
    }
}

pub struct Rule(pub Match, pub Purpose);

inventory::collect!(Rule);

impl Purpose {
    pub fn of(name: &str, form: Form) -> Purpose {
        if !form.data() {
            return Purpose::Setting;
        }
        inventory::iter::<Rule>
            .into_iter()
            .filter_map(|rule| rule.0.rank(name).map(|rank| (rank, rule.1)))
            .max_by_key(|(rank, purpose)| (*rank, std::cmp::Reverse(*purpose)))
            .map(|(_, purpose)| purpose)
            .or_else(|| {
                DEFAULTS
                    .iter()
                    .find(|(f, _)| *f == form)
                    .map(|(_, purpose)| *purpose)
            })
            .unwrap_or(Purpose::Measure)
    }

    fn preference(self) -> (&'static [Kind], &'static [Kind]) {
        PREFERENCES
            .iter()
            .find(|(purpose, _, _)| *purpose == self)
            .map_or((&[], &[]), |(_, preferred, fallback)| {
                (*preferred, *fallback)
            })
    }

    pub fn prefers(self, form: Form) -> Vec<Kind> {
        let (preferred, _) = self.preference();
        preferred
            .iter()
            .copied()
            .filter(|kind| form.kinds().contains(kind))
            .collect()
    }

    pub fn kinds(self, form: Form) -> Vec<Kind> {
        let (preferred, fallback) = self.preference();
        preferred
            .iter()
            .chain(fallback)
            .copied()
            .filter(|kind| form.kinds().contains(kind))
            .collect()
    }

    pub fn form(self, form: Form) -> Form {
        match INDEXES.contains(&self) {
            true => form,
            false => form.widened(),
        }
    }
}

inventory::submit! { Rule(Match::Token("x"), Purpose::Axis) }
inventory::submit! { Rule(Match::Token("z"), Purpose::Depth) }
inventory::submit! { Rule(Match::Token("size"), Purpose::Size) }
inventory::submit! { Rule(Match::Token("sizes"), Purpose::Size) }
inventory::submit! { Rule(Match::Token("radius"), Purpose::Size) }
inventory::submit! { Rule(Match::Token("color"), Purpose::Color) }
inventory::submit! { Rule(Match::Token("colors"), Purpose::Color) }
inventory::submit! { Rule(Match::Token("hue"), Purpose::Color) }
inventory::submit! { Rule(Match::Token("group"), Purpose::Group) }
inventory::submit! { Rule(Match::Token("groups"), Purpose::Group) }
inventory::submit! { Rule(Match::Token("categories"), Purpose::Group) }
inventory::submit! { Rule(Match::Token("facet"), Purpose::Group) }
inventory::submit! { Rule(Match::Token("names"), Purpose::Names) }
inventory::submit! { Rule(Match::Suffix("_i"), Purpose::Link) }
inventory::submit! { Rule(Match::Suffix("_j"), Purpose::Link) }
inventory::submit! { Rule(Match::Token("source"), Purpose::Link) }
inventory::submit! { Rule(Match::Token("target"), Purpose::Link) }
inventory::submit! { Rule(Match::Token("parents"), Purpose::Parent) }
inventory::submit! { Rule(Match::Token("parent"), Purpose::Parent) }
inventory::submit! { Rule(Match::Token("lats"), Purpose::Place) }
inventory::submit! { Rule(Match::Token("lat"), Purpose::Place) }
inventory::submit! { Rule(Match::Token("lons"), Purpose::Place) }
inventory::submit! { Rule(Match::Token("lon"), Purpose::Place) }
inventory::submit! { Rule(Match::Token("words"), Purpose::Words) }
inventory::submit! { Rule(Match::Token("start"), Purpose::Bound) }
inventory::submit! { Rule(Match::Token("end"), Purpose::Bound) }
inventory::submit! { Rule(Match::Token("open"), Purpose::Bound) }
inventory::submit! { Rule(Match::Token("high"), Purpose::Bound) }
inventory::submit! { Rule(Match::Token("low"), Purpose::Bound) }
inventory::submit! { Rule(Match::Token("close"), Purpose::Bound) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_refine_what_the_value_kind_suggests() {
        let cases = [
            ("labels", Form::Texts, Purpose::Category),
            ("values", Form::Numbers, Purpose::Measure),
            ("x", Form::Numbers, Purpose::Axis),
            ("x_labels", Form::Texts, Purpose::Axis),
            ("z", Form::Numbers, Purpose::Depth),
            ("color_values", Form::Numbers, Purpose::Color),
            ("series_names", Form::Texts, Purpose::Names),
            ("edges_i", Form::Integers, Purpose::Link),
            ("edges_w", Form::Integers, Purpose::Measure),
            ("lats", Form::Numbers, Purpose::Place),
            ("series", Form::Matrix, Purpose::Series),
            ("bins", Form::Integer, Purpose::Setting),
        ];
        cases.iter().for_each(|(name, form, purpose)| {
            assert_eq!(Purpose::of(name, *form), *purpose, "{name}")
        });
    }

    #[test]
    fn kinds_follow_the_purpose_within_what_the_form_carries() {
        assert_eq!(
            Purpose::Axis.kinds(Form::Texts),
            vec![Kind::Date, Kind::Numeric, Kind::Categorical]
        );
        assert_eq!(Purpose::Axis.kinds(Form::Numbers), vec![Kind::Numeric]);
        assert_eq!(Purpose::Group.kinds(Form::Texts)[0], Kind::Categorical);
        assert_eq!(
            Purpose::Category.prefers(Form::Texts),
            vec![Kind::Categorical, Kind::Date]
        );
        assert_eq!(Purpose::Category.kinds(Form::Texts).len(), 3);
        assert_eq!(Purpose::Link.form(Form::Integers), Form::Integers);
        assert_eq!(Purpose::Measure.form(Form::Integers), Form::Numbers);
    }
}
