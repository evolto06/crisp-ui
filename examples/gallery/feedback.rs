use crisp_ui::{
    Alert, Button, ButtonVariant, Card, Columns, EmptyState, Icon, Notification, Progress, Space,
    Tone,
};
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::{Gallery, section};

impl Gallery {
    pub(super) fn feedback(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
                                });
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
}
