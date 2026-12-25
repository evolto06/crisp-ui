use gpui::{
    Anchor, AnyElement, App, ElementId, FocusHandle, Hsla, Role, SharedString, Window, anchored,
    deferred, div, point, prelude::*, px,
};

use crate::{
    Button, ButtonVariant, Container, Icon, Space, Theme,
    focus::{
        Dismiss, FocusNext, FocusPrevious, control_focus, focus_ring, move_focus_within,
        reveal_when_focused, shows_focus,
    },
    nested,
    nested::control_radius,
    popup::{self, PopupState},
    text_field::field_frame,
};

/// A button that opens a small panel next to it, for settings or details that
/// don't need to be in view all the time.
///
/// Tab moves through what is in the panel. Escape and a click outside close it.
/// Use a [`Dialog`](crate::Dialog) for something the user has to answer.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    label: SharedString,
    trigger: Trigger,
    children: Vec<AnyElement>,
}

enum Trigger {
    Button(Button),
    Field(FieldTrigger),
}

/// A control with a label above it that looks like a field, but opens a panel.
pub(crate) struct FieldTrigger {
    pub value: SharedString,
    /// Whether `value` only says what to do.
    pub is_placeholder: bool,
    /// A color to show before the value.
    pub swatch: Option<Hsla>,
    pub icon: Icon,
}

impl Popover {
    /// `label` is on the button, and is what a screen reader calls the panel.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        Self {
            id: id.into(),
            trigger: Trigger::Button(Button::new("button", label.clone())),
            label,
            children: Vec::new(),
        }
    }

    pub(crate) fn field(mut self, trigger: FieldTrigger) -> Self {
        self.trigger = Trigger::Field(trigger);
        self
    }

    fn map_button(mut self, change: impl FnOnce(Button) -> Button) -> Self {
        if let Trigger::Button(button) = self.trigger {
            self.trigger = Trigger::Button(change(button));
        }
        self
    }

    pub fn variant(self, variant: ButtonVariant) -> Self {
        self.map_button(|button| button.variant(variant))
    }

    /// Shows only an icon on the button. The label is then a tooltip.
    pub fn icon_only(self, icon: Icon) -> Self {
        self.map_button(|button| button.icon(icon).icon_only())
    }
}

impl ParentElement for Popover {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let button_focus = control_focus(&self.id, window, cx);
        let panel_focus = window
            .use_keyed_state((self.id.clone(), "panel"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| PopupState::default());
        let theme = Theme::get(cx);
        let is_open = state.read(cx).is_open;
        let anchor = state.read(cx).anchor;
        let close = {
            let state = state.clone();
            let button_focus = button_focus.clone();
            move |window: &mut Window, cx: &mut App| {
                popup::close(&state, cx);
                button_focus.focus(window, cx);
            }
        };

        let panel = is_open.then(|| {
            let container = Container {
                radius: theme.radius.card,
                padding: Space::S16.inside(theme.border_width),
                border_width: theme.border_width,
            };
            let move_within = |direction| {
                let focus = panel_focus.clone();
                move |window: &mut Window, cx: &mut App| {
                    move_focus_within(&focus, direction, window, cx)
                }
            };
            let next = move_within(Window::focus_next);
            let previous = move_within(Window::focus_prev);
            let close_on_escape = close.clone();
            let close_on_click = close.clone();
            let panel = div()
                .id("panel")
                .role(Role::Dialog)
                .aria_label(self.label.clone())
                .key_context(popup::KEY_CONTEXT)
                .track_focus(&panel_focus)
                .on_action(move |_: &Dismiss, window, cx| close_on_escape(window, cx))
                .on_action(move |_: &FocusNext, window, cx| next(window, cx))
                .on_action(move |_: &FocusPrevious, window, cx| previous(window, cx))
                .on_mouse_down_out(move |event, window, cx| {
                    // A click on the button closes the panel by itself.
                    if !anchor.contains(&event.position) {
                        // This is before the click moves the focus.
                        close_on_click(window, cx);
                    }
                })
                .occlude()
                .flex()
                .flex_col()
                .gap(Space::S16)
                .w(Space::eights(40))
                .max_w(window.viewport_size().width - Space::S16.px() * 2.)
                .p(container.padding)
                .rounded(container.radius)
                .border(container.border_width)
                .border_color(theme.border)
                .bg(theme.surface)
                .shadow(theme.card_shadows())
                .text_color(theme.text)
                .text_size(theme.body.size)
                .line_height(theme.body.line_height)
                .font_family(theme.font_family.clone())
                .children(self.children);
            deferred(
                anchored()
                    .anchor(Anchor::TopLeft)
                    .attach(anchor, Anchor::BottomLeft)
                    .offset(point(px(0.), Space::S8.px()))
                    .snap_to_window_with_margin(Space::S8.px())
                    .child(nested(container, panel)),
            )
            // Below the list of a select inside it.
            .with_priority(popup::PRIORITY - 1)
        });

        let toggle = {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                if is_open {
                    close(window, cx);
                    return;
                }
                state.update(cx, |state, cx| {
                    state.is_open = true;
                    cx.notify();
                });
                // The panel has to be drawn before it can have the focus.
                let panel_focus = panel_focus.clone();
                window.defer(cx, move |window, cx| panel_focus.focus(window, cx));
            }
        };
        let control = div().id(self.id).relative().flex();
        match self.trigger {
            Trigger::Button(button) => control
                .flex_none()
                .child(
                    button
                        .opens_panel(is_open, &button_focus)
                        .on_click(move |_, window, cx| toggle(window, cx)),
                )
                .child(popup::track_anchor(&state))
                .children(panel),
            Trigger::Field(field) => {
                let field = field.render(&self.label, is_open, &button_focus, toggle, window, cx);
                let control = control
                    .w_full()
                    .child(field)
                    .child(popup::track_anchor(&state))
                    .children(panel);
                field_frame(self.label, None, control, theme).id("field")
            }
        }
    }
}

