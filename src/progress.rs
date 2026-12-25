use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, ElementId, FontWeight, Role, SharedString, Window,
    div, prelude::*, relative,
};

use crate::{Space, Theme, accessible::accessible};

/// How far along some work is.
#[derive(IntoElement)]
pub struct Progress {
    id: ElementId,
    label: SharedString,
    fraction: Option<f32>,
}

impl Progress {
    /// `fraction` goes from 0 to 1. It is `None` when nobody knows how long the
    /// work takes.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        fraction: impl Into<Option<f32>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            fraction: fraction.into().map(|fraction| fraction.clamp(0., 1.)),
        }
    }
}

impl RenderOnce for Progress {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let radius = theme.radius.full;
        let percent = self.fraction.map(|fraction| (fraction * 100.).round());
        let bar = div()
            .h_full()
            .rounded(radius)
            .bg(theme.primary.background());
        let bar: AnyElement = match self.fraction {
            Some(fraction) => bar.w(relative(fraction)).into_any_element(),
            None => {
                let sweep = Animation::new(Duration::from_millis(1400)).repeat();
                bar.relative()
                    .w(relative(0.3))
                    .with_animation("sweep", sweep, |bar, progress| {
                        // From just outside the left end to just outside the right.
                        bar.left(relative(progress * 1.3 - 0.3))
                    })
                    .into_any_element()
            }
        };
        let is_busy = self.fraction.is_none();
        let track = div()
            .id(self.id)
            .role(Role::ProgressIndicator)
            .aria_label(self.label.clone())
            .when_some(percent, |track, percent| {
                track
                    .aria_numeric_value(percent.into())
                    .aria_min_numeric_value(0.)
                    .aria_max_numeric_value(100.)
            })
            .w_full()
            .h(Space::S8)
            .overflow_hidden()
            .rounded(radius)
            .bg(theme.track)
            .child(bar);
        div()
            .flex()
            .flex_col()
            .gap(Space::S8)
            .w_full()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap(Space::S16)
                    .child(div().font_weight(FontWeight::MEDIUM).child(self.label))
                    .when_some(percent, |row, percent| {
                        row.child(div().flex_none().child(format!("{percent}%")))
                    }),
            )
            .child(accessible(track, move |node| {
                if is_busy {
                    node.set_busy();
                }
            }))
    }
}
