use super::{Design, Encoding, Learner, Metric, Split};
use crate::code::literal;

const SCORING: [(&str, &str); 6] = [
    ("r2", "r2"),
    ("rmse", "neg_root_mean_squared_error"),
    ("mae", "neg_mean_absolute_error"),
    ("accuracy", "accuracy"),
    ("f1", "f1_macro"),
    ("log_loss", "neg_log_loss"),
];

const IMPORTS: [&str; 5] = [
    "from sklearn.compose import ColumnTransformer",
    "from sklearn.impute import SimpleImputer",
    "from sklearn.model_selection import KFold, TimeSeriesSplit, cross_validate",
    "from sklearn.pipeline import make_pipeline",
    "from sklearn.preprocessing import OneHotEncoder, StandardScaler",
];

fn names(design: &Design, number: bool) -> String {
    let picked: Vec<String> = design
        .inputs
        .iter()
        .filter(|input| (input.encoding == Encoding::Number) == number)
        .map(|input| literal(&input.name))
        .collect();

    format!("[{}]", picked.join(", "))
}

fn rows(design: &Design) -> String {
    let target = literal(&design.target);
    let kept = format!("df = df[df[{target}].notna()]");

    match &design.order {
        Some(order) => format!("{kept}.sort_values({}, kind=\"stable\")", literal(order)),
        None => kept,
    }
}

fn splitter(design: &Design, seed: u64, folds: usize) -> String {
    match design.split() {
        Split::Time => format!("folds = TimeSeriesSplit(n_splits={folds})"),
        Split::Shuffled => {
            format!("folds = KFold(n_splits={folds}, shuffle=True, random_state={seed})")
        }
    }
}

fn scoring(design: &Design) -> String {
    let picked: Vec<String> = Metric::of(design.task)
        .iter()
        .filter_map(|metric| SCORING.iter().find(|(id, _)| *id == metric.id()))
        .map(|(_, name)| literal(name))
        .collect();

    format!("[{}]", picked.join(", "))
}

pub fn python(design: &Design, learner: &Learner, seed: u64, folds: usize) -> Vec<String> {
    let estimator = learner.estimator();
    let call = estimator.call(design.task, seed);
    let class = call.split('(').next().unwrap_or_default();

    let imports = IMPORTS
        .iter()
        .map(|line| line.to_string())
        .chain([format!("from {} import {class}", estimator.module())]);

    let body = [
        String::new(),
        rows(design),
        format!("numbers = {}", names(design, true)),
        format!("levels = {}", names(design, false)),
        "X = df[numbers].join(df[levels].astype(\"string\").fillna(\"\"))".into(),
        format!("y = df[{}]", literal(&design.target)),
        String::new(),
        "prepare = ColumnTransformer([".into(),
        "    (\"numbers\", make_pipeline(SimpleImputer(), StandardScaler()), numbers),".into(),
        "    (\"levels\", OneHotEncoder(handle_unknown=\"ignore\", max_categories=8), levels),"
            .into(),
        "])".into(),
        String::new(),
        format!("model = make_pipeline(prepare, {call})"),
        splitter(design, seed, folds),
        format!(
            "scores = cross_validate(model, X, y, cv=folds, scoring={})",
            scoring(design)
        ),
        String::new(),
        "for name, values in scores.items():".into(),
        "    if name.startswith(\"test_\"):".into(),
        "        print(name[5:], round(abs(values.mean()), 4))".into(),
        String::new(),
        "model.fit(X, y)".into(),
    ];

    imports.chain(body).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{find, tests::table};

    #[test]
    fn writes_a_scikit_learn_pipeline_that_matches_the_design() {
        let data = table(
            &["day", "region", "spend", "churn"],
            (0..40).map(|i| {
                vec![
                    format!("2024-01-{:02}", 1 + i % 28),
                    ["north", "south"][i % 2].into(),
                    (i * 7 % 13).to_string(),
                    ["yes", "no", "no"][i % 3].into(),
                ]
            }),
        );

        let design = Design::new(&data, "churn", None).unwrap();
        let code = python(&design, find("forest").unwrap(), 7, 5).join("\n");

        assert!(code.contains("from sklearn.ensemble import RandomForestClassifier"));
        assert!(code.contains("random_state=7"));
        assert!(code.contains("numbers = [\"spend\"]"));
        assert!(code.contains("levels = [\"region\"]"));
        assert!(code.contains("sort_values(\"day\", kind=\"stable\")"));
        assert!(code.contains("TimeSeriesSplit(n_splits=5)"));
        assert!(code.contains("\"accuracy\", \"f1_macro\", \"neg_log_loss\""));
    }
}
