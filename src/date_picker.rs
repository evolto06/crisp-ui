use std::rc::Rc;

use gpui::{App, ElementId, SharedString, Window, prelude::*};
use jiff::civil::{Date, Weekday};

use crate::{
    Calendar, Icon, Popover,
    calendar::{Limits, long_date},
    focus::Dismiss,
    popover::FieldTrigger,
};

type ChangeHandler = Rc<dyn Fn(Date, &mut Window, &mut App)>;

/// A field that opens a [`Calendar`].
#[derive(IntoElement)]
pub struct DatePicker {
    id: ElementId,
    label: SharedString,
    value: Option<Date>,
    limits: Limits,
    first_weekday: Weekday,
    on_change: Option<ChangeHandler>,
}

impl DatePicker {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: Option<Date>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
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

impl RenderOnce for DatePicker {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let on_change = self.on_change;
        Popover::new(self.id, self.label)
            .field(FieldTrigger {
                value: self.value.map_or("Choose a date".into(), long_date),
                is_placeholder: self.value.is_none(),
                swatch: None,
                icon: Icon::Calendar,
            })
            .child(
                Calendar::new("calendar", self.value)
                    .limits(self.limits)
                    .first_weekday(self.first_weekday)
                    .on_change(move |date, window, cx| {
                        window.dispatch_action(Box::new(Dismiss), cx);
                        if let Some(on_change) = &on_change {
                            on_change(date, window, cx);
                        }
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, div, point, px};
    use jiff::civil::date;

    use super::*;

    struct TestView(Option<Date>);

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(
                    DatePicker::new("date", "Start", self.0).on_change(cx.processor(
                        |this: &mut Self, date, _, cx| {
                            this.0 = Some(date);
                            cx.notify();
                        },
                    )),
                )
        }
    }

    #[gpui::test]
    fn choosing_a_day_closes_the_calendar(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView(Some(date(2026, 12, 25)))
        });
        // Below the label.
        let field = point(px(40.), px(24. + 8. + 20.));
        cx.simulate_click(field, Modifiers::none());
        cx.run_until_parked();
        // The panel is 8 below the field, and starts with 16 of padding.
        let first_day = px(24. + 8. + 40. + 8. + 16. + 40. + 8. + 24. + 20.);
        let tuesday = point(px(16. + 40. + 20.), first_day);
        cx.simulate_click(tuesday, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |view, _| view.0),
            Some(date(2026, 12, 1))
        );
        // The calendar is gone, so this doesn't choose another day.
        cx.simulate_click(tuesday + point(px(40.), px(0.)), Modifiers::none());
        assert_eq!(
            view.read_with(cx, |view, _| view.0),
            Some(date(2026, 12, 1))
        );
    }
}
