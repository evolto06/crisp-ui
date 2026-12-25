//! Line and area chart showing how amounts change over categories or time.

use gpui::{
    App, Bounds, ElementId, PathBuilder, Pixels, SharedString, Window, fill, point, prelude::*, px,
    size,
};

use super::frame::{Chart, PaintMarks, chart_methods, frame, paint_dot, paint_line, ticks};

/// Shows how amounts change, usually over time.
///
/// Give it at most eight series, and a value that isn't a number for a gap.
/// While the mouse is over a category, or the arrow keys choose one, it shows
/// the exact values.
#[derive(IntoElement)]
pub struct LineChart {
    chart: Chart,
    is_area: bool,
}

impl LineChart {
    /// `label` is what a screen reader calls the chart. It isn't drawn, so put
    /// a title above the chart.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        categories: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            chart: Chart::new(id.into(), label.into(), categories),
            is_area: false,
        }
    }

    chart_methods!();

    /// Colors the area below the line, for a single series.
    pub fn area(mut self) -> Self {
        self.is_area = true;
        self
    }
}

impl RenderOnce for LineChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { chart, is_area } = self;
        let is_area = is_area && chart.series.len() == 1;
        let (mut low, mut high) = chart
            .values()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
                (low.min(value), high.max(value))
            });
        // Starts at zero, unless that would flatten the line. An area always
        // does, because its size means something.
        if is_area || (low > 0. && low < high / 2.) {
            low = low.min(0.);
            high = high.max(0.);
        }
        let ticks = ticks(low, high);
        let lines: Vec<Vec<f64>> = chart
            .series
            .iter()
            .map(|series| series.values.clone())
            .collect();
        let marks: PaintMarks = Box::new(move |scale, active, theme, window| {
            if let Some(active) = active {
                let line = Bounds::new(
                    point(scale.x(active), scale.bounds.top()),
                    size(px(1.), scale.bounds.size.height),
                );
                window.paint_quad(fill(line, theme.control_border));
            }
            let lines: Vec<Vec<_>> = lines
                .iter()
                .map(|values| {
                    let place = |(index, value): (usize, &f64)| {
                        let position = point(scale.x(index), scale.y(*value));
                        value.is_finite().then_some(position)
                    };
                    values
                        .iter()
                        .take(scale.count)
                        .enumerate()
                        .map(place)
                        .collect()
                })
                .collect();
            if is_area {
                for part in lines[0].split(Option::is_none) {
                    let points: Vec<_> = part.iter().copied().flatten().collect();
                    let (Some(first), Some(last)) = (points.first(), points.last()) else {
                        continue;
                    };
                    let zero = scale.y(0.);
                    let mut outline = vec![point(first.x, zero)];
                    outline.extend(&points);
                    outline.push(point(last.x, zero));
                    let mut area = PathBuilder::fill();
                    area.add_polygon(&outline, true);
                    if points.len() > 1
                        && let Ok(area) = area.build()
                    {
                        window.paint_path(area, theme.series(0).opacity(0.12));
                    }
                }
            }
            for (index, points) in lines.iter().enumerate() {
                paint_line(points, theme.series(index), window);
            }
            // The dots go last, so that no line crosses them.
            for (index, points) in lines.iter().enumerate() {
                let color = theme.series(index);
                for (place, position) in points.iter().enumerate() {
                    // A value between two gaps has no line.
                    let is_alone = position.is_some()
                        && place
                            .checked_sub(1)
                            .is_none_or(|before| points[before].is_none())
                        && points.get(place + 1).is_none_or(Option::is_none);
                    if let Some(position) = position
                        && (is_alone || active == Some(place))
                    {
                        paint_dot(*position, color, theme.surface, window);
                    }
                }
            }
        });
        frame(chart, true, ticks, marks, window, cx)
    }
}
