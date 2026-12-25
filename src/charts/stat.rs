use gpui::{App, FontWeight, Role, SharedString, Window, div, prelude::*, px};

use crate::{Icon, Space, Theme, Tone, charts::frame::small_line};

/// One important number, such as the sales of this month.
#[derive(IntoElement)]
pub struct Stat {
    label: SharedString,
    value: SharedString,
    change: Option<(SharedString, Tone, Icon)>,
    trend: Option<Vec<f64>>,
}

impl Stat {
    /// Creates a stat tile with a `label` and prominent `value`.
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            change: None,
            trend: None,
        }
    }

    fn with_change(mut self, text: SharedString, is_good: bool, icon: Icon) -> Self {
        let tone = if is_good { Tone::Success } else { Tone::Danger };
        self.change = Some((text, tone, icon));
        self
    }

    /// Says that the number went up, such as "12% more than last month".
    pub fn up(self, change: impl Into<SharedString>, is_good: bool) -> Self {
        self.with_change(change.into(), is_good, Icon::ArrowUp)
    }

    /// Says that the number went down.
    pub fn down(self, change: impl Into<SharedString>, is_good: bool) -> Self {
        self.with_change(change.into(), is_good, Icon::ArrowDown)
    }

    /// Draws a small line of the last values, from old to new.
    pub fn trend(mut self, values: impl IntoIterator<Item = f64>) -> Self {
        self.trend = Some(values.into_iter().collect());
        self
    }
}

impl RenderOnce for Stat {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let label = self.label.clone();
        div()
            .flex()
            .flex_col()
            .gap(Space::S8)
            .w_full()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .child(div().text_color(theme.text_muted).child(self.label))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(Space::S16)
                    .child(
                        div()
                            .text_size(px(28.))
                            .line_height(Space::S32)
                            .font_weight(FontWeight::SEMIBOLD)
                            .whitespace_nowrap()
                            .child(self.value),
                    )
                    .children(self.trend.map(|values| {
                        div()
                            .flex_1()
                            .max_w(Space::eights(15))
                            .min_w_0()
                            .child(Sparkline::new(label, values))
                    })),
            )
            .children(self.change.map(|(text, tone, icon)| {
                div()
                    .flex()
                    .items_center()
                    .gap(Space::S4)
                    .text_size(theme.small.size)
                    .line_height(theme.small.line_height)
                    .text_color(theme.text_muted)
                    .child(div().text_color(theme.tone(tone).text).child(icon))
                    .child(div().min_w_0().child(text))
            }))
    }
}

/// A line that shows only the direction of a few values, without numbers.
/// It fits in a table or beside a number.
#[derive(IntoElement)]
pub struct Sparkline {
    label: SharedString,
    values: Vec<f64>,
}

impl Sparkline {
    /// `label` is what a screen reader calls the line. It isn't drawn.
    pub fn new(label: impl Into<SharedString>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            label: label.into(),
            values: values.into_iter().collect(),
        }
    }
}

impl RenderOnce for Sparkline {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .id("sparkline")
            .role(Role::Image)
            .aria_label(self.label)
            .w_full()
            .h(Space::S32)
            .child(small_line(self.values, theme.series(0), theme.surface))
    }
}
