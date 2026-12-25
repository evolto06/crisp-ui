//! Every kind and state of a button. Run it with `cargo run --example buttons`.

// Without this, Windows opens a console next to the window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "common/mod.rs"]
mod common;

use crisp_ui::{
    Button, ButtonShape, ButtonVariant, Card, Columns, Mode, Page, Palette, SegmentedControl,
    Space, Theme, Toolbar,
};
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px};

const VARIANTS: [(&str, ButtonVariant); 4] = [
    ("Primary", ButtonVariant::Primary),
    ("Secondary", ButtonVariant::Secondary),
    ("Danger", ButtonVariant::Danger),
    ("Ghost", ButtonVariant::Ghost),
];

struct Buttons {
    is_saving: bool,
}

impl Render for Buttons {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = Theme::get(cx).mode;
        let states = VARIANTS.map(|(name, variant)| {
            let button =
                |state: &'static str| Button::new((name, state.len()), state).variant(variant);
            row(
                name,
                [
                    button("Default").into_any_element(),
                    button("Loading…").loading(true).into_any_element(),
                    button("Not available").disabled(true).into_any_element(),
                ],
            )
        });
        let pills = VARIANTS.map(|(name, variant)| {
            Button::new(name, name)
                .variant(variant)
                .shape(ButtonShape::Pill)
                .into_any_element()
        });

        Page::new()
            .max_width(px(960.))
            .child(
                div().flex().child(
                    SegmentedControl::new(
                        "mode",
                        "Appearance",
                        ["Light", "Dark"],
                        usize::from(mode == Mode::Dark),
                    )
                    .on_change(|index, _, cx| {
                        let mode = if index == 1 { Mode::Dark } else { Mode::Light };
                        Theme::new(Palette::default(), mode).apply(cx);
                    }),
                ),
            )
            .child(Card::new().child(Columns::new(px(384.)).gap(Space::S32).children(states)))
            .child(row("Pills", pills))
            .child(row(
                "In a toolbar",
                [Toolbar::new("toolbar", "Team")
                    .child(
                        Button::new("save", "Save team")
                            .variant(ButtonVariant::Primary)
                            .loading(self.is_saving)
                            .tooltip("Click to see it load")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.is_saving = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("stop", "Stop saving")
                            .disabled(!self.is_saving)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.is_saving = false;
                                cx.notify();
                            })),
                    )
                    .child(Button::new("more", "More").variant(ButtonVariant::Ghost))
                    .into_any_element()],
            ))
    }
}

fn row(label: &'static str, items: impl IntoIterator<Item = AnyElement>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(Space::S8)
        .child(div().font_weight(FontWeight::MEDIUM).child(label))
        .child(div().flex().flex_wrap().gap(Space::S8).children(items))
}

fn main() {
    common::run_window("Buttons", 960., 640., |_, cx| {
        cx.new(|_| Buttons { is_saving: false })
    });
}
