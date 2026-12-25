//! A damage calculator that adapts to the width of its window and can be
//! recolored while it runs. Run it with `cargo run --example calculator`.

// Without this, Windows opens a console next to the window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{
    App, Bounds, ClipboardItem, Context, Entity, FontWeight, Subscription, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use rust_ui_library::{
    Button, ButtonVariant, Card, Checkbox, Columns, Corners, Dialog, Mode, Page, Palette,
    SegmentedControl, Select, Space, Split, Switch, TextField, TextFieldEvent, Theme,
};

/// The whole application is recolored from one of these.
const BRANDS: [(&str, u32, u32); 4] = [
    // Name, accent, neutral.
    ("Blue", 0x2f4fe0, 0x5b6478),
    ("Teal", 0x0b7a75, 0x55717a),
    ("Rose", 0xc2255c, 0x7a5b66),
    ("Amber", 0xf2b01e, 0x78705b),
];

const CORNERS: [(&str, Corners); 3] = [
    ("Soft", Corners::Soft),
    ("Round", Corners::Round),
    ("Sharp", Corners::Sharp),
];

/// Name and damage multiplier.
const CARDS: [(&str, f64); 3] = [("Buster", 1.5), ("Arts", 1.0), ("Quick", 0.8)];

/// Name and damage multiplier.
const CLASSES: [(&str, f64); 14] = [
    ("Saber", 1.0),
    ("Archer", 0.95),
    ("Lancer", 1.05),
    ("Rider", 1.0),
    ("Caster", 0.9),
    ("Assassin", 0.9),
    ("Berserker", 1.1),
    ("Shielder", 1.0),
    ("Ruler", 1.1),
    ("Avenger", 1.1),
    ("Moon Cancer", 1.0),
    ("Alter Ego", 1.0),
    ("Foreigner", 1.0),
    ("Pretender", 1.0),
];

fn apply_theme(brand: usize, mode: Mode, corners: Corners, cx: &mut App) {
    let (_, accent, neutral) = BRANDS[brand];
    let palette = Palette {
        accent: rgb(accent).into(),
        neutral: rgb(neutral).into(),
        ..Palette::default()
    };
    Theme::new(palette, mode).with_corners(corners).apply(cx);
}

struct Calculator {
    brand: usize,
    class: usize,
    card: usize,
    attack: Entity<TextField>,
    attack_buff: Entity<TextField>,
    defense: Entity<TextField>,
    buster_first: bool,
    critical: bool,
    class_advantage: bool,
    confirming_reset: bool,
    _subscriptions: Vec<Subscription>,
}

impl Calculator {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let attack =
            cx.new(|cx| TextField::new("Attack", window, cx).with_placeholder("For example 11221"));
        let attack_buff =
            cx.new(|cx| TextField::new("Attack buff", window, cx).with_hint("Percent"));
        let defense = cx.new(|cx| TextField::new("Enemy defense", window, cx).with_hint("Percent"));
        let subscriptions = [&attack, &attack_buff, &defense]
            .map(|field| {
                cx.subscribe(field, |_, field, _: &TextFieldEvent, cx| {
                    let error = parse(field.read(cx).text())
                        .is_none()
                        .then(|| "Enter a number from 0 to 1,000,000".into());
                    field.update(cx, |field, cx| field.set_error(error, cx));
                    cx.notify();
                })
            })
            .into();

