use std::{cmp::Ordering, rc::Rc};

use gpui::{App, ElementId, FontWeight, Role, SharedString, Window, div, prelude::*, px};

use crate::{
    Breakpoint, Icon, Space, Theme,
    focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    nested::control_radius,
};

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// How far the user is in a task with a fixed order, such as a setup.
///
/// In a narrow window, only the current step has its name next to it.
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    label: SharedString,
    steps: Vec<SharedString>,
    current: usize,
    on_select: Option<SelectHandler>,
}

impl Stepper {
    /// `label` is what a screen reader calls the row of steps. It isn't drawn.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        steps: impl IntoIterator<Item = impl Into<SharedString>>,
        current: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            steps: steps.into_iter().map(Into::into).collect(),
            current,
            on_select: None,
        }
    }

    /// Lets the user go back to a finished step. Called with its index.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_compact = Breakpoint::of(window) == Breakpoint::Compact;
        let count = self.steps.len();
        let current = self.current;
        let radius = control_radius(cx);
        let steps: Vec<_> = self
            .steps
            .into_iter()
            .enumerate()
            .map(|(index, step)| {
                let id = ElementId::from((self.id.clone(), index.to_string()));
                let progress = index.cmp(&current);
                let on_select = self
                    .on_select
                    .clone()
                    .filter(|_| progress == Ordering::Less)
                    .map(|on_select| (on_select, control_focus(&id, window, cx)));
                let shows_focus = on_select
                    .as_ref()
                    .is_some_and(|(_, focus)| shows_focus(focus, window));
                let theme = Theme::get(cx);
                let hover = theme.hover;
                let state = match progress {
                    Ordering::Less => "done",
                    Ordering::Equal => "current step",
                    Ordering::Greater => "to do",
                };
                let marker = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(Space::S24)
                    .rounded(theme.radius.full)
                    .text_size(theme.small.size)
                    .line_height(theme.small.line_height)
                    .font_weight(FontWeight::MEDIUM)
                    .map(|marker| match progress {
                        Ordering::Less => marker
                            .border(theme.border_width)
                            .border_color(theme.text_accent)
                            .text_color(theme.text_accent)
                            .child(Icon::Tick),
                        Ordering::Equal => marker
                            .bg(theme.primary.background())
                            .text_color(theme.primary.text)
                            .child((index + 1).to_string()),
                        Ordering::Greater => marker
                            .border(theme.border_width)
                            .border_color(theme.control_border)
                            .text_color(theme.text_muted)
                            .child((index + 1).to_string()),
                    });
                let element = div()
                    .id(id)
                    .role(if on_select.is_some() {
                        Role::Button
                    } else {
                        Role::ListItem
                    })
                    .aria_label(step.clone())
                    .aria_description(state)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .gap(Space::S8)
                    .min_h(theme.min_target)
                    .min_w(theme.min_target)
                    .px(Space::S8)
                    .rounded(radius)
                    .child(marker)
                    .when(!is_compact || progress == Ordering::Equal, |element| {
                        element.child(
                            div()
                                .whitespace_nowrap()
                                .map(|name| match progress {
                                    Ordering::Equal => name.font_weight(FontWeight::MEDIUM),
                                    _ => name.text_color(theme.text_muted),
                                })
                                .child(step),
                        )
                    })
                    .when_some(on_select, |element, (on_select, focus)| {
                        element
                            .track_focus(&focus)
                            .child(reveal_when_focused(&focus))
                            .cursor_pointer()
                            .hover(move |style| style.bg(hover))
                            .on_click(move |_, window, cx| on_select(index, window, cx))
                    })
                    .when(shows_focus, |element| {
                        element.child(focus_ring(radius, px(0.), theme))
                    });
                let line = (index + 1 < count).then(|| {
                    div()
                        .flex_1()
                        .min_w(Space::S8)
                        .h(theme.focus_ring_size.width)
                        .bg(if progress == Ordering::Less {
                            theme.text_accent
                        } else {
                            theme.border
                        })
                });
                (element, line)
            })
            .collect();
        let theme = Theme::get(cx);
        let mut row = div()
            .id(self.id)
            .role(Role::List)
            .aria_label(self.label)
            .flex()
            .items_center()
            .gap(Space::S4)
            // Lines both ends up with what is below.
            .mx(-Space::S8.px())
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text);
        for (step, line) in steps {
            row = row.child(step).children(line);
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Render, TestAppContext, size};

    use super::*;

    struct TestView(usize);

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let steps = ["One", "Two", "Three"];
            div().child(
                Stepper::new("stepper", "Setup", steps, self.0).on_select(cx.processor(
                    |this: &mut Self, step, _, cx| {
                        this.0 = step;
                        cx.notify();
                    },
                )),
            )
        }
    }

    #[gpui::test]
    fn only_finished_steps_can_be_chosen(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView(1)
        });
        cx.simulate_resize(size(px(800.), px(200.)));
        let click = |x: f32, cx: &mut gpui::VisualTestContext| {
            cx.simulate_click(gpui::point(px(x), px(20.)), gpui::Modifiers::none());
        };
        click(770., cx);
        assert_eq!(view.read_with(cx, |view, _| view.0), 1);
        click(20., cx);
        assert_eq!(view.read_with(cx, |view, _| view.0), 0);
    }
}
