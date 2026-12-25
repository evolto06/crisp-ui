use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, DefiniteLength, Pixels, Window, div, prelude::*,
    pulsating_between, relative,
};

use crate::{Space, Theme};

/// The shape of content that is still loading, so that nothing jumps when it
/// arrives.
///
/// Use it for waits of about a second or more. For a shorter one, show nothing.
#[derive(IntoElement)]
pub struct Skeleton {
    shape: Shape,
}

enum Shape {
    Text(usize),
    Block(DefiniteLength, Pixels),
    Circle(Space),
}

impl Skeleton {
    /// Some lines of text. The last one is shorter.
    pub fn text(lines: usize) -> Self {
        Self {
            shape: Shape::Text(lines),
        }
    }

    /// Creates a rectangular placeholder block with the given `width` and `height`.
    pub fn block(width: impl Into<DefiniteLength>, height: impl Into<Pixels>) -> Self {
        Self {
            shape: Shape::Block(width.into(), height.into()),
        }
    }

    /// In place of an [`Avatar`](crate::Avatar).
    pub fn circle(size: Space) -> Self {
        Self {
            shape: Shape::Circle(size),
        }
    }
}

impl RenderOnce for Skeleton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let shape = div().flex_none().bg(theme.border);
        let content = match self.shape {
            Shape::Text(lines) => {
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children((0..lines).map(|line| {
                        let is_last = line + 1 == lines && lines > 1;
                        // As high as a line of text, with a bar as high as its letters.
                        div().flex().items_center().h(theme.body.line_height).child(
                            div()
                                .h(Space::S8)
                                .w(relative(if is_last { 0.6 } else { 1. }))
                                .rounded(theme.radius.min)
                                .bg(theme.border),
                        )
                    }))
            }
            Shape::Block(width, height) => shape.w(width).h(height).rounded(theme.radius.control),
            Shape::Circle(size) => shape.size(size).rounded_full(),
        };
        let pulse = Animation::new(Duration::from_millis(1600))
            .repeat()
            .with_easing(pulsating_between(0.55, 1.));
        content.with_animation("pulse", pulse, gpui::Styled::opacity)
    }
}