impl FieldTrigger {
    fn render<F: Fn(&mut Window, &mut App) + 'static>(
        self,
        label: &SharedString,
        is_open: bool,
        focus: &FocusHandle,
        toggle: F,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<F> {
        let theme = Theme::get(cx);
        let radius = control_radius(cx);
        let hover = theme.secondary.hover_background();
        div()
            .id("button")
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_description(self.value.clone())
            .aria_expanded(is_open)
            .track_focus(focus)
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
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
            .hover(move |style| style.bg(hover))
            .on_click(move |_, window, cx| toggle(window, cx))
            .children(self.swatch.map(|color| swatch(color, theme)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(self.is_placeholder, |value| {
                        value.text_color(theme.text_muted)
                    })
                    .child(self.value),
            )
            .child(div().text_color(theme.text_muted).child(self.icon))
            .child(reveal_when_focused(focus))
            .when(shows_focus(focus, window), |control| {
                control.child(focus_ring(radius, theme.border_width, theme))
            })
    }
}

/// A small sample of a color.
pub(crate) fn swatch(color: Hsla, theme: &Theme) -> impl IntoElement + use<> {
    div()
        .flex_none()
        .size(Space::S16)
        .rounded(theme.radius.min)
        .border(theme.border_width)
        .border_color(theme.control_border)
        .bg(color)
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Entity, Modifiers, Render, TestAppContext, VisualTestContext};

    use super::*;
    use crate::Checkbox;

    #[derive(Default)]
    struct TestView {
        first: bool,
        second: bool,
        other: usize,
    }

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .flex()
                .items_start()
                .child(
                    Popover::new("filters", "Filters")
                        .child(
                            Checkbox::new("first", "First", self.first).on_change(cx.processor(
                                |this: &mut Self, checked, _, cx| {
                                    this.first = checked;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(Checkbox::new("second", "Second", self.second).on_change(
                            cx.processor(|this: &mut Self, checked, _, cx| {
                                this.second = checked;
                                cx.notify();
                            }),
                        )),
                )
                .child(div().debug_selector(|| "other".into()).child(
                    Button::new("other", "Other").on_click(cx.listener(|this, _, _, _| {
                        this.other += 1;
                    })),
                ))
        }
    }

    fn open(cx: &mut TestAppContext) -> (Entity<TestView>, &mut VisualTestContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView::default()
        });
        cx.simulate_click(point(px(20.), px(20.)), Modifiers::none());
        cx.run_until_parked();
        (view, cx)
    }

    fn press(cx: &mut VisualTestContext, key: &'static str) {
        let keystroke = gpui::Keystroke::parse(key).unwrap();
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
    }

    #[gpui::test]
    fn tab_stays_inside_and_escape_goes_back_to_the_button(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("tab tab");
        press(cx, "space");
        assert!(view.read_with(cx, |view, _| view.second && !view.first));
        cx.simulate_keystrokes("tab");
        press(cx, "space");
        assert!(view.read_with(cx, |view, _| view.first));
        cx.simulate_keystrokes("escape tab");
        press(cx, "enter");
        assert_eq!(view.read_with(cx, |view, _| view.other), 1);
    }

    #[gpui::test]
    fn a_click_outside_closes_it(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let other = cx.debug_bounds("other").unwrap().center();
        cx.simulate_click(other, Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.other), 1);
        // Tab from the clicked button goes around to the first one, because
        // the panel is gone.
        cx.simulate_keystrokes("tab");
        press(cx, "space");
        cx.run_until_parked();
        cx.simulate_keystrokes("tab");
        press(cx, "space");
        assert!(view.read_with(cx, |view, _| view.first));
    }
}
