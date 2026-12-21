use std::arch::x86_64::{
    __m128i, __m256d, _mm256_add_pd, _mm256_cvttpd_epi32, _mm256_loadu_pd, _mm256_max_pd,
    _mm256_min_pd, _mm256_mul_pd, _mm256_set1_pd, _mm256_setzero_pd, _mm256_storeu_pd,
    _mm256_sub_pd, _mm_storeu_si128,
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

#[target_feature(enable = "avx")]
unsafe fn bin_avx(values: &[f64], min: f64, scale: f64, counts: &mut [u32]) {
    let chunks = values.chunks_exact(LANES);
    scalar::bin(chunks.remainder(), min, scale, counts);
    let (low, factor, zero, top) = (
        _mm256_set1_pd(min),
        _mm256_set1_pd(scale),
        _mm256_setzero_pd(),
        _mm256_set1_pd((counts.len() - 1) as f64),
    );
    let mut slots = [0i32; LANES];
    for chunk in chunks {
        let scaled = _mm256_mul_pd(_mm256_sub_pd(_mm256_loadu_pd(chunk.as_ptr()), low), factor);
        let clamped = _mm256_min_pd(_mm256_max_pd(scaled, zero), top);
        _mm_storeu_si128(
            slots.as_mut_ptr().cast::<__m128i>(),
            _mm256_cvttpd_epi32(clamped),
        );
        slots.iter().for_each(|slot| counts[*slot as usize] += 1);
    }
}

fn sum(values: &[f64]) -> f64 {
    unsafe { sum_avx(values) }
}

fn min_max(values: &[f64]) -> (f64, f64) {
    unsafe { min_max_avx(values) }
}

fn bin(values: &[f64], min: f64, scale: f64, counts: &mut [u32]) {
    unsafe { bin_avx(values, min, scale, counts) }
}

inventory::submit! { Kernel("avx", 2, detected, sum, min_max, bin) }
