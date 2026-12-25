use std::rc::Rc;

use gpui::{
    App, Background, ElementId, KeyDownEvent, Role, SharedString, Toggled, Window, div, prelude::*,
    px,
};

use crate::{
    Space, Theme,
    inputs::text_field::field_frame,
    internal::focus::{
        choice_for_key, control_focus, focus_ring, reveal_when_focused, shows_focus,
    },
    style::nested::control_radius,
};

type ChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// One choice from a short list that is always in view, with room to explain
/// each option.
///
/// Tab goes to the group, and the arrow keys change the choice.
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    label: SharedString,
    options: Vec<(SharedString, Option<SharedString>)>,
    selected: usize,
    on_change: Option<ChangeHandler>,
}

impl RadioGroup {
    /// Creates a radio group with `id`, group `label`, and currently `selected` option index.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: usize) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: Vec::new(),
            selected,
            on_change: None,
        }
    }

    /// Appends a selectable option with `label`.
    pub fn option(mut self, label: impl Into<SharedString>) -> Self {
        self.options.push((label.into(), None));
        self
    }

    /// Appends a selectable option with `label` and supporting `description`.
    pub fn option_with_description(
        mut self,
        label: impl Into<SharedString>,
        description: impl Into<SharedString>,
    ) -> Self {
        self.options.push((label.into(), Some(description.into())));
        self
    }

    /// Called with the index of the option the user selects.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let theme = Theme::get(cx);
        let radius = control_radius(cx);
        let count = self.options.len();
        let selected = self.selected;
        let on_change = self.on_change;
        let on_key = on_change.clone();

        let options = self
            .options
            .into_iter()
            .enumerate()
            .map(|(index, (label, description))| {
                let is_selected = index == selected;
                let on_change = on_change.clone();
                let (background, border): (Background, _) = if is_selected {
                    (theme.primary.background(), theme.primary.border)
                } else {
                    (theme.field.into(), theme.control_border)
                };
                div()
                    .id(index)
                    .role(Role::RadioButton)
                    .aria_label(label.clone())
                    .when_some(description.clone(), |option, text| {
                        option.aria_description(text)
                    })
                    .aria_toggled(if is_selected {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .when(
                        is_selected,
                        gpui::StatefulInteractiveElement::aria_active_descendant,
                    )
                    .relative()
                    .flex()
                    .gap(Space::S8)
                    .min_h(theme.min_target)
                    // Centers a single line of text in the height of a target.
                    .py((theme.min_target - theme.body.line_height.px()) / 2.)
                    // Room for the focus ring, without moving the content out of line.
                    .px(Space::S4)
                    .mx(-Space::S4.px())
                    .rounded(radius)
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        if !is_selected && let Some(on_change) = &on_change {
                            on_change(index, window, cx);
                        }
                    })
                    .child(
                        div()
                            .flex_none()
                            // In the middle of the first line of text.
                            .my(Space::S4)
                            .size(Space::S16)
                            // A radio button is a circle with any family of corners.
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .border(theme.border_width)
                            .border_color(border)
                            .bg(background)
                            .when(is_selected, |mark| {
                                mark.child(
                                    div().size(Space::S8).rounded_full().bg(theme.primary.text),
                                )
                            }),
                    )
                    .child(div().min_w_0().child(label).when_some(
                        description,
                        |text, description| {
                            text.child(
                                div()
                                    .text_size(theme.small.size)
                                    .line_height(theme.small.line_height)
                                    .text_color(theme.text_muted)
                                    .child(description),
                            )
                        },
                    ))
                    .when(is_selected && shows_focus, |option| {
                        option.child(focus_ring(radius, px(0.), theme))
                    })
            });
        let group = div()
            .id(self.id)
            .role(Role::RadioGroup)
            .aria_label(self.label.clone())
            .track_focus(&focus)
            .child(reveal_when_focused(&focus))
            .flex()
            .flex_col()
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let Some(next) = choice_for_key(event, selected, count) else {
                    return;
                };
                cx.stop_propagation();
                if let Some(on_change) = &on_key {
                    on_change(next, window, cx);
                }
            })
            .children(options);
        field_frame(self.label, None, group, theme)
    }
}
