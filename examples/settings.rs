//! A settings window: a form that checks what is typed, choices that apply at
//! once, and a question before something is deleted. Run it with
//! `cargo run --example settings`. All data is made up.

// Without this, Windows opens a console next to the window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{
    AnyElement, App, Bounds, Context, Entity, TitlebarOptions, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, size,
};
use rust_ui_library::{
    Alert, Avatar, Button, ButtonVariant, Card, ColorPicker, ColorPickerEvent, Columns, Corners,
    Dialog, Icon, Mode, Notification, Page, Palette, Progress, RadioGroup, SegmentedControl,
    Select, Sidebar, Space, Switch, TextField, TextFieldEvent, Theme, Tone,
};

const PAGES: [(&str, Icon); 4] = [
    ("Profile", Icon::User),
    ("Appearance", Icon::Palette),
    ("Notifications", Icon::Bell),
    ("Storage", Icon::Folder),
];

const CORNERS: [Corners; 3] = [Corners::Soft, Corners::Round, Corners::Sharp];

struct Settings {
    page: usize,
    name: Entity<TextField>,
    email: Entity<TextField>,
    about: Entity<TextField>,
    language: usize,
    accent: Entity<ColorPicker>,
    sends_mail: bool,
    plays_sound: bool,
    summary: usize,
    keeps_copies: bool,
    is_deleting: bool,
}

impl Settings {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email = cx.new(|cx| {
            TextField::new("Email", window, cx)
                .with_text("mara@example.com")
                .with_hint("Only used to sign in")
        });
        // An error goes away as soon as the user starts to fix it.
        cx.subscribe(&email, |_, email, event, cx| {
            if matches!(event, TextFieldEvent::Changed) {
                email.update(cx, |email, cx| email.set_error(None, cx));
            }
        })
        .detach();

        let accent = Theme::get(cx).palette.accent;
        let accent = cx.new(|cx| ColorPicker::new("Accent color", accent, window, cx));
        cx.subscribe(&accent, |_, picker, _: &ColorPickerEvent, cx| {
            let accent = picker.read(cx).color();
            let theme = Theme::get(cx);
            let palette = Palette {
                accent,
                ..theme.palette
            };
            Theme::new(palette, theme.mode)
                .with_corners(theme.corners)
                .apply(cx);
        })
        .detach();

        Self {
            page: 0,
            name: cx.new(|cx| TextField::new("Name", window, cx).with_text("Mara Lindqvist")),
            email,
            about: cx.new(|cx| {
                TextField::new("About you", window, cx)
                    .with_rows(3)
                    .with_placeholder("What do you work on?")
            }),
            language: 0,
            accent,
            sends_mail: true,
            plays_sound: false,
            summary: 1,
            keeps_copies: true,
            is_deleting: false,
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.email.read(cx).text().contains('@') {
            self.email.update(cx, |email, cx| {
                email.set_error(
                    Some("Enter an email with an @, like name@site.com".into()),
                    cx,
                )
            });
            return;
        }
        Notification::new(Tone::Success, "Profile saved").show(window, cx);
    }

