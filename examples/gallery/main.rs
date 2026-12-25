//! Every component, on one page for each kind. Run it with
//! `cargo run --example gallery`. All data is made up.

// Without this, Windows opens a console next to the window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../common/mod.rs"]
mod common;

mod charts;
mod data;
mod feedback;
mod inputs;
mod navigation;
mod theme;

use std::rc::Rc;

use crisp_ui::{
    Breadcrumbs, Button, Card, ColorPicker, Combobox, Command, CommandPalette, Icon, Mode,
    NumberInput, Page, Sidebar, SortOrder, Space, TextField, Theme, ThemeEditor, TimePicker, Tone,
    jiff::{Zoned, civil::Date, civil::time},
};
use gpui::{
    AnyElement, App, Context, Entity, KeyBinding, SharedString, TitlebarOptions, Window,
    WindowOptions, actions, div, prelude::*, px, rgb, size,
};

actions!(gallery, [OpenCommands]);

const PAGES: [(&str, Icon); 6] = [
    ("Inputs", Icon::Edit),
    ("Navigation", Icon::Menu),
    ("Data", Icon::Folder),
    ("Charts", Icon::Chart),
    ("Feedback", Icon::Bell),
    ("Theme", Icon::Palette),
];

const COUNTRIES: [&str; 24] = [
    "Argentina",
    "Australia",
    "Brazil",
    "Canada",
    "Chile",
    "Denmark",
    "Egypt",
    "Finland",
    "France",
    "Germany",
    "India",
    "Indonesia",
    "Italy",
    "Japan",
    "Kenya",
    "Mexico",
    "Netherlands",
    "Norway",
    "Philippines",
    "Portugal",
    "South Africa",
    "South Korea",
    "Spain",
    "Vietnam",
];

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const STATES: [(&str, Tone); 3] = [
    ("Paid", Tone::Success),
    ("Open", Tone::Neutral),
    ("Late", Tone::Warning),
];

#[derive(Clone)]
struct Invoice {
    customer: String,
    state: usize,
    amount: u32,
}

/// More rows than anyone can scroll through, to show that the table is fast.
fn invoices() -> Vec<Invoice> {
    const NAMES: [&str; 8] = [
        "Aster Books",
        "Birch Studio",
        "Cedar Labs",
        "Dune Travel",
        "Ember Coffee",
        "Fjord Tools",
        "Grove Dental",
        "Harbor Films",
    ];
    (0..5_000)
        .map(|index| Invoice {
            customer: format!("{} {}", NAMES[index % NAMES.len()], index + 1),
            state: index * 5 % 7 % STATES.len(),
            amount: 120 + (index as u32 * 7_919) % 8_000,
        })
        .collect()
}

struct Gallery {
    page: usize,
    commands: Entity<CommandPalette>,
    // Inputs
    name: Entity<TextField>,
    country: Entity<Combobox>,
    seats: Entity<NumberInput>,
    notes: Entity<TextField>,
    plan: usize,
    volume: f64,
    delivery: usize,
    date: Option<Date>,
    time: Entity<TimePicker>,
    color: Entity<ColorPicker>,
    files: SharedString,
    // Navigation
    tab: usize,
    step: usize,
    results: usize,
    only_unread: bool,
    show_archived: bool,
    last_action: &'static str,
    // Data
    invoices: Rc<Vec<Invoice>>,
    sorted: (usize, SortOrder),
    row: Option<usize>,
    person: usize,
    file: Option<SharedString>,
    // Feedback
    shows_alert: bool,
    // Theme
    theme_editor: Entity<ThemeEditor>,
}

