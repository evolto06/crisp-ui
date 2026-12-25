//! Bar chart comparing amounts across categories.

use gpui::{
    App, Bounds, Corners, ElementId, Pixels, SharedString, Window, fill, point, prelude::*, px,
    size,
};

use super::frame::{Chart, PaintMarks, chart_methods, frame, ticks};

const MAX_BAR_WIDTH: f32 = 24.;
/// Between marks that would touch, such as the bars of one category.
const GAP: f32 = 2.;

/// Compares amounts between categories.
///
/// Give it at most eight series. While the mouse is over a category, or the
/// arrow keys choose one, it shows the exact values.
#[derive(IntoElement)]
pub struct BarChart {
    chart: Chart,
    is_stacked: bool,
}

impl BarChart {
    /// `label` is what a screen reader calls the chart. It isn't drawn, so put
    /// a title above the chart.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        categories: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            chart: Chart::new(id.into(), label.into(), categories),
            is_stacked: false,
        }
    }

    chart_methods!();

    /// Puts the series on top of each other, to compare their totals. The
    /// values can't be negative.
    pub fn stacked(mut self) -> Self {
        self.is_stacked = true;
        self
    }
}

/// The part of a stack that each value takes up, from the lowest to the highest.
fn stack(values: impl IntoIterator<Item = f64>) -> Vec<(f64, f64)> {
    let mut top = 0.;
    let parts = values.into_iter().map(|value| {
        let bottom = top;
        top += if value.is_finite() { value.max(0.) } else { 0. };
        (bottom, top)
    });
    parts.collect()
}

impl RenderOnce for BarChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { chart, is_stacked } = self;
        let count = chart.categories.len();
        let columns: Vec<Vec<(f64, f64)>> = (0..count)
            .map(|index| {
                let values = chart
                    .series
                    .iter()
                    .map(|series| series.values.get(index).copied().unwrap_or(0.));
                if is_stacked {
                    stack(values)
                } else {
                    values.map(|value| (0., value)).collect()
                }
            })
            .collect();
        let ends = columns.iter().flatten().map(|(_, end)| *end);
        let ends = ends.filter(|end| end.is_finite());
        // Bars start at zero, because their length is what people compare.
        let (low, high) = ends.fold((0_f64, 0_f64), |(low, high), end| {
            (low.min(end), high.max(end))
        });
        let marks: PaintMarks = Box::new(move |scale, active, theme, window| {
            for (index, bars) in columns.into_iter().enumerate() {
                let side_by_side = if is_stacked { 1 } else { bars.len().max(1) };
                let slot = f32::from(scale.slot_width());
                let gaps = GAP * (side_by_side - 1) as f32;
                let width = ((slot * 0.7 - gaps) / side_by_side as f32).clamp(1., MAX_BAR_WIDTH);
                let group = width * side_by_side as f32 + gaps;
                if active == Some(index) {
                    let slot = Bounds::new(
                        point(scale.x(index) - px(slot / 2.), scale.bounds.top()),
                        size(px(slot), scale.bounds.size.height),
                    );
                    window.paint_quad(fill(slot, theme.text.opacity(0.06)));
                }
                let last = bars.len() - 1;
                for (series, (start, end)) in bars.into_iter().enumerate() {
                    if !end.is_finite() || start == end {
                        continue;
                    }
                    let place = if is_stacked { 0 } else { series };
                    let left = scale.x(index) - px(group / 2.) + px((width + GAP) * place as f32);
                    let (mut top, bottom) = (scale.y(end.max(start)), scale.y(end.min(start)));
                    let has_part_above = is_stacked && series < last;
                    if has_part_above && bottom - top > px(GAP * 2.) {
                        top += px(GAP);
                    }
                    let bar =
                        Bounds::from_corners(point(left, top), point(left + px(width), bottom));
                    // Only the end that shows the value is round.
                    let radius = theme.radius.min.min(bar.size.height).min(px(width / 2.));
                    let round = |is_round: bool| if is_round { radius } else { px(0.) };
                    let is_up = end >= start && !has_part_above;
                    let is_down = end < start;
                    window.paint_quad(fill(bar, theme.series(series)).corner_radii(Corners {
                        top_left: round(is_up),
                        top_right: round(is_up),
                        bottom_left: round(is_down),
                        bottom_right: round(is_down),
                    }));
                }
            }
        });
        frame(chart, false, ticks(low, high), marks, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacked_values_start_where_the_last_one_ends() {
        assert_eq!(stack([2., f64::NAN, 3.]), [(0., 2.), (2., 2.), (2., 5.)]);
    }
}
