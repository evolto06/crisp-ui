use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, Entity, KeyDownEvent, Role, SharedString, Window, div, prelude::*,
};

use crate::{
    Icon, Space, Theme,
    focus::{Dismiss, control_focus, focus_ring, reveal_when_focused, shows_focus},
    nested::control_radius,
    popup::{self, ChooseHandler, Popup, PopupItem, PopupState, Width},
    text_field::field_frame,
};

/// A dropdown: one choice from a list that opens below the field.
///
/// Use [`SegmentedControl`](crate::SegmentedControl) instead for up to about
/// four short options, which people can then see without opening anything.
///
/// With the keyboard, Enter, Space and the arrow keys open the list. In the
/// list, the arrow keys, Home and End move, a letter jumps to the next option
/// that starts with it, Enter and Space choose, and Escape closes.
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    label: SharedString,
    options: Vec<SharedString>,
    selected: usize,
    on_change: Option<ChooseHandler>,
}

impl Select {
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

    /// Called with the index of the option the user chooses.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| PopupState::default());
        if state.read(cx).is_open && !focus.is_focused(window) {
            state.update(cx, |state, _| state.is_open = false);
        }
        let is_open = state.read(cx).is_open;
        let selected = self.selected;
        let choose: ChooseHandler = {
            let state = state.clone();
            let on_change = self.on_change;
            Rc::new(move |index: usize, window: &mut Window, cx: &mut App| {
                popup::close(&state, cx);
                if index != selected
                    && let Some(on_change) = &on_change
                {
                    on_change(index, window, cx);
                }
            })
        };

        let theme = Theme::get(cx);
        let shows_focus = shows_focus(&focus, window);
        let radius = control_radius(cx);
        let value = self.options.get(selected).cloned().unwrap_or_default();
        let hover = theme.secondary.hover_background();
        let items: Vec<PopupItem> = self.options.into_iter().map(Into::into).collect();
        let list = is_open.then(|| {
            Popup {
                state: state.clone(),
                items: items.clone(),
                selected: Some(selected),
                width: Width::Anchor,
                role: Role::ListBox,
                item_role: Role::ListBoxOption,
                empty: "No options".into(),
                choose: choose.clone(),
            }
            .render(window, cx)
        });

        let field = div()
            .id(self.id)
            .role(Role::ComboBox)
            .aria_label(self.label.clone())
            .aria_value(value.clone())
            .aria_expanded(is_open)
            .when(is_open, |field| field.key_context(popup::KEY_CONTEXT))
            .track_focus(&focus)
            .flex()
            .items_center()
            .gap(Space::S8)
            .h(theme.min_target)
            .px(theme.padding.field.inside(theme.border_width))
            .rounded(radius)
            .border(theme.border_width)
            .border_color(theme.control_border)
            .bg(theme.secondary.background())
            .shadow(theme.control_shadows(&theme.secondary))
            .cursor_pointer()
            .hover(|style| style.bg(hover))
            .on_action({
                let state = state.clone();
                move |_: &Dismiss, _, cx| popup::close(&state, cx)
            })
            .on_key_down({
                let state = state.clone();
                move |event, _, cx| on_key_down(event, &items, selected, &state, cx)
            })
            .on_click({
                let state = state.clone();
                move |event: &ClickEvent, window, cx| {
                    let highlighted = state.read(cx).highlighted;
                    if !state.read(cx).is_open {
                        open(&state, selected, cx);
                    } else if event.is_keyboard() {
                        choose(highlighted, window, cx);
                    } else {
                        popup::close(&state, cx);
                    }
                }
            })
            .child(div().flex_1().min_w_0().truncate().child(value))
            .child(div().text_color(theme.text_muted).child(Icon::ChevronDown))
            .child(reveal_when_focused(&focus))
            .when(shows_focus, |control| {
                control.child(focus_ring(radius, theme.border_width, theme))
            })
            .child(popup::track_anchor(&state))
            .children(list);
        field_frame(self.label, None, field, theme)
    }
}

fn open(state: &Entity<PopupState>, selected: usize, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.open(selected);
        cx.notify();
    });
}

fn on_key_down(
    event: &KeyDownEvent,
    items: &[PopupItem],
    selected: usize,
    state: &Entity<PopupState>,
    cx: &mut App,
) {
    if event.keystroke.modifiers.modified() {
        return;
    }
    let key = event.keystroke.key.as_str();
    if !state.read(cx).is_open {
        if matches!(key, "up" | "down") {
            cx.stop_propagation();
            open(state, selected, cx);
        }
        return;
    }
    let current = state.read(cx).highlighted;
    let typed = event.keystroke.key_char.as_deref().unwrap_or(key);
    let next = popup::item_for_key(key, current, items)
        .or_else(|| popup::item_for_letter(typed, current, items));
    if let Some(next) = next {
        cx.stop_propagation();
        state.update(cx, |state, cx| {
            state.highlight(next);
            cx.notify();
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext, point, px};

    use super::*;

    const OPTIONS: [&str; 5] = ["Silver", "Amber", "Lilac", "Azure", "Black"];

    struct TestView {
        selected: usize,
    }

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().flex().items_start().child(
                div().w(px(300.)).debug_selector(|| "select".into()).child(
                    Select::new("class", "Class", OPTIONS, self.selected).on_change(cx.processor(
                        |this: &mut Self, index, _, cx| {
                            this.selected = index;
                            cx.notify();
                        },
                    )),
                ),
            )
        }
    }

    fn open_view(cx: &mut TestAppContext) -> (Entity<TestView>, &mut VisualTestContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView { selected: 0 }
        });
        cx.run_until_parked();
        (view, cx)
    }

    fn press(cx: &mut VisualTestContext, keys: &[&'static str]) {
        for key in keys {
            let keystroke = gpui::Keystroke::parse(key).unwrap();
            cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(gpui::KeyUpEvent { keystroke });
        }
    }

    #[gpui::test]
    fn chooses_with_the_keyboard(cx: &mut TestAppContext) {
        let (view, cx) = open_view(cx);
        cx.simulate_keystrokes("tab");
        let cases: [(&[&str], usize); 6] = [
            (&["down", "down", "enter"], 1),
            (&["enter", "end", "space"], 4),
            // Letters go through every match, from the highlighted option on.
            (&["down", "a", "enter"], 1),
            (&["down", "a", "enter"], 3),
            (&["down", "home", "escape"], 3),
            (&["up", "up", "enter"], 2),
        ];
        for (keys, expected) in cases {
            press(cx, keys);
            let selected = view.read_with(cx, |view, _| view.selected);
            assert_eq!(selected, expected, "{keys:?}");
        }
    }

    #[gpui::test]
    fn chooses_with_the_mouse(cx: &mut TestAppContext) {
        let (view, cx) = open_view(cx);
        let bounds = cx.debug_bounds("select").unwrap();
        let field = point(bounds.center().x, bounds.bottom() - px(10.));
        let third_option = field + point(px(0.), px(10. + 8. + 8. + 40. * 2.5));

        // Opening and closing with the field leaves nothing to click.
        cx.simulate_click(field, Modifiers::none());
        cx.simulate_click(field, Modifiers::none());
        cx.simulate_click(third_option, Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.selected), 0);

        cx.simulate_click(field, Modifiers::none());
        cx.simulate_click(third_option, Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.selected), 2);
    }
}
