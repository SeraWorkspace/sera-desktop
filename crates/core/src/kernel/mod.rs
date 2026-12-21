pub mod parse;
mod scalar;
mod stats;

#[cfg(target_arch = "x86_64")]
mod avx;

#[cfg(target_arch = "aarch64")]
mod neon;

use std::sync::OnceLock;

pub use stats::{histogram, stats, Stats};

pub struct Kernel(
    pub &'static str,
    pub u8,
    pub fn() -> bool,
    pub fn(&[f64]) -> f64,
    pub fn(&[f64]) -> (f64, f64),
    pub Bin,
);

pub type Bin = fn(&[f64], f64, f64, &mut [u32]);

impl Kernel {
    pub fn name(&self) -> &'static str {
        self.0
    }

    pub fn rank(&self) -> u8 {
        self.1
    }

    pub fn available(&self) -> bool {
        (self.2)()
    }

    pub fn sum(&self, values: &[f64]) -> f64 {
        (self.3)(values)
    }

    pub fn min_max(&self, values: &[f64]) -> (f64, f64) {
        (self.4)(values)
    }

    pub fn bin(&self, values: &[f64], min: f64, scale: f64, counts: &mut [u32]) {
        if !counts.is_empty() {
            (self.5)(values, min, scale, counts)
        }
    }
}

inventory::collect!(Kernel);

pub fn all() -> impl Iterator<Item = &'static Kernel> {
    inventory::iter::<Kernel>.into_iter()
}

pub fn best() -> &'static Kernel {
    static BEST: OnceLock<&'static Kernel> = OnceLock::new();
    BEST.get_or_init(|| {
        all()
            .filter(|k| k.available())
            .max_by_key(|k| k.rank())
            .expect("the scalar kernel is always registered")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(len: usize) -> Vec<f64> {
        (0..len)
            .map(|i| ((i * 7919) % 1013) as f64 * 0.5 - 200.0)
            .collect()
    }

    #[test]
    fn every_available_kernel_agrees_with_scalar() {
        let scalar = all().find(|k| k.name() == "scalar").unwrap();
        for len in [0, 1, 3, 4, 7, 8, 15, 16, 17, 1000, 4099] {
            let values = sample(len);
            for kernel in all().filter(|k| k.available()) {
                let (expected, got) = (scalar.sum(&values), kernel.sum(&values));
                assert!((expected - got).abs() < 1e-6, "{} sum {len}", kernel.name());
                assert_eq!(
                    scalar.min_max(&values),
                    kernel.min_max(&values),
                    "{} {len}",
                    kernel.name()
                );
            }
        }
    }

    #[test]
    fn every_available_kernel_bins_like_scalar() {
        let scalar = all().find(|k| k.name() == "scalar").unwrap();
        for len in [0, 1, 3, 4, 5, 9, 1000, 4099] {
            let values = sample(len);
            let (min, max) = scalar.min_max(&values);
            for bins in [1, 7, 64] {
                let scale = bins as f64 / (max - min).max(f64::MIN_POSITIVE);
                let mut expected = vec![0u32; bins];
                scalar.bin(&values, min, scale, &mut expected);
                assert_eq!(expected.iter().sum::<u32>() as usize, len);
                for kernel in all().filter(|k| k.available()) {
                    let mut got = vec![0u32; bins];
                    kernel.bin(&values, min, scale, &mut got);
                    assert_eq!(got, expected, "{} {len} {bins}", kernel.name());
                }
            }
        }
    }

    #[test]
    fn picks_the_highest_ranked_available_kernel() {
        let best = best();
        assert!(best.available());
        assert!(all()
            .filter(|k| k.available())
            .all(|k| k.rank() <= best.rank()));
    }
}
