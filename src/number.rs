//! Numbers that move in steps.

/// The decimals that are needed to write every multiple of `step`.
fn decimals(step: f64) -> usize {
    (0..6)
        .find(|decimals| {
            let scaled = step * 10_f64.powi(*decimals);
            (scaled - scaled.round()).abs() < 1e-6
        })
        .unwrap_or(6) as usize
}

pub(crate) fn format(value: f64, step: f64) -> String {
    let text = format!("{value:.*}", decimals(step));
    // Rounding can leave a minus sign on a zero.
    if text.parse() == Ok(0.) {
        text.trim_start_matches('-').into()
    } else {
        text
    }
}

/// The multiple of `step` from `min` that is closest to `value`.
pub(crate) fn snap(value: f64, [min, max]: [f64; 2], step: f64) -> f64 {
    let steps = ((value - min) / step).round();
    let snapped = min + steps * step;
    let clean: f64 = format(snapped, step).parse().unwrap_or(snapped);
    clean.max(min).min(max)
}
