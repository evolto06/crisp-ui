//! Every kind and state of a button. Run it with `cargo run --example buttons`.

// Without this, Windows opens a console next to the window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{
    AnyElement, App, Bounds, Context, FontWeight, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, size,
};
use rust_ui_library::{
    Button, ButtonShape, ButtonVariant, Card, Columns, Mode, Page, Palette, SegmentedControl,
    Space, Theme, Toolbar,
};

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
                        (mode == Mode::Dark) as usize,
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
    gpui_platform::application().run(|cx: &mut App| {
        rust_ui_library::init(cx);

        let bounds = Bounds::centered(None, size(px(960.), px(640.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(320.), px(400.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Buttons".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Buttons { is_saving: false }),
        )
        .detach_and_log_err(cx);

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
