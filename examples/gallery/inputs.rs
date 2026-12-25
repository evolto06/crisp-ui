use crisp_ui::{Columns, DatePicker, FileDrop, RadioGroup, Select, Slider, Space};
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::{Gallery, section};

impl Gallery {
    pub(super) fn inputs(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
                                    });
                                }
                            }),
                    ),
            ),
        ]
    }
}
