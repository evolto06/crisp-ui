use std::rc::Rc;

use gpui::{
    App, BoxShadow, ElementId, FontWeight, KeyDownEvent, Role, SharedString, Toggled, Window,
    black, div, prelude::*, px,
};

use crate::{
    Container, Edge, Space, Theme,
    corners::accent_bar,
    focus::{choice_for_key, control_focus, focus_ring, reveal_when_focused, shows_focus},
    nested::control_radius,
};

type ChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A row of options where exactly one is selected.
///
/// Click an option to select it. With the keyboard, Tab focuses the control and
/// the arrow keys change the selection.
#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    label: SharedString,
    options: Vec<SharedString>,
    selected: usize,
    on_change: Option<ChangeHandler>,
}

impl SegmentedControl {
    /// `label` is what a screen reader calls the control. It isn't drawn.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            on_change: None,
        }
    }

    /// Called with the index of the option the user selects.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let theme = Theme::get(cx);
        let track = Container {
            radius: control_radius(cx),
            padding: Space::S4.px(),
            border_width: px(0.),
        };
        let segment_radius = track.inner_radius(theme.radius.min);
        let segment_height = theme.min_target;
        let count = self.options.len();
        let selected = self.selected;
        let recess = vec![
            BoxShadow::new(px(0.), px(1.), black().opacity(0.12))
                .blur_radius(px(2.))
                .inset(),
        ];
        let on_change = self.on_change;
        let on_key = on_change.clone();

        div()
            .id(self.id)
            .role(Role::RadioGroup)
            .aria_label(self.label)
            .track_focus(&focus)
            .child(reveal_when_focused(&focus))
            .when(shows_focus, |control| {
                control.child(focus_ring(track.radius, px(0.), theme))
            })
            .flex()
            .max_w_full()
            .p(track.padding)
            .gap(Space::S4)
            .rounded(track.radius)
            .bg(theme.track)
            .shadow(recess)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let Some(next) = choice_for_key(event, selected, count) else {
                    return;
                };
                cx.stop_propagation();
                if let Some(on_change) = &on_key {
                    on_change(next, window, cx);
                }
            })
            .children(self.options.into_iter().enumerate().map(|(index, option)| {
                let is_selected = index == selected;
                let on_change = on_change.clone();
                div()
                    .id(index)
                    .role(Role::RadioButton)
                    .aria_label(option.clone())
                    .aria_toggled(if is_selected {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(segment_height)
                    // When the control doesn't fit, the space around the labels
                    // shrinks first. Labels are only cut off after that.
                    .flex_auto()
                    .min_w(segment_height)
                    .px(Space::S4)
                    .rounded(segment_radius)
                    .text_size(theme.body.size)
                    .line_height(theme.body.line_height)
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .map(|segment| {
                        if is_selected {
                            segment
                                .aria_active_descendant()
                                .bg(theme.secondary.background())
                                .shadow(theme.control_shadows(&theme.secondary))
                                .text_color(theme.text_accent)
                        } else {
                            let text = theme.text;
                            segment
                                .text_color(theme.text_muted)
                                .hover(move |style| style.text_color(text))
                        }
                    })
                    .on_click(move |_, window, cx| {
                        if !is_selected && let Some(on_change) = &on_change {
                            on_change(index, window, cx);
                        }
                    })
                    .when(is_selected, |segment| {
                        segment.children(accent_bar(Edge::Bottom, theme.text_accent, theme))
                    })
                    .child(space_beside_label())
                    .child(div().min_w_0().truncate().child(option))
                    .child(space_beside_label())
            }))
    }
}

fn space_beside_label() -> impl IntoElement {
    div().w(Space::S8).min_w_0().flex_shrink(1000.)
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, point};

    use super::*;

    struct TestView {
        selected: usize,
    }

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let view = cx.entity();
            div().flex().items_start().child(
                div().debug_selector(|| "control".into()).child(
                    SegmentedControl::new("card", "Card", ["One", "Two", "Three"], self.selected)
                        .on_change(move |index, _, cx| {
                            view.update(cx, |view, cx| {
                                view.selected = index;
                                cx.notify();
                            });
                        }),
                ),
            )
        }
    }

    #[gpui::test]
    fn click_selects_an_option(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|_, _| TestView { selected: 0 });
        let bounds = cx.debug_bounds("control").unwrap();
        let last = point(bounds.right() - px(20.), bounds.center().y);
        cx.simulate_click(last, Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.selected), 2);
    }

    #[gpui::test]
    fn arrow_keys_move_and_wrap_the_selection(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView { selected: 0 }
        });
        cx.simulate_keystrokes("tab");
        for (key, expected) in [("right", 1), ("left", 0), ("left", 2), ("right", 0)] {
            cx.simulate_keystrokes(key);
            assert_eq!(
                view.read_with(cx, |view, _| view.selected),
                expected,
                "{key}"
            );
        }
    }
}
