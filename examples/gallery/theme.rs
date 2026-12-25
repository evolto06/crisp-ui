use crisp_ui::{Alert, BarChart, Button, ButtonVariant, Progress, Space, Split, Switch, Tag, Tone};
use gpui::{AnyElement, div, prelude::*, px};

use super::{Gallery, section};

impl Gallery {
    pub(super) fn theme(&self) -> Vec<AnyElement> {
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
}
