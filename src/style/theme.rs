use std::f32::consts::TAU;

use gpui::{
    App, Background, BoxShadow, FontWeight, Global, Hsla, Pixels, SharedString, WindowAppearance,
    black, linear_color_stop, linear_gradient, px, rgb, transparent_black, white,
};

use crate::{
    Corners, RadiusScale, Space,
    style::color::{Oklch, contrast},
};

/// The least contrast between text and its background, and between the outline
/// or focus ring of a control and what is around it.
const MIN_CONTRAST: f32 = 4.5;

/// The base colors a designer chooses. [`Theme::new`] works out every other
/// color from these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The brand color: main buttons, selections and the focus ring.
    pub accent: Hsla,
    /// The tint of backgrounds, borders and text. Only its hue and a little of
    /// its strength are used, so a vivid color gives a subtle tint.
    pub neutral: Hsla,
    /// Actions that destroy something, and errors.
    pub danger: Hsla,
    /// Things that went well.
    pub success: Hsla,
    /// Things that need attention but still work.
    pub warning: Hsla,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            accent: rgb(0x2f4fe0).into(),
            neutral: rgb(0x5b6478).into(),
            danger: rgb(0xc8322b).into(),
            success: rgb(0x1f8a4c).into(),
            warning: rgb(0xc77700).into(),
        }
    }
}

/// Whether the theme is drawn on a light or dark background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Dark text on light surfaces.
    Light,
    /// Light text on dark surfaces.
    Dark,
}

impl From<WindowAppearance> for Mode {
    fn from(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::Light,
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::Dark,
        }
    }
}

/// The colors of a raised control, which is lit from above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    /// Top stop of the resting vertical gradient.
    pub top: Hsla,
    /// Bottom stop of the resting vertical gradient.
    pub bottom: Hsla,
    /// Top stop of the hovered vertical gradient.
    pub hover_top: Hsla,
    /// Bottom stop of the hovered vertical gradient.
    pub hover_bottom: Hsla,
    /// Flat fill while the control is pressed.
    pub pressed: Hsla,
    /// Outer border color.
    pub border: Hsla,
    /// The bright line along the top edge.
    pub highlight: Hsla,
    /// The soft shadow below the control.
    pub glow: Hsla,
    /// Foreground color for labels and icons on this fill.
    pub text: Hsla,
}

impl Fill {
    pub(crate) fn background(&self) -> Background {
        vertical_gradient(self.top, self.bottom)
    }

    pub(crate) fn hover_background(&self) -> Background {
        vertical_gradient(self.hover_top, self.hover_bottom)
    }
}

/// The meaning of a color in a [`Tag`](crate::Tag), [`Alert`](crate::Alert) or
/// [`Notification`](crate::Notification).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// Neutral status without semantic emphasis.
    #[default]
    Neutral,
    /// Highlighted with the theme's accent color.
    Accent,
    /// Positive or completed state.
    Success,
    /// Caution or attention needed.
    Warning,
    /// Error or destructive state.
    Danger,
}

/// A soft background in one hue, and what goes on top of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneColors {
    /// Soft tinted background.
    pub background: Hsla,
    /// Border matching the tone hue.
    pub border: Hsla,
    /// Icons and short text. Longer text uses the theme's normal text color.
    pub text: Hsla,
}

/// The proportions of a button. The `em` values are multiples of its font size,
/// so a button grows with its text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonTokens {
    /// Label font size.
    pub font_size: Pixels,
    /// Label font weight.
    pub font_weight: FontWeight,
    /// The least line height. It grows to the next step of the spacing grid.
    pub line_height_em: f32,
    /// Above and below the label, before it snaps to the spacing grid.
    pub padding_y_em: f32,
    /// The padding beside the label, as a multiple of the one above it.
    pub padding_ratio: f32,
}

impl ButtonTokens {
    pub(crate) fn line_height(&self) -> Pixels {
        Space::fitting(self.font_size * self.line_height_em).px()
    }

