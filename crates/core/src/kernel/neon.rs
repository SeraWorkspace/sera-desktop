use std::arch::aarch64::{
    vaddq_f64, vaddvq_f64, vdupq_n_f64, vld1q_f64, vmaxq_f64, vmaxvq_f64, vminq_f64, vminvq_f64,
};

use super::{scalar, Kernel};

const LANES: usize = 2;

fn always() -> bool {
    true
}

fn sum(values: &[f64]) -> f64 {
    let chunks = values.chunks_exact(LANES * 2);
    let tail = scalar::sum(chunks.remainder());
    unsafe {
        let (mut a, mut b) = (vdupq_n_f64(0.0), vdupq_n_f64(0.0));
        for chunk in chunks {
            a = vaddq_f64(a, vld1q_f64(chunk.as_ptr()));
            b = vaddq_f64(b, vld1q_f64(chunk.as_ptr().add(LANES)));
        }
        vaddvq_f64(vaddq_f64(a, b)) + tail
    }
}

fn min_max(values: &[f64]) -> (f64, f64) {
    let chunks = values.chunks_exact(LANES);
    let (tail_lo, tail_hi) = scalar::min_max(chunks.remainder());
    unsafe {
        let (mut lo, mut hi) = (vdupq_n_f64(f64::INFINITY), vdupq_n_f64(f64::NEG_INFINITY));
        for chunk in chunks {
            let v = vld1q_f64(chunk.as_ptr());
            lo = vminq_f64(lo, v);
            hi = vmaxq_f64(hi, v);
        }
        (vminvq_f64(lo).min(tail_lo), vmaxvq_f64(hi).max(tail_hi))
    }
}

inventory::submit! { Kernel("neon", 2, always, sum, min_max) }
