use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*};

use crate::{Icon, Space, Theme, Tone};

/// What to show in place of content that isn't there yet, and how to get some.
#[derive(IntoElement)]
pub struct EmptyState {
    icon: Option<Icon>,
    title: SharedString,
    description: Option<SharedString>,
    action: Option<AnyElement>,
}

impl EmptyState {
    /// Creates an empty-state placeholder with the given `title`.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            icon: None,
            title: title.into(),
            description: None,
            action: None,
        }
    }

    /// Displays an illustrative icon above the title.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Adds explanatory text below the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The button that helps out of here, such as "Clear the search".
    pub fn action(mut self, button: impl IntoElement) -> Self {
        self.action = Some(button.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let colors = theme.tone(Tone::Neutral);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(Space::S16)
            .w_full()
            .px(Space::S16)
            .py(Space::S32)
            .text_center()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .when_some(self.icon, |state, icon| {
                state.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(Space::eights(6))
                        .rounded(theme.radius.card)
                        .bg(colors.background)
                        .text_color(colors.text)
                        .child(icon),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(Space::S8)
                    .max_w(Space::eights(45))
                    .child(
                        div()
                            .text_size(theme.title.size)
                            .line_height(theme.title.line_height)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title),
                    )
                    .when_some(self.description, |text, description| {
                        text.child(div().text_color(theme.text_muted).child(description))
                    }),
            )
            .children(self.action)
    }
}