        let mut this = Self {
            brand: 0,
            class: 0,
            card: 0,
            attack,
            attack_buff,
            defense,
            buster_first: false,
            critical: false,
            class_advantage: false,
            confirming_reset: false,
            _subscriptions: subscriptions,
        };
        this.reset(cx);
        this
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        for (field, text) in [
            (&self.attack, "11221"),
            (&self.attack_buff, "30"),
            (&self.defense, "0"),
        ] {
            field.update(cx, |field, cx| {
                field.set_text(text, cx);
                field.set_error(None, cx);
            });
        }
        self.class = 0;
        self.card = 0;
        self.buster_first = true;
        self.critical = false;
        self.class_advantage = true;
        cx.notify();
    }

    /// Fate/Grand Order's damage formula without the attribute and random
    /// multipliers. `None` when a field doesn't hold a number.
    fn damage(&self, cx: &App) -> Option<u64> {
        let number = |field: &Entity<TextField>| parse(field.read(cx).text());
        let attack = number(&self.attack)?;
        let buffs = 1. + (number(&self.attack_buff)? - number(&self.defense)?) / 100.;
        let first_card = if self.buster_first { 0.5 } else { 0. };
        let critical = if self.critical { 2. } else { 1. };
        let advantage = if self.class_advantage { 2. } else { 1. };
        let damage = attack
            * 0.23
            * CLASSES[self.class].1
            * (CARDS[self.card].1 + first_card)
            * buffs
            * critical
            * advantage;
        Some(damage.max(0.) as u64)
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mode = Theme::get(cx).mode;
        let brand = self.brand;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(Space::S16)
            .child(
                div()
                    .text_size(px(24.))
                    .line_height(Space::S32)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Damage calculator"),
            )
            .child(
                SegmentedControl::new(
                    "mode",
                    "Appearance",
                    ["Light", "Dark"],
                    (mode == Mode::Dark) as usize,
                )
                .on_change(move |index, _, cx| {
                    let mode = if index == 1 { Mode::Dark } else { Mode::Light };
                    apply_theme(brand, mode, Theme::get(cx).corners, cx);
                }),
            )
    }

    fn inputs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        Card::new().child(
            div()
                .flex()
                .flex_col()
                .gap(Space::S24)
                .child(
                    Columns::new(px(150.))
                        .child(self.attack.clone())
                        .child(self.attack_buff.clone())
                        .child(self.defense.clone()),
                )
                .child(
                    Select::new("class", "Class", CLASSES.map(|class| class.0), self.class)
                        .on_change(cx.processor(|this: &mut Self, index, _, cx| {
                            this.class = index;
                            cx.notify();
                        })),
                )
                .child(labelled(
                    "Command card",
                    SegmentedControl::new(
                        "card",
                        "Command card",
                        CARDS.map(|card| card.0),
                        self.card,
                    )
                    .on_change(cx.processor(
                        |this: &mut Self, index, _, cx| {
                            this.card = index;
                            cx.notify();
                        },
                    )),
                ))
                .child(
                    Columns::new(px(200.))
                        .gap(Space::S8)
                        .child(
                            Checkbox::new("first", "Buster card first", self.buster_first)
                                .on_change(cx.processor(|this: &mut Self, checked, _, cx| {
                                    this.buster_first = checked;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Checkbox::new("critical", "Critical hit", self.critical).on_change(
                                cx.processor(|this: &mut Self, checked, _, cx| {
                                    this.critical = checked;
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            Switch::new("advantage", "Class advantage", self.class_advantage)
                                .on_change(cx.processor(|this: &mut Self, on, _, cx| {
                                    this.class_advantage = on;
                                    cx.notify();
                                })),
                        ),
                ),
        )
    }

    fn result(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let damage = self.damage(cx).map(with_separators);
        let theme = Theme::get(cx);
        Card::new()
            .child(
                div()
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .child("Average damage per hit"),
                    )
                    .child(
                        div()
                            .text_size(px(40.))
                            .line_height(Space::eights(6))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(damage.clone().unwrap_or("–".into())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(Space::S8)
                    .child(
                        Button::new("copy", "Copy result")
                            .variant(ButtonVariant::Primary)
                            .disabled(damage.is_none())
                            .tooltip("Copies the number to the clipboard")
                            .on_click(move |_, _, cx| {
                                if let Some(damage) = &damage {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        damage.clone(),
                                    ));
                                }
                            }),
                    )
                    .child(
                        Button::new("reset", "Reset")
                            .tooltip("Puts every field back to its first value")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.confirming_reset = true;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn style_pickers(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let brand = self.brand;
        let corners = Theme::get(cx).corners;
        let selected_corners = CORNERS.iter().position(|item| item.1 == corners);
        Card::new().child(
            div()
                .flex()
                .flex_col()
                .gap(Space::S24)
                .child(labelled(
                    "App color",
                    SegmentedControl::new("brand", "App color", BRANDS.map(|brand| brand.0), brand)
                        .on_change(cx.processor(|this: &mut Self, index, _, cx| {
                            this.brand = index;
                            let Theme { mode, corners, .. } = *Theme::get(cx);
                            apply_theme(index, mode, corners, cx);
                        })),
                ))
                .child(labelled(
                    "Corners",
                    SegmentedControl::new(
                        "corners",
                        "Corners",
                        CORNERS.map(|corners| corners.0),
                        selected_corners.unwrap_or_default(),
                    )
                    .on_change(move |index, _, cx| {
                        apply_theme(brand, Theme::get(cx).mode, CORNERS[index].1, cx);
                    }),
                )),
        )
    }
}

impl Calculator {
    fn reset_dialog(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        let close = move |cx: &mut App| {
            view.update(cx, |this, cx| {
                this.confirming_reset = false;
                cx.notify();
            })
        };
        let close_from_button = close.clone();
        Dialog::new("reset", "Reset the calculator?", move |_, cx| close(cx))
            .child("Everything you entered goes back to its first value.")
            .action(
                Button::new("keep", "Keep my values")
                    .on_click(move |_, _, cx| close_from_button(cx)),
            )
            .action(
                Button::new("reset", "Reset")
                    .variant(ButtonVariant::Danger)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.confirming_reset = false;
                        this.reset(cx);
                    })),
            )
    }
}

impl Render for Calculator {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Page::new()
            .max_width(px(960.))
            .child(self.header(cx))
            .child(Split::new(
                self.inputs(cx),
                Columns::new(px(256.))
                    .gap(Space::S32)
                    .child(self.result(cx))
                    .child(self.style_pickers(cx)),
            ))
            .when(self.confirming_reset, |page| {
                page.child(self.reset_dialog(cx))
            })
    }
}

fn labelled(label: &'static str, control: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(Space::S8)
        .child(div().font_weight(FontWeight::MEDIUM).child(label))
        .child(control)
}

fn parse(text: &str) -> Option<f64> {
    let number: f64 = text.trim().replace(',', "").parse().ok()?;
    (0. ..=1_000_000.).contains(&number).then_some(number)
}

fn with_separators(number: u64) -> String {
    let digits = number.to_string();
    let mut result = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            result.push(',');
        }
        result.push(digit);
    }
    result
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
                    title: Some("rust_ui_library".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Calculator::new(window, cx)),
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
