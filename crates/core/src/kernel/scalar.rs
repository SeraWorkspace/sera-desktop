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

pub fn bin(values: &[f64], min: f64, scale: f64, counts: &mut [u32]) {
    let last = (counts.len() - 1) as f64;
    values
        .iter()
        .for_each(|v| counts[((v - min) * scale).clamp(0.0, last) as usize] += 1);
}

inventory::submit! { Kernel("scalar", 0, always, sum, min_max, bin) }
