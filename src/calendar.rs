use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, KeyDownEvent, Role, SharedString, Window, div, prelude::*, px,
};
use jiff::{
    Span, ToSpan, Zoned,
    civil::{Date, Weekday},
};

use crate::{
    Button, ButtonVariant, Icon, Space, Theme,
    accessible::accessible,
    focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    nested::control_radius,
};

type ChangeHandler = Rc<dyn Fn(Date, &mut Window, &mut App)>;

/// Seven days of 40 pixels.
const COLUMNS: usize = 7;
const ROWS: usize = 6;
/// How many years are shown together.
const YEARS: i16 = 12;

/// The days of a month, to choose one from.
///
/// The button with the name of the month shows the months, and then the years,
/// so a date long ago is only a few clicks away. The arrow keys move by a day
/// or a week, and Page Up and Page Down by a month.
///
/// Use a [`DatePicker`](crate::DatePicker) in a form.
#[derive(IntoElement)]
pub struct Calendar {
    id: ElementId,
    value: Option<Date>,
    limits: Limits,
    first_weekday: Weekday,
    on_change: Option<ChangeHandler>,
}

/// The first and last day that can be chosen.
#[derive(Clone, Copy, Default)]
pub(crate) struct Limits {
    pub min: Option<Date>,
    pub max: Option<Date>,
}

impl Limits {
    fn clamp(&self, date: Date) -> Date {
        let date = self.min.map_or(date, |min| date.max(min));
        self.max.map_or(date, |max| date.min(max))
    }

