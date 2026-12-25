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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_have_no_rounding_noise() {
        assert_eq!(snap(0.1 + 0.2, [0., 1.], 0.1), 0.3);
        assert_eq!(snap(7., [0., 10.], 5.), 5.);
        assert_eq!(snap(99., [0., 10.], 5.), 10.);
        assert_eq!(format(0.30000000000000004, 0.05), "0.30");
        assert_eq!(format(1200., 1.), "1200");
        assert_eq!(format(-0.001, 0.1), "0.0");
    }
}
