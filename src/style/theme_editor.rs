use std::time::Duration;

use gpui::{ClipboardItem, Context, Entity, Hsla, Subscription, Window, div, prelude::*, px, rgb};

use crate::{
    Button, ColorPicker, ColorPickerEvent, Columns, Corners, Icon, Mode, Palette, SegmentedControl,
    Select, Space, Theme, inputs::color_picker::to_hex,
};

/// Palettes to start from: the accent and the neutral color.
const PRESETS: [(&str, u32, u32); 6] = [
    ("Blue", 0x2f4fe0, 0x5b6478),
    ("Teal", 0x0b7a75, 0x55717a),
    ("Forest", 0x2f7d32, 0x66705f),
    ("Amber", 0xb45f06, 0x7a6a55),
    ("Rose", 0xc2416b, 0x7a5f6a),
    ("Violet", 0x6d28d9, 0x68617c),
];

type GetColor = fn(&mut Palette) -> &mut Hsla;

const COLORS: [(&str, GetColor); 5] = [
    ("Accent", |palette| &mut palette.accent),
    ("Neutral", |palette| &mut palette.neutral),
    ("Danger", |palette| &mut palette.danger),
    ("Success", |palette| &mut palette.success),
    ("Warning", |palette| &mut palette.warning),
];

/// Changes the theme of the whole application while it runs, and copies the
/// result as Rust code.
///
/// Show it in your own application while you design it. It builds the theme
/// from the palette, the mode and the corners, so other values that you have
/// replaced in the [`Theme`] go back to their defaults.
///
/// ```ignore
/// let editor = cx.new(|cx| ThemeEditor::new(window, cx));
/// ```
pub struct ThemeEditor {
    colors: [Entity<ColorPicker>; 5],
    /// Whether the code was copied a moment ago.
    is_copied: bool,
    _subscriptions: Vec<Subscription>,
}

fn preset(index: usize) -> Palette {
    let (_, accent, neutral) = PRESETS[index];
    Palette {
        accent: rgb(accent).into(),
        neutral: rgb(neutral).into(),
        ..Palette::default()
    }
}

/// The Rust code that makes this theme.
fn code(theme: &Theme) -> String {
    let mut palette = theme.palette;
    let colors = COLORS.map(|(name, color)| {
        let code = to_hex(*color(&mut palette)).to_lowercase();
        format!(
            "    {}: rgb(0x{}).into(),\n",
            name.to_lowercase(),
            code.trim_start_matches('#')
        )
    });
    format!(
        "let palette = Palette {{\n{}}};\nTheme::new(palette, Mode::{:?})\n    .with_corners(Corners::{:?})\n    .apply(cx);\n",
        colors.concat(),
        theme.mode,
        theme.corners
    )
}

