use gpui::{App, Background, ElementId, Role, SharedString, Toggled, Window, div, prelude::*, px};

use crate::{
    Space, Theme,
    internal::accessible::accessible,
    internal::focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    style::icon,
    style::nested::control_radius,
};

type ChangeHandler = Box<dyn Fn(bool, &mut Window, &mut App)>;

/// A choice that is on or off, with a label.
///
/// Use it for an option that is part of a form. For a setting that takes effect
/// at once, use [`Switch`](crate::Switch). The label is part of the click
/// target. Enter and Space toggle it from the keyboard.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: SharedString,
    checked: bool,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl Checkbox {
    /// Creates a checkbox with `id`, visible `label`, and initial `checked` state.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            checked,
            disabled: false,
            on_change: None,
        }
    }

    /// Disables the checkbox so it cannot be toggled.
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

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let theme = Theme::get(cx);
        let radius = control_radius(cx);
        let (background, border, shadows): (Background, _, _) = if self.disabled {
            let fill = theme.disabled;
            (fill.background(), fill.border, Vec::new())
        } else if self.checked {
            let fill = theme.primary;
            (fill.background(), fill.border, theme.control_shadows(&fill))
        } else {
            (theme.field.into(), theme.control_border, Vec::new())
        };
        let tick = if self.disabled {
            theme.disabled.text
        } else {
            theme.primary.text
        };
        let checked = self.checked;

        let element = div()
            .id(self.id)
            .role(Role::CheckBox)
            .aria_label(self.label.clone())
            .aria_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            })
            .flex()
            .items_center()
            .gap(Space::S8)
            .min_h(theme.min_target)
            // Room for the focus ring, without moving the content out of line.
            .px(Space::S4)
            .mx(-Space::S4.px())
            .rounded(radius)
            .text_color(theme.text)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .child(
                div()
                    .flex_none()
                    .size(Space::S16)
                    // Any rounder and it would look like a radio button.
                    .rounded(theme.radius.min.min(Space::S4.px()))
                    .border_1()
                    .border_color(border)
                    .bg(background)
                    .shadow(shadows)
                    .when(checked, |mark| mark.text_color(tick).child(icon::tick())),
            )
            .child(div().min_w_0().child(self.label))
            .map(|checkbox| {
                if self.disabled {
                    return checkbox.text_color(theme.text_muted).cursor_not_allowed();
                }
                checkbox
                    .track_focus(&focus)
                    .child(reveal_when_focused(&focus))
                    .when(shows_focus, |control| {
                        control.child(focus_ring(radius, px(0.), theme))
                    })
                    .cursor_pointer()
                    .when_some(self.on_change, |checkbox, on_change| {
                        checkbox.on_click(move |_, window, cx| on_change(!checked, window, cx))
                    })
            });
        accessible(element, move |node| {
            if self.disabled {
                node.set_disabled();
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::{
        Switch,
        testing::{change, click_on, keep, show, state},
    };

    #[gpui::test]
    fn click_toggles_both_ways_unless_disabled(cx: &mut TestAppContext) {
        // The checkbox, the switch, and whether they are disabled.
        let (view, cx) = show(cx, (false, false, false), |&(checked, on, disabled), cx| {
            let checkbox = Checkbox::new("checkbox", "Critical", checked)
                .disabled(disabled)
                .on_change(keep(cx, |state: &mut (bool, bool, bool), new| {
                    state.0 = new;
                }));
            let switch = Switch::new("switch", "Advantage", on)
                .disabled(disabled)
                .on_change(keep(cx, |state: &mut (bool, bool, bool), new| {
                    state.1 = new;
                }));
            div()
                .child(div().debug_selector(|| "checkbox".into()).child(checkbox))
                .child(div().debug_selector(|| "switch".into()).child(switch))
        });
        for (disabled, expected) in [(false, true), (true, true), (false, false)] {
            change(&view, cx, |state| state.2 = disabled);
            click_on(cx, "checkbox");
            click_on(cx, "switch");
            assert_eq!(state(&view, cx), (expected, expected, disabled));
        }
    }
}
