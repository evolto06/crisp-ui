use gpui::{
    AccessibleAction, AnyElement, App, Bounds, DispatchPhase, ElementId, Entity, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Orientation, Pixels, Role, Window,
    canvas, div, prelude::*, px,
};

use crate::{
    Space, Theme,
    focus::{control_focus, reveal_when_focused, shows_focus},
};

/// How wide the strip is that can be dragged. Only the line in its middle is
/// drawn.
const HANDLE_WIDTH: Pixels = Space::S16.px();

/// Two areas with a line between them that the user can drag.
///
/// The arrow keys move the line too, and a double click puts it back. It fills
/// its parent, and remembers the size for as long as it is drawn.
#[derive(IntoElement)]
pub struct SplitPanels {
    id: ElementId,
    first: AnyElement,
    second: AnyElement,
    axis: Orientation,
    size: Pixels,
    min_sizes: [Pixels; 2],
}

#[derive(Default)]
struct SplitState {
    /// What the user has chosen for the first area.
    size: Option<Pixels>,
    bounds: Bounds<Pixels>,
    /// While the line is dragged, how far from it the mouse grabbed it.
    grabbed_at: Option<Pixels>,
}

impl SplitPanels {
    /// The first area is on the left.
    pub fn new(
        id: impl Into<ElementId>,
        first: impl IntoElement,
        second: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            first: first.into_any_element(),
            second: second.into_any_element(),
            axis: Orientation::Horizontal,
            size: Space::eights(32).px(),
            min_sizes: [Space::eights(15).px(); 2],
        }
    }

    /// Puts the first area above the second one.
    pub fn vertical(mut self) -> Self {
        self.axis = Orientation::Vertical;
        self
    }

    /// The width or height of the first area until the user changes it.
    pub fn initial_size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into();
        self
    }

    /// The least width or height of both areas.
    pub fn min_sizes(mut self, first: impl Into<Pixels>, second: impl Into<Pixels>) -> Self {
        self.min_sizes = [first.into(), second.into()];
        self
    }
}

impl RenderOnce for SplitPanels {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle_id = ElementId::from((self.id.clone(), "handle"));
        let focus = control_focus(&handle_id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| SplitState::default());
        let theme = Theme::get(cx);
        let is_row = self.axis == Orientation::Horizontal;
        let bounds = state.read(cx).bounds;
        let is_dragging = state.read(cx).grabbed_at.is_some();
        let length = if is_row {
            bounds.size.width
        } else {
            bounds.size.height
        };
        let [min, min_second] = self.min_sizes;
        // When there isn't room for both, the first area keeps its least size.
        let max = (length - min_second).max(min);
        let initial = self.size;
        let size = state.read(cx).size.unwrap_or(initial).max(min).min(max);