    fn profile(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let name = self.name.read(cx).text().clone();
        vec![
            Card::new()
                .title("Profile")
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::S24)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(Space::S16)
                                .child(Avatar::new(name).size(Space::eights(8)))
                                .child(Button::new("photo", "Change photo").icon(Icon::Image)),
                        )
                        .child(
                            Columns::new(px(256.))
                                .gap(Space::S24)
                                .child(self.name.clone())
                                .child(self.email.clone()),
                        )
                        .child(self.about.clone())
                        .child(
                            Select::new(
                                "language",
                                "Language",
                                ["English", "Filipino", "French", "Spanish"],
                                self.language,
                            )
                            .on_change(cx.processor(
                                |this: &mut Self, language, _, cx| {
                                    this.language = language;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            div().flex().justify_end().child(
                                Button::new("save", "Save profile")
                                    .variant(ButtonVariant::Primary)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.save(window, cx)),
                                    ),
                            ),
                        ),
                )
                .into_any_element(),
            Card::new()
                .title("Delete account")
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(Space::S16)
                        .child("This deletes your projects and files for good.")
                        .child(
                            Button::new("delete", "Delete account")
                                .variant(ButtonVariant::Danger)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.is_deleting = true;
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element(),
        ]
    }

    fn appearance(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = Theme::get(cx);
        let corners = CORNERS
            .iter()
            .position(|corners| *corners == theme.corners)
            .unwrap_or(0);
        let mode = usize::from(theme.mode == Mode::Dark);
        vec![
            Card::new()
                .title("Appearance")
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::S24)
                        .child(row(
                            "Brightness",
                            SegmentedControl::new("mode", "Brightness", ["Light", "Dark"], mode)
                                .on_change(|mode, _, cx| {
                                    let theme = Theme::get(cx);
                                    let mode = [Mode::Light, Mode::Dark][mode];
                                    Theme::new(theme.palette, mode)
                                        .with_corners(theme.corners)
                                        .apply(cx);
                                }),
                        ))
                        .child(row(
                            "Corners",
                            SegmentedControl::new(
                                "corners",
                                "Corners",
                                ["Soft", "Round", "Sharp"],
                                corners,
                            )
                            .on_change(|corners, _, cx| {
                                Theme::get(cx)
                                    .clone()
                                    .with_corners(CORNERS[corners])
                                    .apply(cx);
                            }),
                        ))
                        .child(self.accent.clone()),
                )
                .into_any_element(),
        ]
    }

    fn notifications(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Card::new()
                .title("Notifications")
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            Switch::new("mail", "Send me an email", self.sends_mail).on_change(
                                cx.processor(|this: &mut Self, on, _, cx| {
                                    this.sends_mail = on;
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            Switch::new("sound", "Play a sound", self.plays_sound).on_change(
                                cx.processor(|this: &mut Self, on, _, cx| {
                                    this.plays_sound = on;
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .into_any_element(),
            Card::new()
                .child(
                    RadioGroup::new("summary", "Summary of what I missed", self.summary)
                        .option_with_description("Every day", "At 8 in the morning")
                        .option_with_description("Every week", "On Monday morning")
                        .option("Never")
                        .on_change(cx.processor(|this: &mut Self, summary, _, cx| {
                            this.summary = summary;
                            cx.notify();
                        })),
                )
                .into_any_element(),
        ]
    }

    fn storage(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Alert::new("almost-full", Tone::Warning, "You are almost out of space")
                .child("Empty the trash to get 4 GB back.")
                .into_any_element(),
            Card::new()
                .title("Storage")
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::S24)
                        .child(Progress::new("used", "46 of 50 GB used", 0.92))
                        .child(
                            Switch::new(
                                "copies",
                                "Keep copies on this computer",
                                self.keeps_copies,
                            )
                            .on_change(cx.processor(
                                |this: &mut Self, on, _, cx| {
                                    this.keeps_copies = on;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            div().flex().child(
                                Button::new("empty", "Empty trash")
                                    .icon(Icon::Trash)
                                    .on_click(|_, window, cx| {
                                        Notification::new(Tone::Success, "Trash emptied")
                                            .description("You have 4 GB more space.")
                                            .show(window, cx)
                                    }),
                            ),
                        ),
                )
                .into_any_element(),
        ]
    }

    fn delete_dialog(&self, cx: &mut Context<Self>) -> Dialog {
        let this = cx.entity();
        let close = move |_: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.is_deleting = false;
                cx.notify();
            })
        };
        Dialog::new("delete-dialog", "Delete your account?", close.clone())
            .child("This deletes 12 projects and 214 files. You can't undo it.")
            .action(Button::new("keep", "Keep account").on_click({
                let close = close.clone();
                move |_, window, cx| close(window, cx)
            }))
            .action(
                Button::new("confirm", "Delete account")
                    .variant(ButtonVariant::Danger)
                    .on_click(move |_, window, cx| {
                        close(window, cx);
                        Notification::new(Tone::Neutral, "This is only an example")
                            .description("Nothing was deleted.")
                            .show(window, cx);
                    }),
            )
    }
}

/// A label on the left, and a control on the right.
fn row(label: &'static str, control: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(Space::S8)
        .child(label)
        .child(control)
}

impl Render for Settings {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match self.page {
            0 => self.profile(cx),
            1 => self.appearance(cx),
            2 => self.notifications(cx),
            _ => self.storage(cx),
        };
        PAGES
            .into_iter()
            .fold(
                Sidebar::new("sidebar", "Settings", self.page),
                |sidebar, (label, icon)| sidebar.item(label, icon),
            )
            .on_change(cx.processor(|this: &mut Self, page, _, cx| {
                this.page = page;
                cx.notify();
            }))
            .child(
                Page::new()
                    .max_width(px(720.))
                    .children(page)
                    .when(self.is_deleting, |page| page.child(self.delete_dialog(cx))),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        rust_ui_library::init(cx);
        let bounds = Bounds::centered(None, size(px(960.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(320.), px(400.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Settings".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Settings::new(window, cx)),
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
