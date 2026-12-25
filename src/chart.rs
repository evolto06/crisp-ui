//! Charts with one axis for numbers, and one for categories or dates.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Corners, ElementId, Entity, FontWeight, Hsla, KeyDownEvent,
    PathBuilder, Pixels, Point, Role, SharedString, Window, canvas, deferred, div, fill, point,
    prelude::*, px, relative, size,
};

use crate::{
    Space, Theme,
    focus::{control_focus, focus_ring, overlay, reveal_when_focused, shows_focus},
};

const HEIGHT: Pixels = Space::eights(28).px();
const MAX_BAR_WIDTH: f32 = 24.;
/// Between marks that would touch, such as the bars of one category.
const GAP: f32 = 2.;
const LINE_WIDTH: Pixels = px(2.);

type Format = Rc<dyn Fn(f64) -> SharedString>;

struct Series {
    name: SharedString,
    values: Vec<f64>,
}

/// What every chart here has.
struct Chart {
    id: ElementId,
    label: SharedString,
    categories: Vec<SharedString>,
    series: Vec<Series>,
    format: Format,
    height: Pixels,
}

impl Chart {
    fn new(
        id: ElementId,
        label: SharedString,
        categories: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id,
            label,
            categories: categories.into_iter().map(Into::into).collect(),
            series: Vec::new(),
            format: Rc::new(|value| compact(value).into()),
            height: HEIGHT,
        }
    }

    fn values(&self) -> impl Iterator<Item = f64> {
        let values = self.series.iter().flat_map(|series| &series.values);
        values.copied().filter(|value| value.is_finite())
    }

    /// Each category with its values, for people who can't see the chart.
    fn description(&self) -> SharedString {
        let categories = self.categories.iter().enumerate().map(|(index, category)| {
            let values = self.series.iter().filter_map(|series| {
                let value = series.values.get(index)?;
                Some(format!("{} {}", series.name, (self.format)(*value)))
            });
            format!("{category}: {}", values.collect::<Vec<_>>().join(", "))
        });
        categories.collect::<Vec<_>>().join(". ").into()
    }
}