        let set = {
            let state = state.clone();
            move |size: Option<Pixels>, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.size = size.map(|size| size.max(min).min(max));
                    cx.notify();
                })
            }
        };
        let along = move |position: gpui::Point<Pixels>| {
            if is_row {
                position.x - bounds.left()
            } else {
                position.y - bounds.top()
            }
        };

        let is_active = is_dragging || shows_focus;
        let accent = theme.text_accent;
        let group = "split-handle";
        let marker = div()
            .absolute()
            .map(|marker| {
                let offset = (HANDLE_WIDTH - Space::S4.px()) / 2.;
                if is_row {
                    marker.top_0().left(offset).h_full().w(Space::S4)
                } else {
                    marker.left_0().top(offset).w_full().h(Space::S4)
                }
            })
            .when(is_active, |marker| marker.bg(accent))
            .group_hover(group, move |style| style.bg(accent));
        let handle = div()
            .id(handle_id)
            .group(group)
            .role(Role::Splitter)
            .aria_label("Resize")
            .aria_orientation(if is_row {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            })
            .aria_numeric_value(f32::from(size).into())
            .aria_min_numeric_value(f32::from(min).into())
            .aria_max_numeric_value(f32::from(max).into())
            .on_a11y_action(AccessibleAction::Increment, {
                let set = set.clone();
                move |_, _, cx| set(Some(size + Space::S16.px()), cx)
            })
            .on_a11y_action(AccessibleAction::Decrement, {
                let set = set.clone();
                move |_, _, cx| set(Some(size - Space::S16.px()), cx)
            })
            .absolute()
            .map(|handle| {
                let start = size - HANDLE_WIDTH / 2.;
                if is_row {
                    handle
                        .top_0()
                        .left(start)
                        .h_full()
                        .w(HANDLE_WIDTH)
                        .cursor_col_resize()
                } else {
                    handle
                        .left_0()
                        .top(start)
                        .w_full()
                        .h(HANDLE_WIDTH)
                        .cursor_row_resize()
                }
            })
            .occlude()
            .track_focus(&focus)
            .child(reveal_when_focused(&focus))
            .on_mouse_down(MouseButton::Left, {
                let state = state.clone();
                let set = set.clone();
                move |event: &MouseDownEvent, window, cx| {
                    if event.click_count == 2 {
                        set(None, cx);
                        return;
                    }
                    let grabbed_at = along(event.position) - size;
                    state.update(cx, |state, _| state.grabbed_at = Some(grabbed_at));
                    window.refresh();
                }
            })
            .on_key_down({
                let set = set.clone();
                move |event: &KeyDownEvent, _, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let step = Space::S16.px();
                    let next = match (event.keystroke.key.as_str(), is_row) {
                        ("left", true) | ("up", false) => size - step,
                        ("right", true) | ("down", false) => size + step,
                        ("home", _) => min,
                        ("end", _) => max,
                        _ => return,
                    };
                    cx.stop_propagation();
                    set(Some(next), cx);
                }
            })
            .child(marker);

        let line = div().flex_none().bg(theme.border).map(|line| {
            if is_row {
                line.w(theme.border_width).h_full()
            } else {
                line.h(theme.border_width).w_full()
            }
        });
        let first = div()
            .flex()
            .flex_col()
            .flex_none()
            .overflow_hidden()
            .map(|first| {
                if is_row {
                    first.w(size).h_full()
                } else {
                    first.h(size).w_full()
                }
            })
            .child(self.first);
        let second = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(self.second);
        div()
            .id(self.id)
            .relative()
            .flex()
            .when(!is_row, |split| split.flex_col())
            .size_full()
            .min_h_0()
            .child(follow_drag(state, move |position, grabbed_at, cx| {
                set(Some(along(position) - grabbed_at), cx)
            }))
            .child(first)
            .child(line)
            .child(second)
            .child(handle)
    }
}

/// Learns the size of the whole split, and follows the mouse while the line is
/// dragged, also outside the split.
fn follow_drag(
    state: Entity<SplitState>,
    drag_to: impl Fn(gpui::Point<Pixels>, Pixels, &mut App) + 'static,
) -> impl IntoElement {
    canvas(
        {
            let state = state.clone();
            move |bounds, window, cx| {
                let has_changed = state.update(cx, |state, _| {
                    std::mem::replace(&mut state.bounds, bounds) != bounds
                });
                if has_changed {
                    // The first area may no longer fit.
                    window.defer(cx, |window, _| window.refresh());
                }
            }
        },
        move |_, _, window, cx| {
            let Some(grabbed_at) = state.read(cx).grabbed_at else {
                return;
            };
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    drag_to(event.position, grabbed_at, cx);
                    cx.stop_propagation();
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    state.update(cx, |state, _| state.grabbed_at = None);
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .top(px(0.))
    .left(px(0.))
    .size_full()
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, point, size};

    use super::*;

    struct TestView;

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let second = div().size_full().debug_selector(|| "second".into());
            SplitPanels::new("split", div(), second)
                .initial_size(px(200.))
                .min_sizes(px(100.), px(100.))
        }
    }

    #[gpui::test]
    fn the_line_can_be_dragged_and_keeps_both_areas(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView
        });
        cx.simulate_resize(size(px(600.), px(300.)));
        cx.run_until_parked();
        let left = |cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            // The line is one pixel wide.
            cx.debug_bounds("second").unwrap().left() - px(1.)
        };
        assert_eq!(left(cx), px(200.));
        let none = Modifiers::none();
        cx.simulate_mouse_down(point(px(205.), px(50.)), MouseButton::Left, none);
        cx.simulate_mouse_move(point(px(305.), px(50.)), MouseButton::Left, none);
        assert_eq!(left(cx), px(300.));
        cx.simulate_mouse_move(point(px(900.), px(50.)), MouseButton::Left, none);
        assert_eq!(left(cx), px(500.));
        cx.simulate_mouse_up(point(px(900.), px(50.)), MouseButton::Left, none);
        // A smaller window takes the room from the first area.
        cx.simulate_resize(size(px(400.), px(300.)));
        assert_eq!(left(cx), px(300.));
        cx.simulate_keystrokes("left");
        assert_eq!(left(cx), px(284.));
        cx.simulate_keystrokes("home");
        assert_eq!(left(cx), px(100.));
    }
}
