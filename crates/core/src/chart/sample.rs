use serde_json::{json, Map, Value};

use super::{Form, Param};

const SIZE: usize = 6;
const WAVE: [f64; SIZE] = [4.0, 7.0, 5.0, 9.0, 6.0, 8.0];
const NAMES: [&str; SIZE] = ["A", "B", "C", "D", "E", "F"];

struct Sample(Form, fn(usize) -> Value);

fn flag(_: usize) -> Value {
    json!(true)
}

fn integer(_: usize) -> Value {
    json!(SIZE / 2)
}

fn number(_: usize) -> Value {
    json!(0.5)
}

fn text(at: usize) -> Value {
    json!(NAMES[at % SIZE])
}

fn color(_: usize) -> Value {
    json!("#6f93e0")
}

fn texts(_: usize) -> Value {
    json!(NAMES)
}

fn wave(at: usize) -> Vec<f64> {
    (0..SIZE).map(|i| WAVE[(i + at) % SIZE]).collect()
}

fn numbers(at: usize) -> Value {
    json!(wave(at))
}

fn integers(at: usize) -> Value {
    json!((0..SIZE).map(|i| (i * 2 + at) % SIZE).collect::<Vec<_>>())
}

fn matrix(at: usize) -> Value {
    json!((0..SIZE).map(|row| wave(row + at)).collect::<Vec<_>>())
}

fn grid(_: usize) -> Value {
    json!((0..SIZE).map(|_| NAMES).collect::<Vec<_>>())
}

fn record(_: usize) -> Value {
    json!({})
}

const SAMPLES: [Sample; 11] = [
    Sample(Form::Flag, flag),
    Sample(Form::Integer, integer),
    Sample(Form::Number, number),
    Sample(Form::Text, text),
    Sample(Form::Color, color),
    Sample(Form::Texts, texts),
    Sample(Form::Numbers, numbers),
    Sample(Form::Integers, integers),
    Sample(Form::Matrix, matrix),
    Sample(Form::Grid, grid),
    Sample(Form::Record, record),
];

pub fn sample(params: &[Param]) -> Map<String, Value> {
    let required: Vec<&Param> = params.iter().filter(|param| param.required).collect();
    let chosen = match required.is_empty() {
        true => params.iter().filter(|param| param.data()).collect(),
        false => required,
    };
    chosen
        .into_iter()
        .enumerate()
        .filter_map(|(at, param)| {
            let Sample(_, fill) = SAMPLES.iter().find(|Sample(form, _)| *form == param.form)?;
            Some((param.name.clone(), fill(at)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_required_params_with_aligned_data() {
        let params = [
            Param::new("labels", Form::Texts, true),
            Param::new("values", Form::Numbers, true),
            Param::new("bins", Form::Integer, false),
        ];
        let filled = sample(&params);
        assert_eq!(filled.len(), 2);
        assert_eq!(filled["labels"].as_array().map(Vec::len), Some(SIZE));
        assert_eq!(filled["values"].as_array().map(Vec::len), Some(SIZE));
    }

    #[test]
    fn falls_back_to_the_data_params_when_none_is_required() {
        let params = [
            Param::new("values", Form::Matrix, false),
            Param::new("title", Form::Text, false),
        ];
        let filled = sample(&params);
        assert_eq!(filled.keys().collect::<Vec<_>>(), ["values"]);
        assert_eq!(filled["values"][0].as_array().map(Vec::len), Some(SIZE));
    }

    #[test]
    fn links_point_inside_the_sample() {
        let params = [
            Param::new("edges_i", Form::Integers, true),
            Param::new("edges_j", Form::Integers, true),
        ];
        let filled = sample(&params);
        let ends = |name: &str| -> Vec<u64> {
            filled[name]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_u64)
                .collect()
        };
        assert!(ends("edges_i").iter().all(|i| *i < SIZE as u64));
        assert_ne!(ends("edges_i"), ends("edges_j"));
    }
}