/// Such as "950", "1,284", "12.9K" and "4.2M".
pub(crate) fn compact(value: f64) -> String {
    let size = value.abs();
    let (scaled, unit) = match size {
        _ if size >= 999_950_000. => (value / 1e9, "B"),
        _ if size >= 999_950. => (value / 1e6, "M"),
        _ if size >= 10_000. => (value / 1e3, "K"),
        _ => (value, ""),
    };
    let decimals = if unit.is_empty() && size >= 100. {
        0
    } else {
        1
    };
    let text = format!("{scaled:.decimals$}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    let digits = text.trim_start_matches('-');
    if unit.is_empty() && digits.len() == 4 && !digits.contains('.') {
        let (thousands, rest) = text.split_at(text.len() - 3);
        return format!("{thousands},{rest}");
    }
    format!("{text}{unit}")
}

/// Round numbers for the axis that enclose all values, from low to high and at
/// equal distances.
fn ticks(low: f64, high: f64) -> Vec<f64> {
    let range = high - low;
    if !range.is_finite() || range <= 0. {
        // All values are the same, so there is no distance to go by.
        return if low == 0. || !low.is_finite() {
            vec![0., 1.]
        } else {
            ticks(low.min(0.), low.max(0.))
        };
    }
    let rough = range / 4.;
    let magnitude = 10_f64.powf(rough.log10().floor());
    let step = [1., 2., 2.5, 5., 10.]
        .map(|factor| factor * magnitude)
        .into_iter()
        .find(|step| *step >= rough * 0.999)
        .unwrap_or(10. * magnitude);
    let first = (low / step + 1e-9).floor() as i64;
    let last = (high / step - 1e-9).ceil() as i64;
    (first..=last).map(|index| index as f64 * step).collect()
}

/// Where things are in the plot.
#[derive(Clone, Copy)]
struct Scale {
    bounds: Bounds<Pixels>,
    count: usize,
    low: f64,
    high: f64,
}

impl Scale {
    fn y(&self, value: f64) -> Pixels {
        let fraction = (value - self.low) / (self.high - self.low);
        self.bounds.bottom() - self.bounds.size.height * fraction as f32
    }

    fn slot_width(&self) -> Pixels {
        self.bounds.size.width / self.count.max(1) as f32
    }

    /// The middle of a category.
    fn x(&self, index: usize) -> Pixels {
        self.bounds.left() + self.slot_width() * (index as f32 + 0.5)
    }
}

type PaintMarks = Box<dyn FnOnce(Scale, Option<usize>, &Theme, &mut Window)>;

#[derive(Default)]
struct ChartState {
    /// The category that the details are shown for.
    active: Option<usize>,
    width: Pixels,
}

/// Draws the legend, the axes and the details, with `marks` inside.
fn frame(
    chart: Chart,
    legend_is_line: bool,
    ticks: Vec<f64>,
    marks: PaintMarks,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let focus = control_focus(&chart.id, window, cx);
    let shows_focus = shows_focus(&focus, window);
    let state = window.use_keyed_state(chart.id.clone(), cx, |_, _| ChartState::default());
    let description = chart.description();
    let theme = Theme::get(cx);
    let count = chart.categories.len();
    let ChartState { active, width } = *state.read(cx);
    let active = active.filter(|index| *index < count);

    let legend = (chart.series.len() > 1).then(|| {
        div()
            .flex()
            .flex_wrap()
            .gap_x(Space::S16)
            .gap_y(Space::S4)
            .children(chart.series.iter().enumerate().map(|(index, series)| {
                let color = theme.series(index);
                div()
                    .flex()
                    .items_center()
                    .gap(Space::S8)
                    .child(if legend_is_line {
                        line_key(color).into_any_element()
                    } else {
                        block_key(color, theme).into_any_element()
                    })
                    .child(series.name.clone())
            }))
    });

    let line_height = theme.small.line_height.px();
    let format = chart.format.clone();
    // One line higher than the plot, so that the middle of each number is at
    // its line in the grid.
    let numbers = div()
        .flex()
        .flex_col()
        .flex_none()
        .items_end()
        .justify_between()
        .h(chart.height + line_height)
        .my(-line_height / 2.)
        .children(ticks.iter().rev().map(|tick| format(*tick)));

    let (low, high) = (ticks[0], ticks[ticks.len() - 1]);
    let grid = theme.border;
    let axis = theme.control_border;
    let paint = canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let scale = Scale {
                bounds,
                count,
                low,
                high,
            };
            for tick in ticks {
                let color = if tick == 0. { axis } else { grid };
                let line = Bounds::new(
                    point(bounds.left(), scale.y(tick)),
                    size(bounds.size.width, px(1.)),
                );
                window.paint_quad(fill(line, color));
            }
            let theme = Theme::get(cx).clone();
            marks(scale, active, &theme, window);
        },
    )
    .size_full();

    let set_active = |state: &Entity<ChartState>, next: Option<usize>, cx: &mut App| {
        if state.read(cx).active != next {
            state.update(cx, |state, cx| {
                state.active = next;
                cx.notify();
            });
        }
    };
    let slots = (0..count).map(|index| {
        let state = state.clone();
        div()
            .id(index)
            .flex_1()
            .h_full()
            .on_hover(move |is_hovered, _, cx| {
                if *is_hovered {
                    set_active(&state, Some(index), cx);
                } else if state.read(cx).active == Some(index) {
                    set_active(&state, None, cx);
                }
            })
    });
    let details = active.map(|index| details(&chart, index, legend_is_line, theme));

    // Leaves out names that would run into each other.
    let longest = chart.categories.iter().map(|name| name.chars().count());
    let name_width = theme.small.size * 0.6 * longest.max().unwrap_or(0) as f32 + Space::S8.px();
    let every = if width > px(0.) {
        ((name_width * count as f32 / width).ceil() as usize).max(1)
    } else {
        1
    };
    let names = chart.categories.iter().enumerate().map(|(index, name)| {
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .justify_center()
            .whitespace_nowrap()
            .when(index % every == 0, |slot| slot.child(name.clone()))
    });

    let plot = div()
        .id("plot")
        .role(Role::Image)
        .aria_label(chart.label)
        .aria_description(description)
        .track_focus(&focus)
        .relative()
        .w_full()
        .h(chart.height)
        .child(reveal_when_focused(&focus))
        .child(paint)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .children(slots),
        )
        .child(overlay({
            let state = state.clone();
            move |bounds, window, cx| {
                let width = bounds.size.width;
                let has_changed = state.update(cx, |state, _| {
                    std::mem::replace(&mut state.width, width) != width
                });
                if has_changed {
                    window.defer(cx, |window, _| window.refresh());
                }
            }
        }))
        .children(details)
        .when(shows_focus, |plot| {
            plot.child(focus_ring(theme.radius.min, px(0.), theme))
        })
        .on_key_down(move |event: &KeyDownEvent, _, cx| {
            if event.keystroke.modifiers.modified() || count == 0 {
                return;
            }
            let last = count - 1;
            let next = match (event.keystroke.key.as_str(), active) {
                ("escape", Some(_)) => None,
                ("home", _) | ("right", None) => Some(0),
                ("end", _) | ("left", None) => Some(last),
                ("right", Some(active)) => Some((active + 1).min(last)),
                ("left", Some(active)) => Some(active.saturating_sub(1)),
                _ => return,
            };
            cx.stop_propagation();
            set_active(&state, next, cx);
        });
    div()
        .id(chart.id)
        .flex()
        .flex_col()
        .gap(Space::S16)
        .w_full()
        .text_size(theme.small.size)
        .line_height(theme.small.line_height)
        .text_color(theme.text_muted)
        .children(legend)
        .child(
            div()
                .flex()
                .gap(Space::S8)
                // Half of the highest number is above the plot.
                .pt(line_height / 2.)
                .child(numbers)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(Space::S8)
                        .child(plot)
                        .child(div().flex().w_full().children(names)),
                ),
        )
}

