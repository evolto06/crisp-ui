use gpui::{App, FontWeight, SharedString, Window, div, prelude::*};

use crate::{Icon, Space, Theme, Tone};

/// A short label that puts something in a category, such as a card type or a
/// status.
#[derive(IntoElement)]
pub struct Tag {
    label: SharedString,
    tone: Tone,
    icon: Option<Icon>,
}

impl Tag {
    /// Creates a neutral tag displaying `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: Tone::default(),
            icon: None,
        }
    }

    /// Sets the semantic color tone of the tag.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Shows a leading icon before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl RenderOnce for Tag {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let colors = theme.tone(self.tone);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(Space::S4)
            .h(Space::S24)
            .px(Space::S8.inside(theme.border_width))
            .rounded(theme.radius.chip)
            .border(theme.border_width)
            .border_color(colors.border)
            .bg(colors.background)
            .text_color(colors.text)
            .text_size(theme.small.size)
            .line_height(theme.small.line_height)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .children(self.icon)
            .child(self.label)
    }
}
