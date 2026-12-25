//! Every component, on one page for each kind. Run it with
//! `cargo run --example gallery`. All data is made up.

// Without this, Windows opens a console next to the window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, KeyBinding, SharedString, TitlebarOptions, Window,
    WindowBounds, WindowOptions, actions, div, prelude::*, px, rgb, size,
};
use rust_ui_library::{
    Accordion, AccordionItem, Alert, Avatar, BarChart, Breadcrumbs, Button, ButtonVariant, Card,
    Checkbox, ColorPicker, Columns, Combobox, Command, CommandPalette, ContextMenu, DatePicker,
    DonutChart, EmptyState, FileDrop, Icon, LineChart, List, ListItem, Menu, MenuItem, Mode,
    Notification, NumberInput, Page, Pagination, Popover, Progress, RadioGroup, Select, Sidebar,
    Skeleton, Slider, SortOrder, Space, Split, SplitPanels, Stat, Stepper, Switch, Table,
    TableColumn, Tabs, Tag, TextField, Theme, ThemeEditor, TimePicker, Tone, Tree, TreeItem,
    jiff::{Zoned, civil::Date, civil::time},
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
                    })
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
            move |_: &OpenCommands, cx| commands.update(cx, |commands, cx| commands.open(cx))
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

    fn inputs(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            section(
                "Text, numbers and choices",
                Columns::new(px(256.))
                    .gap(Space::S24)
                    .child(self.name.clone())
                    .child(self.country.clone())
                    .child(self.seats.clone())
                    .child(
                        Select::new("plan", "Plan", ["Free", "Team", "Business"], self.plan)
                            .on_change(cx.processor(|this: &mut Self, plan, _, cx| {
                                this.plan = plan;
                                cx.notify();
                            })),
                    )
                    .child(
                        Slider::new("volume", "Volume", self.volume, 0.0..=100.)
                            .step(5.)
                            .format(|value| format!("{value}%"))
                            .on_change(cx.processor(|this: &mut Self, volume, _, cx| {
                                this.volume = volume;
                                cx.notify();
                            })),
                    )
                    .child(Slider::new("locked", "Locked", 30., 0.0..=100.).disabled(true)),
            ),
            section(
                "Dates, times and colors",
                Columns::new(px(208.))
                    .gap(Space::S24)
                    .child(
                        DatePicker::new("date", "Date", self.date).on_change(cx.processor(
                            |this: &mut Self, date, _, cx| {
                                this.date = Some(date);
                                cx.notify();
                            },
                        )),
                    )
                    .child(self.time.clone())
                    .child(self.color.clone()),
            ),
            section(
                "Longer answers and files",
                Columns::new(px(256.))
                    .gap(Space::S24)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(Space::S24)
                            .child(
                                RadioGroup::new("delivery", "Delivery", self.delivery)
                                    .option_with_description("Standard", "Three to five days")
                                    .option_with_description("Express", "The next day")
                                    .on_change(cx.processor(|this: &mut Self, delivery, _, cx| {
                                        this.delivery = delivery;
                                        cx.notify();
                                    })),
                            )
                            .child(self.notes.clone()),
                    )
                    .child(
                        FileDrop::new("files", "Drop photos here")
                            .hint(self.files.clone())
                            .extensions(["png", "jpg"])
                            .multiple()
                            .on_files({
                                let this = cx.entity();
                                move |files, _, cx| {
                                    this.update(cx, |this, cx| {
                                        this.files = match files.len() {
                                            1 => "1 photo added".into(),
                                            count => format!("{count} photos added").into(),
                                        };
                                        cx.notify();
                                    })
                                }
                            }),
                    ),
            ),
        ]
    }

    fn navigation(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let act = |action: &'static str| {
            let this = cx.entity();
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| {
                    this.last_action = action;
                    cx.notify();
                })
            }
        };
        let items = [
            MenuItem::new("Rename")
                .icon(Icon::Edit)
                .shortcut("F2")
                .on_click(act("rename")),
            MenuItem::new("Duplicate")
                .icon(Icon::Copy)
                .shortcut("Ctrl D")
                .on_click(act("duplicate")),
            MenuItem::new("Share").icon(Icon::Send).disabled(true),
            MenuItem::new("Delete")
                .icon(Icon::Trash)
                .danger()
                .starts_group()
                .on_click(act("delete")),
        ];
        let menu = items
            .iter()
            .cloned()
            .fold(Menu::new("menu", "Actions"), Menu::item);
        let more = items.iter().cloned().fold(
            Menu::new("more", "More actions")
                .variant(ButtonVariant::Ghost)
                .icon_only(Icon::More),
            Menu::item,
        );
        let context_menu = items
            .into_iter()
            .fold(ContextMenu::new("context"), ContextMenu::item);
        let theme = Theme::get(cx);
        let commands = self.commands.clone();
        vec![
            section(
                "Tabs and accordion",
                Tabs::new(
                    "tabs",
                    "Help",
                    ["Questions", "Contact", "Changes"],
                    self.tab,
                )
                .on_change(cx.processor(|this: &mut Self, tab, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
                .child(match self.tab {
                    0 => Accordion::new("questions")
                        .item(
                            AccordionItem::new("Can I work without an internet connection?")
                                .initially_open(true)
                                .child("Yes. Your changes are sent once you are online again."),
                        )
                        .item(
                            AccordionItem::new("How do I invite someone?")
                                .child("Open the project, and choose Share in its menu."),
                        )
                        .item(
                            AccordionItem::new("Where are my files?")
                                .child("In the folder that you chose during the setup."),
                        )
                        .into_any_element(),
                    1 => "We answer within a day.".into_any_element(),
                    _ => "This version starts twice as fast.".into_any_element(),
                }),
            ),
            section(
                "Steps and pages",
                div()
                    .flex()
                    .flex_col()
                    .gap(Space::S24)
                    .child(
                        Stepper::new(
                            "stepper",
                            "Setup",
                            ["Account", "Workspace", "Invite", "Done"],
                            self.step,
                        )
                        .on_select(cx.processor(
                            |this: &mut Self, step, _, cx| {
                                this.step = step;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(Space::S16)
                            .child(
                                Button::new("next-step", "Next step")
                                    .disabled(self.step == 3)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.step += 1;
                                        cx.notify();
                                    })),
                            )
                            .child(Pagination::new("pages", self.results, 20).on_change(
                                cx.processor(|this: &mut Self, page, _, cx| {
                                    this.results = page;
                                    cx.notify();
                                }),
                            )),
                    ),
            ),
            section(
                "Menus, popover and commands",
                div()
                    .flex()
                    .flex_col()
                    .gap(Space::S16)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(Space::S8)
                            .child(menu)
                            .child(
                                Popover::new("filters", "Filters")
                                    .child(
                                        Switch::new("unread", "Only unread", self.only_unread)
                                            .on_change(cx.processor(
                                                |this: &mut Self, on, _, cx| {
                                                    this.only_unread = on;
                                                    cx.notify();
                                                },
                                            )),
                                    )
                                    .child(
                                        Checkbox::new("archived", "Archived", self.show_archived)
                                            .on_change(cx.processor(
                                                |this: &mut Self, checked, _, cx| {
                                                    this.show_archived = checked;
                                                    cx.notify();
                                                },
                                            )),
                                    ),
                            )
                            .child(
                                Button::new("commands", "Search commands")
                                    .icon(Icon::Search)
                                    .tooltip("Ctrl K")
                                    .on_click(move |_, _, cx| {
                                        commands.update(cx, |commands, cx| commands.open(cx))
                                    }),
                            )
                            .child(more),
                    )
                    .child(
                        context_menu.child(
                            div()
                                .p(Space::S24)
                                .rounded(theme.radius.min)
                                .border_1()
                                .border_dashed()
                                .border_color(theme.control_border)
                                .text_color(theme.text_muted)
                                .child(format!(
                                    "Right-click here. Last action: {}",
                                    self.last_action
                                )),
                        ),
                    ),
            ),
        ]
    }

    fn data(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rows = self.invoices.clone();
        let columns = [
            TableColumn::new("Customer").width(px(160.)),
            TableColumn::new("State").optional(),
            TableColumn::new("Amount").width(px(104.)).numeric(),
        ];
        let table = Table::new(
            "invoices",
            "Invoices",
            columns,
            rows.len(),
            move |row, column, _, _| {
                let invoice = &rows[row];
                let (state, tone) = STATES[invoice.state];
                match column {
                    0 => invoice.customer.clone().into_any_element(),
                    1 => Tag::new(state).tone(tone).into_any_element(),
                    _ => format!("${}", invoice.amount).into_any_element(),
                }
            },
        )
        .visible_rows(6)
        .sorted(self.sorted.0, self.sorted.1)
        .on_sort(cx.processor(|this: &mut Self, column, _, cx| this.sort_by(column, cx)))
        .selected(self.row)
        .on_select(cx.processor(|this: &mut Self, row, _, cx| {
            this.row = Some(row);
            cx.notify();
        }));

        let person = |index: usize, name: &'static str, role: &'static str, tag: Tag| {
            let this = cx.entity();
            ListItem::new(name)
                .description(role)
                .leading(Avatar::new(name))
                .trailing(tag)
                .selected(self.person == index)
                .on_click(move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.person = index;
                        cx.notify();
                    })
                })
        };
        let file = |path: &'static str| {
            let name = path.rsplit('/').next().unwrap_or(path);
            TreeItem::new(path, name).icon(Icon::File)
        };
        let folder = |path: &'static str| {
            TreeItem::new(path, path)
                .icon(Icon::Folder)
                .initially_open(true)
        };
        let files = [
            folder("src").children(["src/main.rs", "src/window.rs"].map(file)),
            folder("assets").children(["assets/logo.png", "assets/icon.svg"].map(file)),
            file("Cargo.toml"),
        ];
        let this = cx.entity();
        let tree = Tree::new("files", "Files", files)
            .selected(self.file.clone())
            .on_select(move |file, _, cx| {
                this.update(cx, |this, cx| {
                    this.file = Some(file.clone());
                    cx.notify();
                })
            });
        let muted = Theme::get(cx).text_muted;
        let panels = SplitPanels::new(
            "panels",
            div().pr(Space::S16).child(tree),
            div()
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(muted)
                .child(self.file.clone().unwrap_or("Choose a file".into())),
        );
        vec![
            section("Table of 5,000 rows", table),
            section(
                "Tree and split panels",
                div().h(Space::eights(39)).child(panels),
            ),
            Columns::new(px(304.))
                .gap(Space::S32)
                .child(section(
                    "List, avatars and tags",
                    List::new("people", "People")
                        .item(person(
                            0,
                            "Mara Lindqvist",
                            "Design",
                            Tag::new("Online").tone(Tone::Success).icon(Icon::Tick),
                        ))
                        .item(person(
                            1,
                            "Tomas Okafor",
                            "Engineering",
                            Tag::new("Away").tone(Tone::Warning),
                        ))
                        .item(person(2, "Ines Duarte", "Support", Tag::new("Offline"))),
                ))
                .child(section(
                    "Loading",
                    div()
                        .flex()
                        .gap(Space::S16)
                        .child(Skeleton::circle(Space::eights(5)))
                        .child(Skeleton::text(3)),
                ))
                .into_any_element(),
        ]
    }

    fn charts(&self) -> Vec<AnyElement> {
        let dollars = |value: f64| format!("${value}K");
        let stat = |stat: Stat| Card::new().child(stat);
        vec![
            Columns::new(px(208.))
                .gap(Space::S24)
                .child(stat(
                    Stat::new("Income", "$84.2K")
                        .up("12% more than in November", true)
                        .trend([52., 58., 55., 63., 61., 70., 75., 84.]),
                ))
                .child(stat(
                    Stat::new("New customers", "1,284")
                        .up("8% more than in November", true)
                        .trend([900., 940., 1020., 990., 1100., 1190., 1284.]),
                ))
                .child(stat(
                    Stat::new("Refunds", "37")
                        .up("5 more than in November", false)
                        .trend([20., 24., 22., 30., 28., 32., 37.]),
                ))
                .into_any_element(),
            section(
                "Visitors by source",
                LineChart::new("visitors", "Visitors by source", MONTHS)
                    .series(
                        "Search",
                        [
                            12.1, 13.4, 13.0, 15.2, 16.8, 18.1, 17.5, 19.9, 22.3, 23.0, 25.4, 27.2,
                        ]
                        .map(|value| value * 1e3),
                    )
                    .series(
                        "Newsletter",
                        [
                            4.2, 4.0, 6.1, 5.8, 7.4, 7.0, 8.8, 8.1, 9.6, 12.2, 11.4, 14.0,
                        ]
                        .map(|value| value * 1e3),
                    )
                    .series(
                        "Social",
                        [8.0, 7.6, 7.9, 6.9, 6.4, 6.6, 5.9, 5.2, 5.6, 4.9, 4.4, 4.1]
                            .map(|value| value * 1e3),
                    ),
            ),
            Columns::new(px(304.))
                .gap(Space::S32)
                .child(section(
                    "Income by quarter",
                    BarChart::new("income", "Income by quarter", ["Q1", "Q2", "Q3", "Q4"])
                        .series("Products", [42., 51., 48., 66.])
                        .series("Services", [18., 22., 27., 31.])
                        .format(dollars),
                ))
                .child(section(
                    "Tickets by day",
                    BarChart::new(
                        "tickets",
                        "Tickets by day",
                        ["Mon", "Tue", "Wed", "Thu", "Fri"],
                    )
                    .series("Solved", [24., 31., 28., 35., 22.])
                    .series("Open", [6., 4., 9., 5., 11.])
                    .stacked(),
                ))
                .child(section(
                    "Battery",
                    LineChart::new(
                        "battery",
                        "Battery",
                        (0..24).map(|hour| format!("{hour}:00")),
                    )
                    .series(
                        "Charge",
                        (0..24).map(|hour| {
                            let hour = f64::from(hour);
                            if hour < 7. {
                                40. + hour * 8.
                            } else {
                                96. - (hour - 7.) * 4.5
                            }
                        }),
                    )
                    .format(|value| format!("{value:.0}%"))
                    .area(),
                ))
                .child(section(
                    "Storage",
                    DonutChart::new("storage", "Storage")
                        .part("Photos", 128.)
                        .part("Apps", 74.)
                        .part("Documents", 21.)
                        .part("Other", 12.)
                        .format(|size| format!("{size} GB")),
                ))
                .into_any_element(),
        ]
    }

    fn feedback(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let notify = |id: &'static str, label: &'static str, notification: Notification| {
            Button::new(id, label)
                .on_click(move |_, window, cx| notification.clone().show(window, cx))
        };
        let this = cx.entity();
        vec![
            div()
                .flex()
                .flex_col()
                .gap(Space::S16)
                .when(self.shows_alert, |alerts| {
                    alerts.child(
                        Alert::new("update", Tone::Accent, "A new version is ready")
                            .on_close(move |_, cx| {
                                this.update(cx, |this, cx| {
                                    this.shows_alert = false;
                                    cx.notify();
                                })
                            })
                            .child("Restart the app to use it."),
                    )
                })
                .child(
                    Alert::new("saved", Tone::Success, "Your backup is complete")
                        .child("It has all 214 files."),
                )
                .child(
                    Alert::new("space", Tone::Warning, "You are almost out of space")
                        .child("Delete files you no longer need, or get more space."),
                )
                .child(
                    Alert::new("offline", Tone::Danger, "The project didn't load")
                        .child("Check your connection, then try again.")
                        .child(div().flex().child(Button::new("retry", "Try again"))),
                )
                .into_any_element(),
            section(
                "Notifications",
                div()
                    .flex()
                    .flex_wrap()
                    .gap(Space::S8)
                    .child(notify(
                        "success",
                        "Save file",
                        Notification::new(Tone::Success, "File saved")
                            .description("Garden plan, version 4"),
                    ))
                    .child(notify(
                        "undo",
                        "Delete file",
                        Notification::new(Tone::Neutral, "File deleted").action("Undo", |_, _| ()),
                    ))
                    .child(notify(
                        "error",
                        "Send file",
                        Notification::new(Tone::Danger, "The file wasn't sent")
                            .description("Check your connection."),
                    )),
            ),
            Columns::new(px(304.))
                .gap(Space::S32)
                .child(section(
                    "Progress",
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::S24)
                        .child(Progress::new("upload", "Sending photos", 0.64))
                        .child(Progress::new("search", "Looking for changes", None)),
                ))
                .child(
                    Card::new().child(
                        EmptyState::new("No projects yet")
                            .icon(Icon::Folder)
                            .description("Make one to keep your files together.")
                            .action(
                                Button::new("new", "Make a project")
                                    .variant(ButtonVariant::Primary),
                            ),
                    ),
                )
                .into_any_element(),
        ]
    }

    fn theme(&self) -> Vec<AnyElement> {
        let preview = div()
            .flex()
            .flex_col()
            .gap(Space::S32)
            .child(section(
                "Preview",
                div()
                    .flex()
                    .flex_col()
                    .gap(Space::S24)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(Space::S8)
                            .child(
                                Button::new("primary", "Save changes")
                                    .variant(ButtonVariant::Primary),
                            )
                            .child(Button::new("secondary", "Cancel"))
                            .child(Button::new("danger", "Delete").variant(ButtonVariant::Danger))
                            .child(Button::new("ghost", "Skip").variant(ButtonVariant::Ghost)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(Space::S8)
                            .child(Tag::new("Draft"))
                            .child(Tag::new("New").tone(Tone::Accent))
                            .child(Tag::new("Done").tone(Tone::Success))
                            .child(Tag::new("Late").tone(Tone::Warning))
                            .child(Tag::new("Failed").tone(Tone::Danger)),
                    )
                    .child(Switch::new("preview-switch", "Send me a summary", true))
                    .child(Progress::new("preview-progress", "Sending photos", 0.64))
                    .child(
                        Alert::new("preview-alert", Tone::Accent, "A new version is ready")
                            .child("Restart the app to use it."),
                    ),
            ))
            .child(section(
                "Chart colors",
                BarChart::new("preview-chart", "Chart colors", ["Q1", "Q2", "Q3", "Q4"])
                    .series("North", [42., 51., 48., 66.])
                    .series("East", [18., 22., 27., 31.])
                    .series("South", [30., 28., 35., 40.])
                    .series("West", [12., 19., 16., 24.]),
            ));
        vec![
            Split::new(preview, section("Theme", self.theme_editor.clone()))
                .main_min_width(px(320.))
                .aside_width(px(368.))
                .into_any_element(),
        ]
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
                    })
                },
            ))
            .child(
                Button::new("search", "Search commands")
                    .icon(Icon::Search)
                    .icon_only()
                    .on_click(move |_, _, cx| {
                        commands.update(cx, |commands, cx| commands.open(cx))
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
            3 => self.charts(),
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
    gpui_platform::application().run(|cx: &mut App| {
        rust_ui_library::init(cx);
        let keys = if cfg!(target_os = "macos") {
            "cmd-k"
        } else {
            "ctrl-k"
        };
        cx.bind_keys([KeyBinding::new(keys, OpenCommands, None)]);

        let bounds = Bounds::centered(None, size(px(1120.), px(800.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(320.), px(400.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Gallery".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Gallery::new(window, cx)),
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