    /// Whether any day from `first` to `last` can be chosen.
    fn overlap(&self, first: Date, last: Date) -> bool {
        self.min.is_none_or(|min| last >= min) && self.max.is_none_or(|max| first <= max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum View {
    Days,
    Months,
    Years,
}

struct CalendarState {
    /// What the arrow keys move. Its month is the one that is shown.
    cursor: Date,
    view: View,
    /// The last value, to follow a change that came from outside.
    value: Option<Date>,
}

impl Calendar {
    pub fn new(id: impl Into<ElementId>, value: Option<Date>) -> Self {
        Self {
            id: id.into(),
            value,
            limits: Limits::default(),
            first_weekday: Weekday::Monday,
            on_change: None,
        }
    }

    /// The first day that can be chosen.
    pub fn min(mut self, date: Date) -> Self {
        self.limits.min = Some(date);
        self
    }

    /// The last day that can be chosen.
    pub fn max(mut self, date: Date) -> Self {
        self.limits.max = Some(date);
        self
    }

    pub(crate) fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The first day of the week. Without it, that is Monday.
    pub fn first_weekday(mut self, weekday: Weekday) -> Self {
        self.first_weekday = weekday;
        self
    }

    /// Called with the day the user chooses.
    pub fn on_change(mut self, handler: impl Fn(Date, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

fn today() -> Date {
    Zoned::now().date()
}

fn move_by(date: Date, span: Span, limits: Limits) -> Date {
    limits.clamp(date.saturating_add(span))
}

fn first_of_year(date: Date) -> Date {
    date.first_of_month()
        .saturating_sub((date.month() - 1).months())
}

/// The first of the years that are shown together with this one.
fn first_of_years(date: Date) -> Date {
    first_of_year(date).saturating_sub(date.year().rem_euclid(YEARS).years())
}

impl View {
    /// The date that a key moves to.
    fn step(self, key: &str, cursor: Date, limits: Limits, first_weekday: Weekday) -> Option<Date> {
        let span = |days: i32, months: i32, years: i32| match self {
            View::Days => days.days(),
            View::Months => months.months(),
            View::Years => years.years(),
        };
        let span = match key {
            "left" => span(-1, -1, -1),
            "right" => span(1, 1, 1),
            "up" => span(-7, -3, -3),
            "down" => span(7, 3, 3),
            "pageup" => self.page(-1),
            "pagedown" => self.page(1),
            "home" if self == View::Days => {
                (-i32::from(first_weekday.until(cursor.weekday()))).days()
            }
            "end" if self == View::Days => {
                (6 - i32::from(first_weekday.until(cursor.weekday()))).days()
            }
            _ => return None,
        };
        Some(move_by(cursor, span, limits))
    }

    /// As far as the buttons beside the title go.
    fn page(self, direction: i32) -> Span {
        match self {
            View::Days => direction.months(),
            View::Months => direction.years(),
            View::Years => (direction * i32::from(YEARS)).years(),
        }
    }

    /// The first and last day that are shown, without the days of other months.
    fn range(self, cursor: Date) -> (Date, Date) {
        let first = match self {
            View::Days => cursor.first_of_month(),
            View::Months => first_of_year(cursor),
            View::Years => first_of_years(cursor),
        };
        (
            first,
            first.saturating_add(self.page(1)).saturating_sub(1.day()),
        )
    }
}

/// A day, month or year.
struct Cell {
    date: Date,
    label: SharedString,
    /// What a screen reader says.
    name: SharedString,
    is_selected: bool,
    is_now: bool,
    is_usable: bool,
    /// A day of the month before or after.
    is_outside: bool,
}

impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let limits = self.limits;
        let value = self.value;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| CalendarState {
            cursor: limits.clamp(value.unwrap_or_else(today)),
            view: View::Days,
            value,
        });
        if state.read(cx).value != value {
            state.update(cx, |state, _| {
                state.value = value;
                state.cursor = limits.clamp(value.unwrap_or(state.cursor));
            });
        }
        let CalendarState { cursor, view, .. } = *state.read(cx);
        let first_weekday = self.first_weekday;
        let show = {
            let state = state.clone();
            Rc::new(move |cursor: Date, view: View, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.cursor = cursor;
                    state.view = view;
                    cx.notify();
                })
            })
        };
        let on_change = self.on_change;
        let choose = {
            let show = show.clone();
            Rc::new(
                move |date: Date, window: &mut Window, cx: &mut App| match view {
                    View::Years => show(limits.clamp(date), View::Months, cx),
                    View::Months => show(limits.clamp(date), View::Days, cx),
                    View::Days => {
                        show(date, View::Days, cx);
                        if let Some(on_change) = &on_change {
                            on_change(date, window, cx);
                        }
                    }
                },
            )
        };

        let radius = control_radius(cx);
        let theme = Theme::get(cx);
        let today = today();
        let (first, last) = view.range(cursor);
        let title: SharedString = match view {
            View::Days => first.strftime("%B %Y").to_string().into(),
            View::Months => first.year().to_string().into(),
            View::Years => format!("{} to {}", first.year(), last.year()).into(),
        };
        let cells: Vec<Cell> = match view {
            View::Days => {
                let before = i32::from(first_weekday.until(first.weekday()));
                let start = first.saturating_sub(before.days());
                (0..(ROWS * COLUMNS) as i32)
                    .map(|index| {
                        let date = start.saturating_add(index.days());
                        Cell {
                            date,
                            label: date.day().to_string().into(),
                            name: long_date(date),
                            is_selected: Some(date) == value,
                            is_now: date == today,
                            is_usable: limits.overlap(date, date),
                            is_outside: date.first_of_month() != first,
                        }
                    })
                    .collect()
            }
            View::Months | View::Years => (0..12)
                .map(|index: i32| {
                    let is_year = view == View::Years;
                    let unit = |count: i32| {
                        if is_year {
                            count.years()
                        } else {
                            count.months()
                        }
                    };
                    let start = first.saturating_add(unit(index));
                    let end = start.saturating_add(unit(1)).saturating_sub(1.day());
                    let (format, name) = if is_year {
                        ("%Y", "%Y")
                    } else {
                        ("%b", "%B %Y")
                    };
                    // Keeps the day of the month where that is possible.
                    let distance = if is_year {
                        i32::from(start.year()) - i32::from(cursor.year())
                    } else {
                        i32::from(start.month()) - i32::from(cursor.month())
                    };
                    Cell {
                        date: cursor.saturating_add(unit(distance)),
                        label: start.strftime(format).to_string().into(),
                        name: start.strftime(name).to_string().into(),
                        is_selected: value.is_some_and(|value| (start..=end).contains(&value)),
                        is_now: (start..=end).contains(&today),
                        is_usable: limits.overlap(start, end),
                        is_outside: false,
                    }
                })
                .collect(),
        };
        let is_days = view == View::Days;
        let columns = if is_days { COLUMNS } else { 3 };
        let (hover, pressed) = (theme.hover, theme.border);
        let rows: Vec<Vec<Cell>> = {
            let mut cells = cells.into_iter();
            std::iter::from_fn(|| {
                let row: Vec<_> = cells.by_ref().take(columns).collect();
                (!row.is_empty()).then_some(row)
            })
            .collect()
        };
        let rows = rows.into_iter().map(|row| {
            div()
                .flex()
                .flex_1()
                .items_center()
                .children(row.into_iter().map(|cell| {
                    let date = cell.date;
                    let is_cursor = date == cursor;
                    let is_usable = cell.is_usable;
                    let choose = choose.clone();
                    let element = div()
                        .id(cell.name.clone())
                        .role(Role::GridCell)
                        .aria_label(cell.name)
                        .aria_selected(cell.is_selected)
                        .when(is_cursor, |cell| cell.aria_active_descendant())
                        .relative()
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .h(theme.min_target)
                        .rounded(radius)
                        .map(|element| {
                            if cell.is_selected && is_usable {
                                element
                                    .bg(theme.primary.background())
                                    .text_color(theme.primary.text)
                                    .font_weight(FontWeight::MEDIUM)
                            } else if !is_usable {
                                element.text_color(theme.text_muted).line_through()
                            } else if cell.is_now {
                                element
                                    .text_color(theme.text_accent)
                                    .font_weight(FontWeight::SEMIBOLD)
                            } else if cell.is_outside {
                                element.text_color(theme.text_muted)
                            } else {
                                element
                            }
                        })
                        .map(|element| {
                            if !is_usable {
                                return element.cursor_not_allowed();
                            }
                            element
                                .cursor_pointer()
                                .when(!cell.is_selected, |element| {
                                    element
                                        .hover(move |style| style.bg(hover))
                                        .active(move |style| style.bg(pressed))
                                })
                                .on_click(move |_, window, cx| choose(date, window, cx))
                        })
                        .child(cell.label)
                        .when(is_cursor && shows_focus, |cell| {
                            cell.child(focus_ring(radius, px(0.), theme))
                        });
                    accessible(element, move |node| {
                        if !is_usable {
                            node.set_disabled();
                        }
                    })
                }))
        });
        let weekdays = is_days.then(|| {
            div()
                .flex()
                .items_center()
                .h(Space::S24)
                .text_size(theme.small.size)
                .text_color(theme.text_muted)
                .children(first_weekday.cycle_forward().take(COLUMNS).map(|day| {
                    div()
                        .flex()
                        .flex_1()
                        .justify_center()
                        .child(weekday_name(day))
                }))
        });

        let turn = |id: &'static str, label: &'static str, icon: Icon, direction: i32| {
            let target = cursor.saturating_add(view.page(direction));
            let (first, last) = view.range(target);
            let show = show.clone();
            Button::new(id, label)
                .variant(ButtonVariant::Ghost)
                .icon(icon)
                .icon_only()
                .disabled(!limits.overlap(first, last))
                .on_click(move |_, _, cx| show(limits.clamp(target), view, cx))
        };
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(Space::S4)
            .child(turn("previous", "Previous", Icon::ChevronLeft, -1))
            .child(
                Button::new("title", title)
                    .variant(ButtonVariant::Ghost)
                    .on_click({
                        let show = show.clone();
                        move |_, _, cx| {
                            let next = match view {
                                View::Days => View::Months,
                                View::Months => View::Years,
                                View::Years => View::Days,
                            };
                            show(cursor, next, cx);
                        }
                    }),
            )
            .child(turn("next", "Next", Icon::ChevronRight, 1));
        let grid = div()
            .id("grid")
            .role(Role::Grid)
            .aria_label("Calendar")
            .track_focus(&focus)
            .relative()
            .flex()
            .flex_col()
            // Every view has the same height, so that nothing jumps.
            .h(theme.min_target * ROWS as f32 + Space::S24.px())
            .children(weekdays)
            .children(rows)
            .child(reveal_when_focused(&focus))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if matches!(key, "enter" | "space") {
                    cx.stop_propagation();
                    choose(cursor, window, cx);
                } else if let Some(next) = view.step(key, cursor, limits, first_weekday) {
                    cx.stop_propagation();
                    show(next, view, cx);
                }
            });
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(Space::S8)
            .w(theme.min_target * COLUMNS as f32)
            .max_w_full()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .child(header)
            .child(grid)
    }
}

