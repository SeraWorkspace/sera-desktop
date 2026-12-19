use super::Kernel;

fn always() -> bool {
    true
}

pub fn sum(values: &[f64]) -> f64 {
    values.iter().sum()
}

pub fn min_max(values: &[f64]) -> (f64, f64) {
    values
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
            (lo.min(v), hi.max(v))
        })
}

inventory::submit! { Kernel("scalar", 0, always, sum, min_max) }
