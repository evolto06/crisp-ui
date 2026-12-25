use gpui::{
    App, Background, BoxShadow, ElementId, Role, SharedString, Toggled, Window, black, div,
    prelude::*, px,
};

use crate::{
    Space, Theme,
    internal::accessible::accessible,
    internal::focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    style::nested::control_radius,
};

type ChangeHandler = Box<dyn Fn(bool, &mut Window, &mut App)>;

/// A setting that takes effect as soon as it is switched on or off.
///
/// The label is part of the click target. Enter and Space toggle it from the
/// keyboard.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: SharedString,
    on: bool,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl Switch {
    /// Creates a toggle switch with `id`, visible `label`, and current `on` state.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            on,
            disabled: false,
            on_change: None,
        }
    }

    /// Disables the switch so it cannot be toggled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the new value.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let theme = Theme::get(cx);
        let radius = control_radius(cx);
        let on = self.on;
        // The knob's color contrasts with the track in both states.
        let (track, border, knob): (Background, _, _) = if self.disabled {
            let fill = theme.disabled;
            (fill.background(), fill.border, fill.text)
        } else if on {
            let fill = theme.primary;
            (fill.background(), fill.border, fill.text)
        } else {
            (
                theme.field.into(),
                theme.control_border,
                theme.control_border,
            )
        };

        let element = div()
            .id(self.id)
            .role(Role::Switch)
            .aria_label(self.label.clone())
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .flex()
            .items_center()
            .justify_between()
            .gap(Space::S8)
            .min_h(theme.min_target)
            // Room for the focus ring, without moving the content out of line.
            .px(Space::S4)
            .mx(-Space::S4.px())
            .rounded(radius)
            .text_color(theme.text)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .child(div().min_w_0().child(self.label))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .w(Space::eights(5))
                    .h(Space::S24)
                    .px(Space::S4.inside(theme.border_width))
                    .rounded(theme.radius.full)
                    .border_1()
                    .border_color(border)
                    .bg(track)
                    .when(on, gpui::Styled::justify_end)
                    .child(
                        div()
                            .size(Space::S16)
                            .rounded(theme.radius.full)
                            .bg(knob)
                            .shadow(vec![
                                BoxShadow::new(px(0.), px(1.), black().opacity(0.25))
                                    .blur_radius(px(3.)),
                            ]),
                    ),
            )
            .map(|switch| {
                if self.disabled {
                    return switch.text_color(theme.text_muted).cursor_not_allowed();
                }
                switch
                    .track_focus(&focus)
                    .child(reveal_when_focused(&focus))
                    .when(shows_focus, |control| {
                        control.child(focus_ring(radius, px(0.), theme))
                    })
                    .cursor_pointer()
                    .when_some(self.on_change, |switch, on_change| {
                        switch.on_click(move |_, window, cx| on_change(!on, window, cx))
                    })
            });
        accessible(element, move |node| {
            if self.disabled {
                node.set_disabled();
            }
        })
    }
}
