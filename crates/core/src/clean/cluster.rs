use std::{cmp::Reverse, collections::HashMap};

use crate::{formula::tidy, store::Column};

pub struct Cluster {
    pub key: String,
    pub members: Vec<(String, usize)>,
    pub choice: String,
}

fn mixed(text: &str) -> bool {
    text.chars().any(char::is_uppercase) && text.chars().any(char::is_lowercase)
}

impl Cluster {
    fn new(key: String, mut members: Vec<(String, usize)>) -> Self {
        members.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let choice = members
            .iter()
            .max_by_key(|(value, count)| (mixed(value), *count, Reverse(value.clone())))
            .map(|(value, _)| value.trim().to_owned())
            .unwrap_or_default();

        Self {
            key,
            members,
            choice,
        }
    }

    fn total(&self) -> usize {
        self.members.iter().map(|(_, count)| count).sum()
    }
}

pub fn fingerprint(text: &str) -> String {
    let plain = tidy(text, "unicode accents lower");

    let mut words: Vec<&str> = plain
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();

    words.sort_unstable();
    words.dedup();

    words.join(" ")
}

fn counts(column: &Column, size: usize) -> Vec<usize> {
    let mut counts = vec![0usize; size];

    if let Column::Text(codes, _, validity) = column {
        codes
            .iter()
            .enumerate()
            .filter(|(row, _)| validity.get(*row))
            .for_each(|(_, code)| counts[*code as usize] += 1);
    }

    counts
}

pub fn clusters(column: &Column) -> Vec<Cluster> {
    let Some(dictionary) = column.dictionary() else {
        return Vec::new();
    };

    let counts = counts(column, dictionary.len());
    let mut groups: HashMap<String, Vec<(String, usize)>> = HashMap::new();

    dictionary
        .values()
        .zip(&counts)
        .filter(|(_, count)| **count > 0)
        .for_each(|(value, count)| {
            groups
                .entry(fingerprint(value))
                .or_default()
                .push((value.to_owned(), *count))
        });

    let mut found: Vec<Cluster> = groups
        .into_iter()
        .filter(|(key, members)| members.len() > 1 && !key.is_empty())
        .map(|(key, members)| Cluster::new(key, members))
        .collect();

    found.sort_by(|a, b| b.total().cmp(&a.total()).then_with(|| a.key.cmp(&b.key)));

    found
}
