use serde::Serialize;

use super::Pair;
use crate::{
    diff::named,
    store::{Kind, Table},
};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Suggestion {
    pub keys: Vec<Pair>,
    pub values: Vec<Pair>,
    pub by: Option<Pair>,
}

fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn shared(left: &Table, right: &Table) -> Vec<Pair> {
    let twin = |name: &String| {
        right
            .names()
            .iter()
            .find(|other| plain(other) == plain(name))
            .map(|other| Pair(name.clone(), other.clone()))
    };

    left.names().iter().filter_map(twin).collect()
}

pub fn suggest(left: &Table, right: &Table) -> Suggestion {
    let shared = shared(left, right);
    let of = |pair: &Pair, kind: Kind| {
        left.kind(&pair.0) == Some(kind) && right.kind(&pair.1) == Some(kind)
    };

    let key = shared
        .iter()
        .find(|pair| named(&pair.0))
        .or_else(|| shared.iter().find(|pair| of(pair, Kind::Categorical)))
        .or_else(|| shared.first())
        .cloned();
    let free = |pair: &&Pair| Some(*pair) != key.as_ref() && !named(&pair.0);

    Suggestion {
        values: shared
            .iter()
            .filter(free)
            .filter(|pair| of(pair, Kind::Numeric))
            .cloned()
            .collect(),
        by: shared
            .iter()
            .filter(free)
            .find(|pair| of(pair, Kind::Categorical))
            .cloned(),
        keys: key.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    fn table(names: &[&str], row: &[&str]) -> Table {
        let mut builder = TableBuilder::new(names.iter().copied());

        builder.push_row(row.iter().copied());
        builder.finish()
    }

    #[test]
    fn columns_with_the_same_name_are_paired_by_their_part() {
        let left = table(&["Region", "Order ID", "Amount"], &["North", "7", "3"]);
        let right = table(&["order_id", "amount", "region"], &["7", "3", "North"]);
        let found = suggest(&left, &right);

        assert_eq!(found.keys, [Pair("Order ID".into(), "order_id".into())]);
        assert_eq!(found.values, [Pair("Amount".into(), "amount".into())]);
        assert_eq!(found.by, Some(Pair("Region".into(), "region".into())));

        let apart = table(&["other"], &["1"]);

        assert_eq!(suggest(&left, &apart), Suggestion::default());
    }
}
