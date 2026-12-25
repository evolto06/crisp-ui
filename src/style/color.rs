//! Color math in OKLCH, where equal steps in lightness look equal for every hue.

use gpui::{Hsla, Rgba};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Oklch {
    /// From 0 (black) to 1 (white).
    pub lightness: f32,
    /// From 0 (gray) to about 0.3 (the most vivid colors a screen can show).
    pub chroma: f32,
    /// In radians.
    pub hue: f32,
}

impl Oklch {
    pub(crate) fn with_lightness(self, lightness: f32) -> Self {
        Self {
            lightness: lightness.clamp(0., 1.),
            ..self
        }
    }

    pub(crate) fn lighter(self, amount: f32) -> Self {
        self.with_lightness(self.lightness + amount)
    }

    pub(crate) fn darker(self, amount: f32) -> Self {
        self.lighter(-amount)
    }

    pub(crate) fn with_max_chroma(self, max: f32) -> Self {
        Self {
            chroma: self.chroma.min(max),
            ..self
        }
    }

    /// Moves the lightness as little as possible, in the direction of `step`,
    /// until `accept` is true for the color. Ends at black or white if it never is.
    pub(crate) fn adjust_until(mut self, step: f32, accept: impl Fn(Self) -> bool) -> Self {
        while !accept(self) {
            let next = self.lighter(step);
            if next.lightness == self.lightness {
                break;
            }
            self = next;
        }
        self
    }

    fn to_linear_rgb(self) -> [f32; 3] {
        let (sin, cos) = self.hue.sin_cos();
        let (a, b) = (self.chroma * cos, self.chroma * sin);
        let l = (self.lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (self.lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (self.lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    }
}

impl From<Hsla> for Oklch {
    fn from(color: Hsla) -> Self {
        let [r, g, b] = linear_rgb(color);
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        let lightness = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
        let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
        let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
        Self {
            lightness,
            chroma: a.hypot(b),
            hue: b.atan2(a),
        }
    }
}

impl From<Oklch> for Hsla {
    fn from(mut color: Oklch) -> Self {
        // Screens can't show vivid colors at every lightness. Fade those rather
        // than clip them, because clipping changes the hue.
        let in_range = |rgb: [f32; 3]| rgb.iter().all(|c| (-0.001..=1.001).contains(c));
        while color.chroma > 0. && !in_range(color.to_linear_rgb()) {
            color.chroma = (color.chroma - 0.004).max(0.);
        }
        let [r, g, b] = color.to_linear_rgb().map(|c| {
            let c = c.clamp(0., 1.);
            if c <= 0.003_130_8 {
                12.92 * c
            } else {
                1.055 * c.powf(1. / 2.4) - 0.055
            }
        });
        Rgba { r, g, b, a: 1. }.into()
    }
}

fn linear_rgb(color: Hsla) -> [f32; 3] {
    let Rgba { r, g, b, .. } = color.into();
    [r, g, b].map(|c| {
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// The WCAG contrast ratio of two opaque colors, from 1 to 21.
pub(crate) fn contrast(a: impl Into<Hsla>, b: impl Into<Hsla>) -> f32 {
    let luminance = |color: Hsla| {
        let [r, g, b] = linear_rgb(color);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a.into()), luminance(b.into()));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
