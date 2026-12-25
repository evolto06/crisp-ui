//! A dashboard of a small shop: numbers, charts, and a table that can be
//! searched and sorted. Run it with `cargo run --example dashboard`. All data
//! is made up.

// Without this, Windows opens a console next to the window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{
    App, Bounds, Context, Entity, FontWeight, SharedString, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, size,
};
use rust_ui_library::{
    BarChart, Button, Card, Columns, DonutChart, Icon, LineChart, Notification, Page,
    SegmentedControl, SortOrder, Space, Split, Stat, Table, TableColumn, Tag, TextField,
    TextFieldEvent, Theme, Tone,
};

/// What the dashboard shows for one choice of days.
struct Period {
    name: &'static str,
    before: &'static str,
    labels: &'static [&'static str],
    income: &'static [f64],
    income_before: &'static [f64],
    orders: &'static [f64],
    orders_before: f64,
    returns: &'static [f64],
    returns_before: f64,
}

const PERIODS: [Period; 2] = [
    Period {
        name: "Week",
        before: "last week",
        labels: &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        income: &[820., 932., 901., 1_120., 1_390., 1_730., 1_480.],
        income_before: &[760., 880., 940., 990., 1_210., 1_420., 1_350.],
        orders: &[31., 36., 34., 42., 51., 66., 54.],
        orders_before: 296.,
        returns: &[2., 1., 3., 2., 4., 3., 1.],
        returns_before: 19.,
    },
    Period {
        name: "Year",
        before: "last year",
        labels: &[
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ],
        income: &[
            21_400., 20_100., 24_800., 26_300., 25_900., 28_700., 27_200., 26_100., 30_400.,
            33_900., 41_200., 48_600.,
        ],
        income_before: &[
            18_200., 18_900., 20_300., 22_800., 23_100., 24_000., 25_300., 24_700., 26_200.,
            28_800., 36_100., 42_300.,
        ],
        orders: &[
            810., 770., 930., 980., 965., 1_060., 1_010., 975., 1_130., 1_240., 1_490., 1_720.,
        ],
        orders_before: 12_350.,
        returns: &[41., 35., 44., 50., 39., 47., 52., 45., 48., 55., 61., 83.],
        returns_before: 662.,
    },
];