pub(crate) fn block_key(color: Hsla, theme: &Theme) -> impl IntoElement + use<> {
    div()
        .flex_none()
        .size(Space::S8)
        .rounded(theme.radius.min / 2.)
        .bg(color)
}

fn line_key(color: Hsla) -> impl IntoElement {
    div().flex_none().w(Space::S16).h(LINE_WIDTH).bg(color)
}

/// All values of one category, next to its place in the plot.
fn details(chart: &Chart, index: usize, is_line: bool, theme: &Theme) -> AnyElement {
    let count = chart.categories.len() as f32;
    let middle = (index as f32 + 0.5) / count;
    let rows = chart
        .series
        .iter()
        .enumerate()
        .filter_map(|(series, data)| {
            let value = data.values.get(index).filter(|value| value.is_finite())?;
            let color = theme.series(series);
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(Space::S8)
                    .child(if is_line {
                        line_key(color).into_any_element()
                    } else {
                        block_key(color, theme).into_any_element()
                    })
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child((chart.format)(*value)),
                    )
                    .child(data.name.clone()),
            )
        });
    let panel = div()
        .flex()
        .flex_col()
        .gap(Space::S4)
        .p(Space::S8.inside(theme.border_width))
        .rounded(theme.radius.control)
        .border(theme.border_width)
        .border_color(theme.border)
        .bg(theme.surface)
        .shadow(theme.card_shadows())
        .whitespace_nowrap()
        .text_color(theme.text_muted)
        .child(chart.categories[index].clone())
        .children(rows);
    // On the side with more room, so that it stays inside the plot.
    let place = div().absolute().top_0().mx(Space::S16);
    let place = if middle < 0.5 {
        place.left(relative(middle))
    } else {
        place.right(relative(1. - middle))
    };
    place
        .child(deferred(panel).with_priority(5))
        .into_any_element()
}

/// Compares amounts between categories.
///
/// Give it at most eight series. While the mouse is over a category, or the
/// arrow keys choose one, it shows the exact values.
#[derive(IntoElement)]
pub struct BarChart {
    chart: Chart,
    is_stacked: bool,
}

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

