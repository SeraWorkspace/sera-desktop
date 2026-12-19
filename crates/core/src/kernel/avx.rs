use std::arch::x86_64::{
    __m256d, _mm256_add_pd, _mm256_loadu_pd, _mm256_max_pd, _mm256_min_pd, _mm256_set1_pd,
    _mm256_setzero_pd, _mm256_storeu_pd,
};

use super::{scalar, Kernel};

const LANES: usize = 4;

fn detected() -> bool {
    std::arch::is_x86_feature_detected!("avx")
}

fn lanes(vector: __m256d) -> [f64; LANES] {
    let mut out = [0.0; LANES];
    unsafe { _mm256_storeu_pd(out.as_mut_ptr(), vector) };
    out
}

#[target_feature(enable = "avx")]
unsafe fn sum_avx(values: &[f64]) -> f64 {
    let chunks = values.chunks_exact(LANES * 2);
    let tail = scalar::sum(chunks.remainder());
    let (mut a, mut b) = (_mm256_setzero_pd(), _mm256_setzero_pd());
    for chunk in chunks {
        a = _mm256_add_pd(a, _mm256_loadu_pd(chunk.as_ptr()));
        b = _mm256_add_pd(b, _mm256_loadu_pd(chunk.as_ptr().add(LANES)));
    }
    lanes(_mm256_add_pd(a, b)).iter().sum::<f64>() + tail
}

#[target_feature(enable = "avx")]
unsafe fn min_max_avx(values: &[f64]) -> (f64, f64) {
    let chunks = values.chunks_exact(LANES);
    let (tail_lo, tail_hi) = scalar::min_max(chunks.remainder());
    let (mut lo, mut hi) = (
        _mm256_set1_pd(f64::INFINITY),
        _mm256_set1_pd(f64::NEG_INFINITY),
    );
    for chunk in chunks {
        let v = _mm256_loadu_pd(chunk.as_ptr());
        lo = _mm256_min_pd(lo, v);
        hi = _mm256_max_pd(hi, v);
    }
    let (lo, hi) = (scalar::min_max(&lanes(lo)).0, scalar::min_max(&lanes(hi)).1);
    (lo.min(tail_lo), hi.max(tail_hi))
}

fn sum(values: &[f64]) -> f64 {
    unsafe { sum_avx(values) }
}

fn min_max(values: &[f64]) -> (f64, f64) {
    unsafe { min_max_avx(values) }
}

inventory::submit! { Kernel("avx", 2, detected, sum, min_max) }