/// Such as "25 December 2026", which is clear in every country.
pub(crate) fn long_date(date: Date) -> SharedString {
    date.strftime("%-d %B %Y").to_string().into()
}

fn weekday_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "Mon",
        Weekday::Tuesday => "Tue",
        Weekday::Wednesday => "Wed",
        Weekday::Thursday => "Thu",
        Weekday::Friday => "Fri",
        Weekday::Saturday => "Sat",
        Weekday::Sunday => "Sun",
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext, point};
    use jiff::civil::date;

    use super::*;

    #[test]
    fn keys_move_through_the_dates() {
        let step = |view: View, key, from| {
            view.step(key, from, Limits::default(), Weekday::Monday)
                .unwrap()
        };
        // A Friday.
        let day = date(2026, 12, 25);
        assert_eq!(step(View::Days, "down", day), date(2027, 1, 1));
        assert_eq!(step(View::Days, "home", day), date(2026, 12, 21));
        assert_eq!(step(View::Days, "end", day), date(2026, 12, 27));
        assert_eq!(
            step(View::Days, "pagedown", date(2026, 1, 31)),
            date(2026, 2, 28)
        );
        assert_eq!(step(View::Months, "up", day), date(2026, 9, 25));
        assert_eq!(step(View::Years, "pageup", day), date(2014, 12, 25));
        let limits = Limits {
            max: Some(day),
            min: None,
        };
        assert_eq!(
            View::Days.step("right", day, limits, Weekday::Monday),
            Some(day)
        );
    }

    #[test]
    fn years_are_shown_in_the_same_groups() {
        for year in [2016, 2020, 2027] {
            let (first, last) = View::Years.range(date(year, 5, 5));
            assert_eq!((first.year(), last.year()), (2016, 2027));
        }
    }

    struct TestView(Option<Date>);

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().child(
                Calendar::new("calendar", self.0)
                    .min(date(2026, 12, 3))
                    .on_change(cx.processor(|this: &mut Self, date, _, cx| {
                        this.0 = Some(date);
                        cx.notify();
                    })),
            )
        }
    }

    #[gpui::test]
    fn chooses_a_day_in_another_month(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView(Some(date(2026, 12, 25)))
        });
        let value = |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.0.unwrap());
        // December starts on a Tuesday, in the second column.
        let day = |column: f32, row: f32| {
            point(px(40. * column + 20.), px(40. + 8. + 24. + 40. * row + 20.))
        };
        cx.simulate_click(day(2., 0.), Modifiers::none());
        assert_eq!(value(cx), date(2026, 12, 25), "before the first day");
        cx.simulate_click(day(3., 0.), Modifiers::none());
        assert_eq!(value(cx), date(2026, 12, 3));

        // To the months, and then to June of the next year.
        cx.simulate_click(point(px(140.), px(20.)), Modifiers::none());
        cx.simulate_click(point(px(260.), px(20.)), Modifiers::none());
        cx.simulate_keystrokes("tab up up enter right enter");
        assert_eq!(value(cx), date(2027, 6, 4));
    }
}
