use std::{ops::RangeInclusive, rc::Rc};

use gpui::{
    AccessibleAction, App, ElementId, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent,
    Orientation, Role, SharedString, Window, div, prelude::*, relative,
};

use crate::{
    Space, Theme,
    accessible::accessible,
    drag::{DragState, MoveHandler, drag_area},
    focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    number,
};

type ChangeHandler = Rc<dyn Fn(f64, &mut Window, &mut App)>;
type Format = Box<dyn Fn(f64) -> SharedString>;

/// A number that is quick to change by dragging, for when the exact value
/// matters less than its effect.
///
/// The arrow keys change it by one step, Page Up and Page Down by ten, and Home
/// and End go to the limits. Use [`NumberInput`](crate::NumberInput) instead
/// when people know the exact number.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    label: SharedString,
    value: f64,
    range: RangeInclusive<f64>,
    step: f64,
    disabled: bool,
    format: Option<Format>,
    on_change: Option<ChangeHandler>,
}

impl Slider {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: f64,
        range: RangeInclusive<f64>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value,
            range,
            step: 1.,
            disabled: false,
            format: None,
            on_change: None,
        }
    }

    /// The value is always a multiple of this. Without it, that is 1.
    pub fn step(mut self, step: f64) -> Self {
        assert!(step > 0., "the step has to be more than zero");
        self.step = step;
        self
    }

    /// Writes the value next to the label, for example with a percent sign.
    pub fn format<T: Into<SharedString>>(mut self, format: impl Fn(f64) -> T + 'static) -> Self {
        self.format = Some(Box::new(move |value| format(value).into()));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the new value, also while the user is still dragging.
    pub fn on_change(mut self, handler: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| DragState::default());
        let theme = Theme::get(cx);
        let limits = [*self.range.start(), *self.range.end()];
        let [min, max] = limits;
        let step = self.step;
        let current = self.value.max(min).min(max);
        let fraction = if max > min {
            ((current - min) / (max - min)) as f32
        } else {
            0.
        };
        let text = match &self.format {
            Some(format) => format(current),
            None => number::format(current, step).into(),
        };

        let set: ChangeHandler = {
            let on_change = self.on_change;
            Rc::new(move |value, window: &mut Window, cx: &mut App| {
                let value = number::snap(value, limits, step);
                if value != current
                    && let Some(on_change) = &on_change
                {
                    on_change(value, window, cx);
                }
            })
        };
        let set_at: MoveHandler = {
            let set = set.clone();
            Rc::new(move |fraction, window, cx| {
                set(min + (max - min) * f64::from(fraction.x), window, cx);
            })
        };

        let is_disabled = self.disabled;
        let fill = if is_disabled {
            theme.disabled
        } else {
            theme.primary
        };
        let thumb_size = Space::S16;
        let round = theme.radius.full;
        let thumb = div()
            .absolute()
            .top((Space::S4.px() - thumb_size.px()) / 2.)
            .left(relative(fraction))
            .ml(-thumb_size.px() / 2.)
            .size(thumb_size)
            .rounded(round)
            .border(theme.border_width)
            .border_color(fill.border)
            .map(|thumb| {
                if is_disabled {
                    thumb.bg(fill.border)
                } else {
                    thumb.bg(fill.background())
                }
            })
            .when(!is_disabled, |thumb| {
                thumb.shadow(theme.control_shadows(&fill))
            })
            .when(shows_focus, |thumb| {
                thumb.child(focus_ring(round, theme.border_width, theme))
            });
        // The line goes on to where the thumb's edge can get, so that it lines up
        // with what is above and below the slider.
        let overhang = thumb_size.px() / 2.;
        let line = || {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(-overhang)
                .rounded(round)
        };
        let track = div()
            .relative()
            .w_full()
            .h(Space::S4)
            .child(line().right(-overhang).bg(if is_disabled {
                theme.hover
            } else {
                theme.border
            }))
            .child(line().right(relative(1. - fraction)).map(|filled| {
                if is_disabled {
                    filled.bg(fill.border)
                } else {
                    filled.bg(fill.background())
                }
            }))
            .child(drag_area(state.clone(), set_at.clone()))
            .child(thumb);

        let element = div()
            .id(self.id)
            .role(Role::Slider)
            .aria_label(self.label.clone())
            .aria_orientation(Orientation::Horizontal)
            .aria_numeric_value(current)
            .aria_min_numeric_value(min)
            .aria_max_numeric_value(max)
            .aria_numeric_value_step(step)
            .aria_value(text.clone())
            .flex()
            .items_center()
            .h(theme.min_target)
            // The middle of the thumb reaches the ends of the track.
            .px(overhang)
            .child(track)
            .map(|slider| {
                if is_disabled {
                    return slider.cursor_not_allowed();
                }
                slider
                    .track_focus(&focus)
                    .child(reveal_when_focused(&focus))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, {
                        let set_at = set_at.clone();
                        move |event: &MouseDownEvent, window, cx| {
                            state.update(cx, |state, _| state.is_dragging = true);
                            let fraction = state.read(cx).fraction(event.position);
                            set_at(fraction, window, cx);
                            window.refresh();
                        }
                    })
                    .on_a11y_action(AccessibleAction::Increment, {
                        let set = set.clone();
                        move |_, window, cx| set(current + step, window, cx)
                    })
                    .on_a11y_action(AccessibleAction::Decrement, {
                        let set = set.clone();
                        move |_, window, cx| set(current - step, window, cx)
                    })
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let next = match event.keystroke.key.as_str() {
                            "right" | "up" => current + step,
                            "left" | "down" => current - step,
                            "pageup" => current + step * 10.,
                            "pagedown" => current - step * 10.,
                            "home" => min,
                            "end" => max,
                            _ => return,
                        };
                        cx.stop_propagation();
                        set(next, window, cx);
                    })
            });
        div()
            .flex()
            .flex_col()
            .w_full()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(if is_disabled {
                theme.text_muted
            } else {
                theme.text
            })
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap(Space::S16)
                    .child(div().font_weight(FontWeight::MEDIUM).child(self.label))
                    .child(div().flex_none().child(text)),
            )
            .child(accessible(element, move |node| {
                if is_disabled {
                    node.set_disabled();
                }
            }))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, point, px};

    use super::*;

    struct TestView(f64);

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(116.)).child(
                Slider::new("slider", "Attack buff", self.0, 0.0..=100.)
                    .step(5.)
                    .on_change(cx.processor(|this: &mut Self, value, _, cx| {
                        this.0 = value;
                        cx.notify();
                    })),
            )
        }
    }

    #[gpui::test]
    fn drags_and_steps(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView(50.)
        });
        // The track is 100 pixels wide and starts at 8.
        let at = |x: f32| point(px(8. + x), px(24. + 20.));
        cx.simulate_mouse_down(at(21.), MouseButton::Left, Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.0), 20.);
        let far_below = point(px(8. + 78.), px(400.));
        cx.simulate_mouse_move(far_below, MouseButton::Left, Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.0), 80.);
        cx.simulate_mouse_up(far_below, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(at(0.), None, Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.0), 80.);

        cx.simulate_keystrokes("right");
        assert_eq!(view.read_with(cx, |view, _| view.0), 85.);
        cx.simulate_keystrokes("pageup right");
        assert_eq!(view.read_with(cx, |view, _| view.0), 100.);
        cx.simulate_keystrokes("home");
        assert_eq!(view.read_with(cx, |view, _| view.0), 0.);
    }
}