impl ThemeEditor {
    /// Creates an editor initialized from the current application [`Theme`].
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let palette = Theme::get(cx).palette;
        let colors = COLORS.map(|(name, color)| {
            let color = *color(&mut palette.clone());
            cx.new(|cx| ColorPicker::new(name, color, window, cx))
        });
        let mut subscriptions: Vec<_> = colors
            .iter()
            .zip(COLORS)
            .map(|(picker, (_, color))| {
                cx.subscribe(picker, move |_, picker, _: &ColorPickerEvent, cx| {
                    let mut palette = Theme::get(cx).palette;
                    *color(&mut palette) = picker.read(cx).color();
                    Self::change(cx, |theme| theme.palette = palette);
                })
            })
            .collect();
        // The application can change the theme too.
        subscriptions.push(cx.observe_global::<Theme>(|this, cx| {
            let mut palette = Theme::get(cx).palette;
            for (picker, (_, color)) in this.colors.iter().zip(COLORS) {
                let color = *color(&mut palette);
                if to_hex(picker.read(cx).color()) != to_hex(color) {
                    picker.update(cx, |picker, cx| picker.set_color(color, cx));
                }
            }
            cx.notify();
        }));
        Self {
            colors,
            is_copied: false,
            _subscriptions: subscriptions,
        }
    }

    fn change(cx: &mut Context<Self>, change: impl FnOnce(&mut Theme)) {
        let mut theme = Theme::get(cx).clone();
        change(&mut theme);
        Theme::new(theme.palette, theme.mode)
            .with_corners(theme.corners)
            .apply(cx);
    }

    fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(code(Theme::get(cx))));
        self.is_copied = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            // An error means the editor no longer exists.
            this.update(cx, |this, cx| {
                this.is_copied = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ThemeEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Theme {
            palette,
            mode,
            corners,
            ..
        } = *Theme::get(cx);
        let current = (0..PRESETS.len()).find(|index| preset(*index) == palette);
        let names = PRESETS.iter().map(|(name, ..)| *name);
        // A palette of one's own is in the list only while it is chosen.
        let names = names.chain(current.is_none().then_some("Your own"));
        div()
            .flex()
            .flex_col()
            .gap(Space::S24)
            .w_full()
            .child(
                Select::new(
                    "preset",
                    "Start from",
                    names,
                    current.unwrap_or(PRESETS.len()),
                )
                .on_change(cx.processor(|_: &mut Self, index, _, cx| {
                    if index < PRESETS.len() {
                        Self::change(cx, |theme| theme.palette = preset(index));
                    }
                })),
            )
            .child(
                Columns::new(px(144.))
                    .gap(Space::S16)
                    .children(self.colors.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(Space::S16)
                    .child(
                        SegmentedControl::new(
                            "mode",
                            "Appearance",
                            ["Light", "Dark"],
                            (mode == Mode::Dark).into(),
                        )
                        .on_change(cx.processor(
                            |_: &mut Self, index: usize, _, cx| {
                                Self::change(cx, |theme| {
                                    theme.mode = [Mode::Light, Mode::Dark][index];
                                });
                            },
                        )),
                    )
                    .child(
                        SegmentedControl::new(
                            "corners",
                            "Corners",
                            ["Soft", "Round", "Sharp"],
                            match corners {
                                Corners::Soft => 0,
                                Corners::Round => 1,
                                Corners::Sharp => 2,
                            },
                        )
                        .on_change(cx.processor(
                            |_: &mut Self, index: usize, _, cx| {
                                let corners = [Corners::Soft, Corners::Round, Corners::Sharp];
                                Self::change(cx, |theme| theme.corners = corners[index]);
                            },
                        )),
                    ),
            )
            .child(
                div().flex().child(
                    Button::new(
                        "copy",
                        if self.is_copied {
                            "Copied"
                        } else {
                            "Copy as Rust"
                        },
                    )
                    .icon(if self.is_copied {
                        Icon::Tick
                    } else {
                        Icon::Copy
                    })
                    .on_click(cx.listener(|this, _, window, cx| this.copy(window, cx))),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn follows_and_changes_the_theme(cx: &mut TestAppContext) {
        let (editor, cx) = open(cx, ThemeEditor::new);
        // The application changes the theme.
        cx.update(|_, cx| {
            Theme::new(preset(1), Mode::Dark)
                .with_corners(Corners::Sharp)
                .apply(cx);
        });
        cx.run_until_parked();
        let accent = editor.read_with(cx, |editor, _| editor.colors[0].clone());
        assert_eq!(
            accent.read_with(cx, |picker, _| to_hex(picker.color())),
            "#0B7A75"
        );

        // The user changes a color, and the rest stays.
        accent.update(cx, |picker, cx| {
            picker.set_color(rgb(0xc2416b), cx);
            cx.emit(ColorPickerEvent::Changed);
        });
        let code = cx.update(|_, cx| code(Theme::get(cx)));
        assert_eq!(
            code,
            "let palette = Palette {
    accent: rgb(0xc2416b).into(),
    neutral: rgb(0x55717a).into(),
    danger: rgb(0xc8322b).into(),
    success: rgb(0x1f8a4c).into(),
    warning: rgb(0xc77700).into(),
};
Theme::new(palette, Mode::Dark)
    .with_corners(Corners::Sharp)
    .apply(cx);
"
        );
    }
}
