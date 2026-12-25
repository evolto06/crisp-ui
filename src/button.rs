use gpui::{
    App, ClickEvent, ElementId, FocusHandle, Role, SharedString, Window, div, prelude::*,
    transparent_black,
};

use crate::{
    Icon, Space, Theme,
    accessible::accessible,
    focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    icon,
    nested::nested_radius,
    tooltip,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// The main action on a screen.
    Primary,
    /// Any other action.
    #[default]
    Secondary,
    /// An action that destroys something.
    Danger,
    /// A low-emphasis action, drawn without a background until hovered.
    Ghost,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonShape {
    #[default]
    Rounded,
    /// Fully round ends. Inside a rounded container, the button follows the
    /// container's corners instead.
    Pill,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A button with a text label.
///
/// It can be clicked with the mouse, or with Enter or Space while it has the
/// keyboard focus.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Option<Icon>,
    icon_only: bool,
    /// Whether the panel that the button opens is open now.
    expanded: Option<bool>,
    focus: Option<FocusHandle>,
    tab_stop: bool,
    variant: ButtonVariant,
    shape: ButtonShape,
    disabled: bool,
    loading: bool,
    tooltip: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl Button {
    /// `id` must be unique among the button's siblings.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            icon_only: false,
            expanded: None,
            focus: None,
            tab_stop: true,
            variant: ButtonVariant::default(),
            shape: ButtonShape::default(),
            disabled: false,
            loading: false,
            tooltip: None,
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Draws an icon before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Hides the label of a button with an icon. Screen readers still read the
    /// label, and it shows as a tooltip unless there is another one.
    pub fn icon_only(mut self) -> Self {
        self.icon_only = true;
        self
    }

    /// For a button that opens a panel below it.
    pub(crate) fn opens_panel(mut self, is_open: bool, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self.expanded(is_open)
    }

    /// Whether the panel that this button opens is open.
    pub(crate) fn expanded(mut self, is_open: bool) -> Self {
        self.expanded = Some(is_open);
        self
    }

    /// Leaves the button out when Tab moves the focus. Only for buttons whose
    /// job the keyboard can do in another way.
    pub(crate) fn skip_tab(mut self) -> Self {
        self.tab_stop = false;
        self
    }

    pub fn shape(mut self, shape: ButtonShape) -> Self {
        self.shape = shape;
        self
    }

    /// Shows that the button's work is still going on. The button ignores clicks
    /// until then, but keeps its size and the keyboard focus.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// A disabled button looks flat, ignores clicks and is skipped by Tab.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Extra help, shown while the mouse rests on the button or while it has the
    /// keyboard focus. Don't put anything here that people need to know.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = match self.focus {
            Some(focus) => focus,
            None => control_focus(&self.id, window, cx),
        };
        let theme = Theme::get(cx);
        let tokens = theme.button;
        let font_size = tokens.font_size;
        let (padding_x, padding_y) = tokens.padding();
        let padding_x = if self.icon_only { padding_y } else { padding_x };
        let radius = nested_radius(cx).unwrap_or(match self.shape {
            ButtonShape::Rounded => theme.radius.control,
            ButtonShape::Pill => theme.radius.full,
        });

        let fill = match self.variant {
            ButtonVariant::Ghost => None,
            _ if self.disabled => Some(theme.disabled),
            ButtonVariant::Primary => Some(theme.primary),
            ButtonVariant::Secondary => Some(theme.secondary),
            ButtonVariant::Danger => Some(theme.danger),
        };
        let text = match fill {
            Some(fill) => fill.text,
            None if self.disabled => theme.text_muted,
            None => theme.text,
        };
        let shadows = match fill {
            Some(fill) if !self.disabled => theme.control_shadows(&fill),
            _ => Vec::new(),
        };
        let hover = fill.map_or(theme.hover.into(), |fill| fill.hover_background());
        let pressed = fill.map_or(theme.border, |fill| fill.pressed);

        let tooltip = self
            .tooltip
            .or_else(|| self.icon_only.then(|| self.label.clone()))
            // It would cover the open panel.
            .filter(|_| self.expanded != Some(true));
        let shows_focus = shows_focus(&focus, window);
        let focus_tooltip = tooltip
            .clone()
            .filter(|_| shows_focus && !self.disabled)
            .map(|text| tooltip::on_focus(text, cx));
        let is_usable = !self.disabled && !self.loading;

        let element = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label.clone())
            .when_some(self.expanded, |button, is_open| {
                button.aria_expanded(is_open)
            })
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .min_h(theme.min_target)
            .min_w(theme.min_target)
            .px(padding_x.inside(theme.border_width))
            .py(padding_y.inside(theme.border_width))
            .rounded(radius)
            .border(theme.border_width)
            .border_color(fill.map_or(transparent_black(), |fill| fill.border))
            .text_color(text)
            .text_size(font_size)
            .line_height(tokens.line_height())
            .font_weight(tokens.font_weight)
            .whitespace_nowrap()
            .when_some(fill, |button, fill| button.bg(fill.background()))
            .shadow(shadows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(Space::S8)
                    .when(self.loading, |content| content.invisible())
                    .children(self.icon)
                    .when(!self.icon_only, |content| {
                        content
                            .child(self.label)
                            .when(self.expanded.is_some(), |content| {
                                content.child(Icon::ChevronDown)
                            })
                    }),
            )
            .when(self.loading, |button| {
                // The hidden label keeps the button's width.
                button.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon::spinner()),
                )
            })
            .children(focus_tooltip)
            .when_some(tooltip, |button, text| {
                button
                    .aria_description(text.clone())
                    .tooltip(tooltip::on_hover(text, cx))
            })
            .when(!self.disabled && self.tab_stop, |button| {
                button
                    .track_focus(&focus)
                    .child(reveal_when_focused(&focus))
                    .when(shows_focus, |control| {
                        control.child(focus_ring(radius, theme.border_width, theme))
                    })
            })
            .map(|button| {
                if !is_usable {
                    return button.cursor_not_allowed();
                }
                button
                    .cursor_pointer()
                    .hover(|style| style.bg(hover))
                    .active(|style| style.bg(pressed))
                    .when_some(self.on_click, |button, handler| button.on_click(handler))
            });
        let (is_disabled, is_loading) = (self.disabled, self.loading);
        accessible(element, move |node| {
            if is_disabled {
                node.set_disabled();
            }
            if is_loading {
                node.set_busy();
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext, px};

    use super::*;

    struct TestView {
        label: &'static str,
        disabled: bool,
        loading: bool,
        clicks: usize,
    }

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().flex().items_start().child(
                div().debug_selector(|| "button".into()).child(
                    Button::new("button", self.label)
                        .loading(self.loading)
                        .disabled(self.disabled)
                        .on_click(cx.listener(|this, _, _, _| this.clicks += 1)),
                ),
            )
        }
    }

    fn open(
        cx: &mut TestAppContext,
        disabled: bool,
    ) -> (gpui::Entity<TestView>, &mut VisualTestContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView {
                label: "Add",
                disabled,
                loading: false,
                clicks: 0,
            }
        });
        cx.run_until_parked();
        (view, cx)
    }

    fn click_button(cx: &mut VisualTestContext) {
        let bounds = cx.debug_bounds("button").unwrap();
        cx.simulate_click(bounds.center(), Modifiers::none());
    }

    #[gpui::test]
    fn mouse_click_calls_handler(cx: &mut TestAppContext) {
        let (view, cx) = open(cx, false);
        click_button(cx);
        assert_eq!(view.read_with(cx, |view, _| view.clicks), 1);
    }

    #[gpui::test]
    fn tab_then_enter_or_space_calls_handler(cx: &mut TestAppContext) {
        let (view, cx) = open(cx, false);
        cx.simulate_keystrokes("tab");
        for (key, clicks) in [("enter", 1), ("space", 2)] {
            let keystroke = gpui::Keystroke::parse(key).unwrap();
            cx.simulate_event(gpui::KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(gpui::KeyUpEvent { keystroke });
            assert_eq!(view.read_with(cx, |view, _| view.clicks), clicks, "{key}");
        }
    }

    #[gpui::test]
    fn disabled_button_ignores_clicks_and_tab(cx: &mut TestAppContext) {
        let (view, cx) = open(cx, true);
        click_button(cx);
        cx.simulate_keystrokes("tab");
        assert_eq!(view.read_with(cx, |view, _| view.clicks), 0);
        cx.update(|window, cx| assert!(window.focused(cx).is_none()));
    }

    #[gpui::test]
    fn loading_button_ignores_clicks_and_keeps_its_size_and_focus(cx: &mut TestAppContext) {
        let (view, cx) = open(cx, false);
        cx.simulate_keystrokes("tab");
        let before = cx.debug_bounds("button").unwrap();
        view.update(cx, |view, cx| {
            view.loading = true;
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("button").unwrap(), before);
        click_button(cx);
        assert_eq!(view.read_with(cx, |view, _| view.clicks), 0);
        cx.update(|window, cx| assert!(window.focused(cx).is_some()));
    }

    #[gpui::test]
    fn size_follows_the_tokens(cx: &mut TestAppContext) {
        let (view, cx) = open(cx, false);
        // One line of text and its padding make exactly one target.
        assert_eq!(cx.debug_bounds("button").unwrap().size.height, px(40.));

        for (font_size, is_square) in [(4., true), (28., false)] {
            view.update(cx, |view, cx| {
                view.label = "i";
                let mut theme = Theme::get(cx).clone();
                theme.button.font_size = px(font_size);
                theme.apply(cx);
            });
            cx.run_until_parked();
            let size = cx.debug_bounds("button").unwrap().size;
            if is_square {
                assert_eq!((size.width, size.height), (px(40.), px(40.)));
            } else {
                // A line of 42 fits in 48, and the padding of 21 snaps to 24.
                assert_eq!(size.height, px(24. + 48. + 24.));
                assert!(size.width > px(48. + 48.), "{size:?}");
            }
        }
    }
}
