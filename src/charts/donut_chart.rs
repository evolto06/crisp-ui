use std::{f32::consts::TAU, rc::Rc};

use gpui::{
    App, ElementId, FontWeight, PathBuilder, Role, SharedString, Window, canvas, div, point,
    prelude::*, px,
};

use crate::{
    Space, Theme,
    charts::frame::{block_key, compact},
};

type Format = Rc<dyn Fn(f64) -> SharedString>;

/// The parts of a whole, such as the space that kinds of files take up.
///
/// Use it for two to about six parts, and a [`BarChart`](crate::BarChart) for
/// more, or to compare parts of a similar size. The list beside it has the
/// exact values.
#[derive(IntoElement)]
pub struct DonutChart {
    id: ElementId,
    label: SharedString,
    parts: Vec<(SharedString, f64)>,
    format: Format,
}

impl DonutChart {
    /// `label` is what a screen reader calls the chart. It isn't drawn, so put
    /// a title above the chart.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            parts: Vec::new(),
            format: Rc::new(|value| compact(value).into()),
        }
    }

    /// Adds a part. The size can't be negative.
    pub fn part(mut self, name: impl Into<SharedString>, size: f64) -> Self {
        let size = if size.is_finite() { size.max(0.) } else { 0. };
        self.parts.push((name.into(), size));
        self
    }

    /// How to write a size, for example with a unit.
    pub fn format<T: Into<SharedString>>(mut self, format: impl Fn(f64) -> T + 'static) -> Self {
        self.format = Rc::new(move |value| format(value).into());
        self
    }
}

impl RenderOnce for DonutChart {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let format = self.format;
        let total: f64 = self.parts.iter().map(|(_, size)| size).sum();
        let share = |size: f64| if total > 0. { size / total } else { 0. };
        let shares: Vec<_> = self
            .parts
            .iter()
            .enumerate()
            .map(|(index, (_, size))| (theme.series(index), share(*size) as f32))
            .collect();
        let empty = theme.border;
        let ring = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let center = bounds.center();
                let outer = f32::from(bounds.size.width.min(bounds.size.height)) / 2.;
                let inner = outer * 0.68;
                let mut paint = |start: f32, length: f32, gap: f32, color| {
                    // The gap has the same width inside and outside.
                    let edge = |radius: f32| {
                        let gap = gap / 2. / radius;
                        let (from, to) = (start * TAU + gap, (start + length) * TAU - gap);
                        // At least a hairline for a tiny part.
                        let to = to.max(from + 0.5 / radius);
                        let steps = ((to - from) / 0.05).ceil().max(1.) as usize;
                        (0..=steps).map(move |step| {
                            // Starts at the top.
                            let angle = from + (to - from) * step as f32 / steps as f32 - TAU / 4.;
                            let (sin, cos) = angle.sin_cos();
                            center + point(px(radius * cos), px(radius * sin))
                        })
                    };
                    let mut outline: Vec<_> = edge(outer).collect();
                    outline.extend(edge(inner).collect::<Vec<_>>().into_iter().rev());
                    let mut path = PathBuilder::fill();
                    path.add_polygon(&outline, true);
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                };
                let visible = shares.iter().filter(|(_, share)| *share > 0.).count();
                if visible == 0 {
                    paint(0., 1., 0., empty);
                }
                let gap = if visible > 1 { 2. } else { 0. };
                let mut start = 0.;
                for (color, share) in shares {
                    if share > 0. {
                        paint(start, share, gap, color);
                    }
                    start += share;
                }
            },
        )
        .size_full();

        let percent = |size: f64| format!("{}%", (share(size) * 100.).round());
        let legend = self.parts.iter().enumerate().map(|(index, (name, size))| {
            div()
                .flex()
                .items_center()
                .gap(Space::S8)
                .child(block_key(theme.series(index), theme))
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .child(format(*size)),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_end()
                        .w(Space::eights(5))
                        .text_color(theme.text_muted)
                        .child(percent(*size)),
                )
        });
        let description: Vec<_> = self
            .parts
            .iter()
            .map(|(name, size)| format!("{name}: {}, {}", format(*size), percent(*size)))
            .collect();
        div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.label)
            .aria_description(description.join(". "))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap(Space::S24)
            .w_full()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .child(
                div()
                    .relative()
                    .flex_none()
                    .size(Space::eights(20))
                    .child(ring)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .text_size(theme.title.size)
                                    .line_height(theme.title.line_height)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format(total)),
                            )
                            .child(
                                div()
                                    .text_size(theme.small.size)
                                    .line_height(theme.small.line_height)
                                    .text_color(theme.text_muted)
                                    .child("Total"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(Space::eights(22))
                    .gap(Space::S8)
                    .children(legend),
            )
    }
}