impl Gallery {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let this = cx.entity();
        let pages = PAGES
            .into_iter()
            .enumerate()
            .map(|(index, (page, icon))| {
                let this = this.clone();
                Command::new(format!("Go to {page}"), move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.page = index;
                        cx.notify();
                    });
                })
                .icon(icon)
            })
            .chain([
                Command::new("Switch between light and dark", |_, cx| {
                    let theme = Theme::get(cx);
                    let mode = match theme.mode {
                        Mode::Light => Mode::Dark,
                        Mode::Dark => Mode::Light,
                    };
                    Theme::new(theme.palette, mode)
                        .with_corners(theme.corners)
                        .apply(cx);
                })
                .icon(Icon::Moon),
                Command::new("Close the gallery", |_, cx| cx.quit()).icon(Icon::Close),
            ]);
        let commands = cx.new(|cx| CommandPalette::new(pages, window, cx));
        // For the whole app, so that the shortcut works without a focused control.
        App::on_action(cx, {
            let commands = commands.clone();
            move |_: &OpenCommands, cx| commands.update(cx, crisp_ui::CommandPalette::open)
        });
        Self {
            page: 0,
            commands,
            name: cx.new(|cx| {
                TextField::new("Project name", window, cx)
                    .with_text("Garden plan")
                    .with_hint("Everyone in the project sees it")
            }),
            country: cx.new(|cx| Combobox::new("Country", COUNTRIES, Some(18), window, cx)),
            seats: cx.new(|cx| NumberInput::new("Seats", 12., 1.0..=500., window, cx)),
            notes: cx.new(|cx| {
                TextField::new("Notes", window, cx)
                    .with_rows(3)
                    .with_placeholder("Anything we should know?")
            }),
            plan: 1,
            volume: 40.,
            delivery: 0,
            date: Some(Zoned::now().date()),
            time: cx.new(|cx| TimePicker::new("Time", Some(time(9, 30, 0, 0)), window, cx)),
            color: cx.new(|cx| {
                ColorPicker::new("Label color", rgb(0x0b7a75), window, cx).with_presets(
                    [0x2f4fe0, 0x0b7a75, 0x2f7d32, 0xb45f06, 0xc2416b, 0x6d28d9].map(rgb),
                )
            }),
            files: "PNG or JPG".into(),
            tab: 0,
            step: 1,
            results: 4,
            only_unread: true,
            show_archived: false,
            last_action: "nothing yet",
            invoices: Rc::new(invoices()),
            sorted: (0, SortOrder::Ascending),
            row: Some(1),
            person: 0,
            file: Some("src/main.rs".into()),
            shows_alert: true,
            theme_editor: cx.new(|cx| ThemeEditor::new(window, cx)),
        }
    }

    fn sort_by(&mut self, column: usize, cx: &mut Context<Self>) {
        let order = match self.sorted {
            (sorted, order) if sorted == column => order.reversed(),
            _ => SortOrder::Ascending,
        };
        self.sorted = (column, order);
        self.row = None;
        let invoices = Rc::make_mut(&mut self.invoices);
        invoices.sort_by(|a, b| match column {
            0 => a.customer.cmp(&b.customer),
            1 => STATES[a.state].0.cmp(STATES[b.state].0),
            _ => a.amount.cmp(&b.amount),
        });
        if order == SortOrder::Descending {
            invoices.reverse();
        }
        cx.notify();
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity();
        let commands = self.commands.clone();
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(Space::S16)
            .child(Breadcrumbs::new("breadcrumbs", PAGES[self.page].0).link(
                "Gallery",
                move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.page = 0;
                        cx.notify();
                    });
                },
            ))
            .child(
                Button::new("search", "Search commands")
                    .icon(Icon::Search)
                    .icon_only()
                    .on_click(move |_, _, cx| {
                        commands.update(cx, crisp_ui::CommandPalette::open);
                    }),
            )
    }
}

fn section(title: &'static str, content: impl IntoElement) -> AnyElement {
    Card::new().title(title).child(content).into_any_element()
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match self.page {
            0 => self.inputs(cx),
            1 => self.navigation(cx),
            2 => self.data(cx),
            3 => charts::page(),
            4 => self.feedback(cx),
            _ => self.theme(),
        };
        let sidebar = PAGES
            .into_iter()
            .fold(
                Sidebar::new("sidebar", "Gallery", self.page),
                |sidebar, (label, icon)| sidebar.item(label, icon),
            )
            .on_change(cx.processor(|this: &mut Self, page, _, cx| {
                this.page = page;
                cx.notify();
            }))
            .child(
                Page::new()
                    .max_width(px(960.))
                    .child(self.header(cx))
                    .children(page),
            );
        div()
            .size_full()
            .child(sidebar)
            .child(self.commands.clone())
    }
}

fn main() {
    common::run_app(
        1120.,
        800.,
        |cx| {
            let keys = if cfg!(target_os = "macos") {
                "cmd-k"
            } else {
                "ctrl-k"
            };
            cx.bind_keys([KeyBinding::new(keys, OpenCommands, None)]);
        },
        |window_bounds| WindowOptions {
            window_bounds: Some(window_bounds),
            window_min_size: Some(size(px(320.), px(400.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Gallery".into()),
                ..Default::default()
            }),
            ..Default::default()
        },
        |window, cx| cx.new(|cx| Gallery::new(window, cx)),
    );
}