    /// Beside, and above and below the label.
    pub(crate) fn padding(&self) -> (Space, Space) {
        let y = Space::nearest(self.font_size * self.padding_y_em);
        (Space::nearest(y.px() * self.padding_ratio), y)
    }
}

impl Default for ButtonTokens {
    fn default() -> Self {
        Self {
            font_size: px(14.),
            font_weight: FontWeight::MEDIUM,
            line_height_em: 1.5,
            padding_y_em: 0.75,
            padding_ratio: 2.,
        }
    }
}

/// Between the outer edge of a surface and its content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfacePadding {
    /// Beside the text in a field.
    pub field: Space,
    /// In a narrow window, cards have at most 16.
    pub card: Space,
    /// Dialogs.
    pub sheet: Space,
}

impl From<Corners> for SurfacePadding {
    fn from(corners: Corners) -> Self {
        let (field, card) = match corners {
            // Without a radius, only the padding tells sizes apart.
            Corners::Sharp => (Space::S8, Space::S16),
            Corners::Soft | Corners::Round => (Space::S16, Space::S24),
        };
        Self {
            field,
            card,
            sheet: Space::S24,
        }
    }
}

/// The size of a kind of text. The line height is on the spacing grid, so that
/// what comes below the text is too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// Font size in pixels.
    pub size: Pixels,
    /// Line height snapped to the spacing grid.
    pub line_height: Space,
}

/// The size of the ring around the control that has the keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusRing {
    /// Stroke thickness of the focus ring.
    pub width: Pixels,
    /// Between the control and the ring.
    pub gap: Pixels,
}

impl Default for FocusRing {
    fn default() -> Self {
        Self {
            width: px(2.),
            gap: px(2.),
        }
    }
}

/// Everything that components need to draw themselves.
///
/// Components have no colors of their own, so a new theme restyles the whole
/// application. Usually only the [`Palette`] needs to change:
///
/// ```
/// use crisp_ui::{Mode, Palette, Theme};
///
/// let palette = Palette {
///     accent: gpui::rgb(0x0b7a75).into(),
///     ..Palette::default()
/// };
/// let mut theme = Theme::new(palette, Mode::Light);
/// // Any single value can still be replaced.
/// theme.radius.control = gpui::px(6.);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Base colors this theme was derived from.
    pub palette: Palette,
    /// Whether this is a light or dark theme.
    pub mode: Mode,
    /// The window background.
    pub background: Hsla,
    /// Cards and other panels on top of the background.
    pub surface: Hsla,
    /// Decorative hairline border around surfaces and dividers.
    pub border: Hsla,
    /// Primary text color.
    pub text: Hsla,
    /// Labels and other text that supports the main text.
    pub text_muted: Hsla,
    /// Text in the accent color, such as the selected segment.
    pub text_accent: Hsla,
    /// Error messages and the outline of a field with an error.
    pub text_danger: Hsla,
    /// The outline of controls that would be invisible without it, such as a
    /// text field or an empty checkbox.
    pub control_border: Hsla,
    /// The background of text fields and empty checkboxes.
    pub field: Hsla,
    /// Behind selected text.
    pub text_selection: Hsla,
    /// The recessed track of controls such as [`SegmentedControl`](crate::SegmentedControl).
    pub track: Hsla,
    /// Behind a control without a background of its own while it is hovered.
    pub hover: Hsla,
    /// Color of the keyboard focus ring.
    pub focus_ring: Hsla,
    /// Colors for primary buttons and active controls.
    pub primary: Fill,
    /// Colors for secondary buttons and neutral raised controls.
    pub secondary: Fill,
    /// Colors for destructive buttons.
    pub danger: Fill,
    /// A button that can't be used now. It has no shadow or gradient, but its
    /// text stays readable.
    pub disabled: Fill,
    /// In the order of [`Tone`]. Read them with [`Theme::tone`].
    tones: [ToneColors; 5],
    /// The colors of the data in charts, in the order in which they are used.
    /// The first one is the accent color. Neighbors are also easy to tell apart
    /// for people with a color vision deficiency.
    pub series: [Hsla; 8],
    /// Typography and padding metrics for buttons.
    pub button: ButtonTokens,
    /// Change it with [`Theme::with_corners`].
    pub corners: Corners,
    /// Corner radii derived from `corners`.
    pub radius: RadiusScale,
    /// Inner surface padding derived from `corners`.
    pub padding: SurfacePadding,
    /// Thickness and offset of the focus ring.
    pub focus_ring_size: FocusRing,
    /// The least height and width of everything that can be clicked or tapped.
    pub min_target: Pixels,
    /// Standard stroke width for borders.
    pub border_width: Pixels,
    /// Labels, fields and everything else without a style of its own.
    pub body: TextStyle,
    /// Hints, errors and tooltips.
    pub small: TextStyle,
    /// The title of a dialog.
    pub title: TextStyle,
    /// Default UI font family name.
    pub font_family: SharedString,
}