macro_rules! chart_methods {
    () => {
        /// Adds a set of values, one for each category. Every series has its own
        /// color, by its place in the chart.
        pub fn series(
            mut self,
            name: impl Into<SharedString>,
            values: impl IntoIterator<Item = f64>,
        ) -> Self {
            self.chart.series.push(Series {
                name: name.into(),
                values: values.into_iter().collect(),
            });
            self
        }

        /// How to write a value, for example with a currency. Without it, big
        /// numbers are short, such as "12.9K".
        pub fn format<T: Into<SharedString>>(
            mut self,
            format: impl Fn(f64) -> T + 'static,
        ) -> Self {
            self.chart.format = Rc::new(move |value| format(value).into());
            self
        }

        /// The height without the names below it.
        pub fn height(mut self, height: impl Into<Pixels>) -> Self {
            self.chart.height = height.into();
            self
        }
    };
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

/// Paints a line through the points. `None` leaves a gap.
fn paint_line(points: &[Option<Point<Pixels>>], color: Hsla, window: &mut Window) {
    for part in points.split(|point| point.is_none()) {
        let mut path = PathBuilder::stroke(LINE_WIDTH);
        for (index, position) in part.iter().flatten().enumerate() {
            if index == 0 {
                path.move_to(*position);
            } else {
                path.line_to(*position);
            }
        }
        if part.len() > 1
            && let Ok(path) = path.build()
        {
            window.paint_path(path, color);
        }
    }
}

/// A dot with a ring in the color behind it, so that it stands out on a line.
fn paint_dot(position: Point<Pixels>, color: Hsla, surface: Hsla, window: &mut Window) {
    for (radius, color) in [(px(6.), surface), (px(4.), color)] {
        let dot = Bounds::centered_at(position, size(radius * 2., radius * 2.));
        window.paint_quad(fill(dot, color).corner_radii(radius));
    }
}

/// A line without axes that fills its parent, with a dot at its last value.
pub(crate) fn small_line(values: Vec<f64>, color: Hsla, surface: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let finite = values.iter().copied().filter(|value| value.is_finite());
            let (low, high) = finite
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
                    (low.min(value), high.max(value))
                });
            // Room for the dot.
            let bounds = bounds.inset(px(6.));
            let last = values.len().saturating_sub(1).max(1) as f32;
            let points: Vec<_> = values
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    let height = if high > low {
                        ((value - low) / (high - low)) as f32
                    } else {
                        0.5
                    };
                    value.is_finite().then(|| {
                        point(
                            bounds.left() + bounds.size.width * (index as f32 / last),
                            bounds.bottom() - bounds.size.height * height,
                        )
                    })
                })
                .collect();
            paint_line(&points, color, window);
            if let Some(end) = points.into_iter().flatten().next_back() {
                paint_dot(end, color, surface, window);
            }
        },
    )
    .size_full()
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
                for part in lines[0].split(|point| point.is_none()) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_have_round_numbers() {
        assert_eq!(ticks(0., 87.), [0., 25., 50., 75., 100.]);
        assert_eq!(ticks(0., 100.), [0., 25., 50., 75., 100.]);
        assert_eq!(ticks(-30., 45.), [-40., -20., 0., 20., 40., 60.]);
        assert_eq!(ticks(0., 0.), [0., 1.]);
        assert_eq!(ticks(7., 7.), [0., 2., 4., 6., 8.]);
        assert_eq!(ticks(f64::INFINITY, f64::NEG_INFINITY), [0., 1.]);
        let small = ticks(0., 0.3);
        assert_eq!(
            (small.len(), small[small.len() - 1]),
            (4, 0.30000000000000004)
        );
    }

    #[test]
    fn numbers_are_short() {
        for (value, text) in [
            (0., "0"),
            (2.5, "2.5"),
            (950., "950"),
            (1_284., "1,284"),
            (-1_284., "-1,284"),
            (12_900., "12.9K"),
            (20_000., "20K"),
            (999_990., "1M"),
            (4_200_000., "4.2M"),
        ] {
            assert_eq!(compact(value), text);
        }
    }

    #[test]
    fn stacked_values_start_where_the_last_one_ends() {
        assert_eq!(stack([2., f64::NAN, 3.]), [(0., 2.), (2., 2.), (2., 5.)]);
    }
}
