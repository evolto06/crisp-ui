use crisp_ui::{BarChart, Card, Columns, DonutChart, LineChart, Space, Stat};
use gpui::{AnyElement, prelude::*, px};

use super::{MONTHS, section};

pub(super) fn page() -> Vec<AnyElement> {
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