impl Global for Theme {}

impl Theme {
    /// Derives a theme from `palette`.
    ///
    /// Text always gets a contrast of at least 4.5 to 1. To reach that, an
    /// accent or danger color may be drawn slightly lighter or darker than the
    /// one in the palette.
    pub fn new(palette: Palette, mode: Mode) -> Self {
        let neutral = Oklch::from(palette.neutral);
        let tint = |lightness: f32, max_chroma: f32| -> Hsla {
            neutral
                .with_max_chroma(max_chroma)
                .with_lightness(lightness)
                .into()
        };

        let (background, surface, border, track, hover, text) = match mode {
            Mode::Light => (
                tint(0.935, 0.012),
                white(),
                tint(0.885, 0.014),
                tint(0.91, 0.013),
                tint(0.96, 0.008),
                tint(0.22, 0.035),
            ),
            Mode::Dark => (
                tint(0.19, 0.018),
                tint(0.24, 0.022),
                tint(0.35, 0.025),
                tint(0.14, 0.016),
                tint(0.29, 0.025),
                tint(0.95, 0.010),
            ),
        };

        // Moves a color away from the backgrounds until it is readable on all of them.
        let step = match mode {
            Mode::Light => -0.005,
            Mode::Dark => 0.005,
        };
        let readable = |color: Oklch, on: &[Hsla], ratio: f32| -> Hsla {
            color
                .adjust_until(step, |color| {
                    on.iter().all(|on| contrast(color, *on) >= ratio)
                })
                .into()
        };

        let secondary = match mode {
            Mode::Light => Fill {
                top: white(),
                bottom: tint(0.97, 0.008),
                hover_top: tint(0.975, 0.006),
                hover_bottom: tint(0.945, 0.010),
                pressed: tint(0.91, 0.012),
                border,
                highlight: white(),
                glow: black().opacity(0.08),
                text,
            },
            Mode::Dark => Fill {
                top: tint(0.33, 0.028),
                bottom: tint(0.285, 0.026),
                hover_top: tint(0.37, 0.030),
                hover_bottom: tint(0.325, 0.028),
                pressed: tint(0.25, 0.025),
                border: tint(0.42, 0.030),
                highlight: white().opacity(0.09),
                glow: black().opacity(0.25),
                text,
            },
        };

        let accent = Oklch::from(palette.accent);
        let field = match mode {
            Mode::Light => white(),
            Mode::Dark => tint(0.19, 0.018),
        };
        let muted_start = neutral.with_max_chroma(0.03).with_lightness(match mode {
            Mode::Light => 0.51,
            Mode::Dark => 0.74,
        });

        let text_muted = readable(
            muted_start,
            &[background, surface, track, field],
            MIN_CONTRAST,
        );
        let control_border = readable(
            neutral.with_max_chroma(0.025).with_lightness(match mode {
                Mode::Light => 0.7,
                Mode::Dark => 0.45,
            }),
            &[background, surface, field],
            MIN_CONTRAST,
        );
        let secondary = Fill {
            border: control_border,
            ..secondary
        };

        let tones = [
            palette.neutral,
            palette.accent,
            palette.success,
            palette.warning,
            palette.danger,
        ]
        .map(|color| {
            let color = Oklch::from(color);
            let (background, border) = match mode {
                Mode::Light => ((0.95, 0.03), (0.86, 0.06)),
                Mode::Dark => ((0.29, 0.05), (0.42, 0.07)),
            };
            let soft = |(lightness, chroma)| -> Hsla {
                color
                    .with_max_chroma(chroma)
                    .with_lightness(lightness)
                    .into()
            };
            let background = soft(background);
            ToneColors {
                background,
                border: soft(border),
                text: readable(color, &[background, surface], MIN_CONTRAST),
            }
        });

        Self {
            palette,
            mode,
            background,
            surface,
            border,
            text,
            text_muted,
            text_accent: readable(
                accent,
                &[surface, secondary.top, secondary.bottom],
                MIN_CONTRAST,
            ),
            text_danger: readable(
                Oklch::from(palette.danger),
                &[background, surface],
                MIN_CONTRAST,
            ),
            control_border,
            field,
            text_selection: Hsla::from(accent).opacity(0.25),
            track,
            hover,
            focus_ring: readable(accent, &[background, surface], MIN_CONTRAST),
            primary: vivid_fill(accent, background, surface, step),
            danger: vivid_fill(Oklch::from(palette.danger), background, surface, step),
            secondary,
            disabled: Fill {
                top: track,
                bottom: track,
                hover_top: track,
                hover_bottom: track,
                pressed: track,
                border: control_border,
                highlight: transparent_black(),
                glow: transparent_black(),
                text: text_muted,
            },
            tones,
            series: series_colors(accent, surface, mode),
            button: ButtonTokens::default(),
            corners: Corners::default(),
            radius: Corners::default().into(),
            padding: Corners::default().into(),
            focus_ring_size: FocusRing::default(),
            min_target: px(40.),
            border_width: px(1.),
            body: TextStyle {
                size: px(14.),
                line_height: Space::S24,
            },
            small: TextStyle {
                size: px(13.),
                line_height: Space::S16,
            },
            title: TextStyle {
                size: px(18.),
                line_height: Space::S24,
            },
            font_family: "IBM Plex Sans".into(),
        }
    }

