// t.tempo und t.ziel in m/s, t.temperatur in Grad.
use crate::*;

fn kuehl(t: &Triebwerk) -> bool {
    t.temperatur < 900.0
}

pub fn schub(t: &Triebwerk) -> f64 {
    if t.tempo < t.ziel && kuehl(t) { 1.0 } else { 0.0 }
}