struct Order {
    number: u32,
    customer: &'static str,
    product: &'static str,
    state: (&'static str, Tone),
    total: f64,
}

fn orders() -> Vec<Order> {
    const CUSTOMERS: [&str; 7] = [
        "Mara Lindqvist",
        "Tomas Okafor",
        "Ines Duarte",
        "Yuki Tanabe",
        "Noor Haddad",
        "Felix Brandt",
        "Carmen Reyes",
    ];
    const PRODUCTS: [&str; 5] = [
        "Desk lamp",
        "Oak shelf",
        "Wool blanket",
        "Plant pot",
        "Wall clock",
    ];
    const STATES: [(&str, Tone); 4] = [
        ("Sent", Tone::Success),
        ("Packing", Tone::Accent),
        ("Delayed", Tone::Warning),
        ("Returned", Tone::Danger),
    ];
    (0..120)
        .map(|index| Order {
            number: 4_120 - index as u32,
            customer: CUSTOMERS[index * 5 % CUSTOMERS.len()],
            product: PRODUCTS[index * 3 % PRODUCTS.len()],
            state: STATES[[0, 1, 0, 0, 2, 0, 1, 3, 0][index % 9]],
            total: 18.5 + (index * 37 % 240) as f64,
        })
        .collect()
}

struct Dashboard {
    period: usize,
    search: Entity<TextField>,
    orders: Vec<Order>,
    sorted: (usize, SortOrder),
}

impl Dashboard {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            TextField::new("Search orders", window, cx).with_placeholder("Customer or product")
        });
        cx.subscribe(&search, |_, _, event, cx| {
            if matches!(event, TextFieldEvent::Changed) {
                cx.notify();
            }
        })
        .detach();
        Self {
            period: 0,
            search,
            orders: orders(),
            sorted: (0, SortOrder::Descending),
        }
    }

    fn sort_by(&mut self, column: usize, cx: &mut Context<Self>) {
        let order = match self.sorted {
            (sorted, order) if sorted == column => order.reversed(),
            _ => SortOrder::Ascending,
        };
        self.sorted = (column, order);
        self.orders.sort_by(|a, b| match column {
            0 => a.number.cmp(&b.number),
            1 => a.customer.cmp(b.customer),
            2 => a.product.cmp(b.product),
            3 => a.state.0.cmp(b.state.0),
            _ => a.total.total_cmp(&b.total),
        });
        if order == SortOrder::Descending {
            self.orders.reverse();
        }
        cx.notify();
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let title = &Theme::get(cx).title;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(Space::S16)
            .child(
                div()
                    .text_size(title.size)
                    .line_height(title.line_height)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Shop"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(Space::S8)
                    .child(
                        SegmentedControl::new(
                            "period",
                            "Days to show",
                            PERIODS.map(|period| period.name),
                            self.period,
                        )
                        .on_change(cx.processor(
                            |this: &mut Self, period, _, cx| {
                                this.period = period;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        Button::new("export", "Export")
                            .icon(Icon::Download)
                            .on_click(|_, window, cx| {
                                Notification::new(Tone::Neutral, "This is only an example")
                                    .description("No file was made.")
                                    .show(window, cx)
                            }),
                    ),
            )
    }

    fn table(&self, cx: &mut Context<Self>) -> Table {
        let search = self.search.read(cx).text().to_lowercase();
        let rows: Vec<_> = self
            .orders
            .iter()
            .filter(|order| {
                [order.customer, order.product]
                    .iter()
                    .any(|text| text.to_lowercase().contains(&search))
            })
            .map(|order| {
                (
                    [
                        format!("#{}", order.number).into(),
                        order.customer.into(),
                        order.product.into(),
                        SharedString::default(),
                        format!("${:.2}", order.total).into(),
                    ],
                    order.state,
                )
            })
            .collect();
        let columns = [
            TableColumn::new("Order").width(px(96.)),
            TableColumn::new("Customer").width(px(160.)),
            TableColumn::new("Product").width(px(136.)).optional(),
            TableColumn::new("State").width(px(120.)).optional(),
            TableColumn::new("Total").width(px(104.)).numeric(),
        ];
        Table::new(
            "orders",
            "Orders",
            columns,
            rows.len(),
            move |row, column, _, _| {
                let (texts, (state, tone)) = &rows[row];
                match column {
                    3 => Tag::new(*state).tone(*tone).into_any_element(),
                    _ => texts[column].clone().into_any_element(),
                }
            },
        )
        .visible_rows(7)
        .empty("No order matches. Try a shorter word.")
        .sorted(self.sorted.0, self.sorted.1)
        .on_sort(cx.processor(|this: &mut Self, column, _, cx| this.sort_by(column, cx)))
    }
}

/// The total of the days, and how it differs from the days before.
fn stat(label: &'static str, now: &[f64], before: f64, period: &Period) -> Stat {
    let total: f64 = now.iter().sum();
    let change = (total / before - 1.) * 100.;
    let prefix = if label == "Income" { "$" } else { "" };
    let more_is_good = label != "Returns";
    let stat = Stat::new(label, format!("{prefix}{}", thousands(total)));
    let text = |word| format!("{:.0}% {word} than {}", change.abs(), period.before);
    let stat = if change < 0. {
        stat.down(text("less"), !more_is_good)
    } else {
        stat.up(text("more"), more_is_good)
    };
    stat.trend(now.iter().copied())
}

fn thousands(value: f64) -> String {
    let digits = format!("{value:.0}");
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

impl Render for Dashboard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let period = &PERIODS[self.period];
        let sum = |values: &[f64]| values.iter().sum::<f64>();
        let labels = period.labels.iter().copied();

        Page::new()
            .child(self.header(cx))
            .child(
                Columns::new(px(256.)).gap(Space::S24).children(
                    [
                        ("Income", period.income, sum(period.income_before)),
                        ("Orders", period.orders, period.orders_before),
                        ("Returns", period.returns, period.returns_before),
                    ]
                    .map(|(label, now, before)| {
                        Card::new().child(stat(label, now, before, period))
                    }),
                ),
            )
            .child(Split::new(
                Card::new().title("Income").child(
                    LineChart::new("income", "Income", labels.clone())
                        // As high as the card beside it.
                        .height(px(240.))
                        .series(
                            format!("This {}", period.name.to_lowercase()),
                            period.income.iter().copied(),
                        )
                        .series(
                            capitalized(period.before),
                            period.income_before.iter().copied(),
                        )
                        .format(|value| format!("${}", thousands(value))),
                ),
                Card::new().title("Where orders come from").child(
                    [
                        ("Website", 0.52),
                        ("Market", 0.27),
                        ("Phone", 0.13),
                        ("Other", 0.08),
                    ]
                    .into_iter()
                    .fold(
                        DonutChart::new("sources", "Where orders come from"),
                        |chart, (name, share)| {
                            chart.part(name, (share * sum(period.orders)).round())
                        },
                    )
                    .format(thousands),
                ),
            ))
            .child(
                Card::new().title("Orders and returns").child(
                    BarChart::new("volume", "Orders and returns", labels)
                        .series("Orders", period.orders.iter().copied())
                        .series("Returns", period.returns.iter().copied()),
                ),
            )
            .child(
                Card::new().title("Latest orders").child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::S24)
                        .child(self.search.clone())
                        .child(self.table(cx)),
                ),
            )
    }
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        rust_ui_library::init(cx);
        let bounds = Bounds::centered(None, size(px(1120.), px(800.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(320.), px(400.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Dashboard".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Dashboard::new(window, cx)),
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