    /// Returns the background, border, and foreground colors for `tone`.
    pub fn tone(&self, tone: Tone) -> ToneColors {
        self.tones[tone as usize]
    }

    /// The color of a series in a chart. After the last one, all are gray, because
    /// people can't tell more colors apart.
    pub fn series(&self, index: usize) -> Hsla {
        self.series.get(index).copied().unwrap_or(self.text_muted)
    }

    /// Uses one family of corners everywhere. The default is [`Corners::Soft`].
    ///
    /// This replaces the values in `radius` and `padding`.
    pub fn with_corners(mut self, corners: Corners) -> Self {
        self.corners = corners;
        self.radius = corners.into();
        self.padding = corners.into();
        self
    }

    /// The current theme. Panics if [`init`](crate::init) has not been called.
    pub fn get(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// Makes this the current theme and redraws every window with it.
    pub fn apply(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }

    pub(crate) fn card_shadows(&self) -> Vec<BoxShadow> {
        let strength = match self.mode {
            Mode::Light => 1.,
            Mode::Dark => 3.,
        };
        let shade: Hsla = Oklch::from(self.palette.neutral)
            .with_max_chroma(0.05)
            .with_lightness(match self.mode {
                Mode::Light => 0.28,
                Mode::Dark => 0.05,
            })
            .into();
        let layer = |y: f32, blur: f32, opacity: f32| {
            BoxShadow::new(px(0.), px(y), shade.opacity(opacity * strength)).blur_radius(px(blur))
        };
        let mut shadows = match self.corners {
            Corners::Sharp => vec![layer(1., 0., 0.12), layer(4., 4., 0.12)],
            Corners::Soft | Corners::Round => vec![
                layer(1., 2., 0.12),
                layer(6., 14., 0.08),
                layer(18., 36., 0.10),
            ],
        };
        if self.mode == Mode::Dark {
            // Shadows barely show on a dark background, so light the top edge as well.
            shadows.push(BoxShadow::new(px(0.), px(1.), white().opacity(0.07)).inset());
        }
        shadows
    }

    /// The shadows of a raised control.
    pub(crate) fn control_shadows(&self, fill: &Fill) -> Vec<BoxShadow> {
        let highlight = BoxShadow::new(px(0.), px(1.), fill.highlight).inset();
        match self.corners {
            Corners::Sharp => vec![
                highlight,
                BoxShadow::new(px(0.), px(2.), black().opacity(0.14)),
            ],
            Corners::Soft | Corners::Round => vec![
                highlight,
                BoxShadow::new(px(0.), px(1.), black().opacity(0.14)).blur_radius(px(2.)),
                BoxShadow::new(px(0.), px(4.), fill.glow).blur_radius(px(12.)),
            ],
        }
    }
}

/// A fill in a palette color, with text that is readable on all of it.
fn vivid_fill(color: Oklch, background: Hsla, surface: Hsla, away_from_surface: f32) -> Fill {
    let base = color.adjust_until(away_from_surface, |color| contrast(color, surface) >= 1.5);
    // The lightest and the darkest color that text can sit on.
    let shades = |base: Oklch| [base.lighter(0.06), base.darker(0.06)];
    let lowest_contrast = |base: Oklch, text: Hsla| {
        shades(base)
            .into_iter()
            .map(|shade| contrast(shade, text))
            .fold(f32::INFINITY, f32::min)
    };

    let dark_text: Hsla = color.with_max_chroma(0.04).with_lightness(0.16).into();
    // White text on a darker fill, or dark text on a lighter one, whichever
    // changes the color less.
    let white_base = base.adjust_until(-0.005, |base| {
        lowest_contrast(base, white()) >= MIN_CONTRAST
    });
    let dark_base = base.adjust_until(0.005, |base| {
        lowest_contrast(base, dark_text) >= MIN_CONTRAST
    });
    let white_is_closer =
        base.lightness - white_base.lightness <= dark_base.lightness - base.lightness;
    let (base, text) = if white_is_closer {
        (white_base, white())
    } else {
        (dark_base, dark_text)
    };

    let [lightest, darkest] = shades(base);
    Fill {
        top: base.lighter(0.035).into(),
        bottom: base.darker(0.035).into(),
        hover_top: lightest.into(),
        hover_bottom: base.lighter(0.005).into(),
        pressed: darkest.into(),
        border: base
            .darker(0.12)
            .adjust_until(away_from_surface, |border| {
                contrast(border, surface) >= MIN_CONTRAST
                    && contrast(border, background) >= MIN_CONTRAST
            })
            .into(),
        highlight: white().opacity(0.35),
        glow: Hsla::from(base).opacity(0.32),
        text,
    }
}

/// The accent color takes the place of the closest color in a circle of eight.
/// The others follow in their order, which was picked so that neighbors differ
/// in more than their hue.
fn series_colors(accent: Oklch, surface: Hsla, mode: Mode) -> [Hsla; 8] {
    let (circle, least_lightness, step) = match mode {
        Mode::Light => (
            [
                0x257de0, 0xf47230, 0x00b894, 0xf2a600, 0xee7fac, 0x008a17, 0x6a4ce2, 0xec4647,
            ],
            0.44,
            -0.005,
        ),
        Mode::Dark => (
            [
                0x338ced, 0xe76624, 0x00a888, 0xd28e05, 0xe24d8b, 0x0aac23, 0x9887ef, 0xeb6263,
            ],
            0.6,
            0.005,
        ),
    };
    let circle = circle.map(|color| Oklch::from(Hsla::from(rgb(color))));
    let distance = |color: Oklch| {
        let turn = (color.hue - accent.hue).rem_euclid(TAU);
        turn.min(TAU - turn)
    };
    let is_gray = accent.chroma < 0.04;
    let closest = (0..circle.len())
        .filter(|_| !is_gray)
        .min_by(|a, b| distance(circle[*a]).total_cmp(&distance(circle[*b])))
        .unwrap_or(0);
    std::array::from_fn(|index| {
        let color = if index == 0 {
            accent.with_lightness(accent.lightness.max(least_lightness))
        } else {
            circle[(closest + index) % circle.len()]
        };
        color
            .adjust_until(step, |color| contrast(color, surface) >= 3.)
            .into()
    })
}

fn vertical_gradient(top: Hsla, bottom: Hsla) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(top, 0.),
        linear_color_stop(bottom, 1.),
    )
}

#[cfg(test)]
mod tests {
    use gpui::hsla;

    use super::*;

    #[test]
    fn default_accent_is_kept() {
        let palette = Palette::default();
        let base = Oklch::from(palette.accent);
        let primary = Theme::new(palette, Mode::Light).primary;
        let expected: Hsla = base.lighter(0.035).into();
        assert!(contrast(primary.top, expected) < 1.1);
        assert_eq!(primary.text, white());
    }

    #[test]
    fn text_is_readable_for_any_palette() {
        for mode in [Mode::Light, Mode::Dark] {
            for hue in 0..24 {
                for saturation in [0., 0.5, 1.] {
                    for lightness in [0., 0.2, 0.4, 0.5, 0.6, 0.8, 1.] {
                        let color = hsla(hue as f32 / 24., saturation, lightness, 1.);
                        let theme = Theme::new(
                            Palette {
                                accent: color,
                                neutral: color,
                                danger: color,
                                success: color,
                                warning: color,
                            },
                            mode,
                        );
                        assert_readable(&theme);
                    }
                }
            }
        }
    }

    fn assert_readable(theme: &Theme) {
        let mut pairs = vec![
            ("focus ring", theme.focus_ring, theme.background, 4.5),
            ("focus ring", theme.focus_ring, theme.surface, 4.5),
            ("outline", theme.control_border, theme.field, 4.5),
            ("outline", theme.control_border, theme.surface, 4.5),
            ("outline", theme.control_border, theme.background, 4.5),
            ("text in a field", theme.text, theme.field, 4.5),
            ("placeholder", theme.text_muted, theme.field, 4.5),
            ("error", theme.text_danger, theme.surface, 4.5),
            ("error", theme.text_danger, theme.background, 4.5),
            ("accent", theme.text_accent, theme.secondary.top, 4.5),
            ("accent", theme.text_accent, theme.secondary.bottom, 4.5),
        ];
        for tone in theme.tones {
            pairs.push(("tone", tone.text, tone.background, 4.5));
            pairs.push(("tone", tone.text, theme.surface, 4.5));
            pairs.push(("text on a tone", theme.text, tone.background, 4.5));
        }
        for text in [theme.text, theme.text_muted] {
            for on in [theme.background, theme.surface, theme.track] {
                pairs.push(("text", text, on, 4.5));
            }
        }
        for on in [theme.hover, theme.border] {
            // A ghost button that is hovered or pressed.
            pairs.push(("text on a ghost button", theme.text, on, 4.5));
        }
        for fill in [theme.primary, theme.secondary, theme.danger, theme.disabled] {
            for on in [theme.background, theme.surface] {
                pairs.push(("button border", fill.border, on, 4.5));
            }
            for on in [
                fill.top,
                fill.bottom,
                fill.hover_top,
                fill.hover_bottom,
                fill.pressed,
            ] {
                pairs.push(("fill", fill.text, on, 4.5));
            }
        }
        for color in theme.series {
            pairs.push(("series", color, theme.surface, 3.));
        }
        for (name, color, on, minimum) in pairs {
            let ratio = contrast(color, on);
            // Allows for rounding in the conversion between color formats.
            assert!(
                ratio >= minimum - 0.02,
                "{name}: {ratio} for {:?} in {:?}",
                theme.palette,
                theme.mode
            );
        }
    }
}
