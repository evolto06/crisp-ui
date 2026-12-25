//! The list that opens from a select, a combobox or a menu.

use std::rc::Rc;

use gpui::{
    Anchor, App, Background, Bounds, Entity, KeyBinding, Pixels, Role, SharedString, Window,
    anchored, deferred, div, point, prelude::*,
};

use crate::{
    Container, Corners, Edge, Icon, ScrollArea, Space, Theme,
    internal::accessible::accessible,
    internal::focus::{Dismiss, overlay},
    layout::scroll_area,
    style::corners::accent_bar,
};

/// The key context of a control while its list is open.
pub(crate) const KEY_CONTEXT: &str = "Popup";
/// Above dialogs, because a dialog can contain a select.
pub(crate) const PRIORITY: usize = 15;

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Dismiss, Some(KEY_CONTEXT))]);
}

pub(crate) type ChooseHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(Default)]
pub(crate) struct PopupState {
    pub is_open: bool,
    /// The item that Enter would choose.
    pub highlighted: usize,
    /// Whether the highlighted item still has to be scrolled into view.
    pub reveal: bool,
    /// Where the control is, for placing the list.
    pub anchor: Bounds<Pixels>,
}

impl PopupState {
    pub(crate) fn open(&mut self, highlighted: usize) {
        self.is_open = true;
        self.highlight(highlighted);
    }

    pub(crate) fn highlight(&mut self, index: usize) {
        self.highlighted = index;
        self.reveal = true;
    }
}

pub(crate) fn close(state: &Entity<PopupState>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.is_open = false;
        cx.notify();
    });
}

#[derive(Clone, Default)]
pub(crate) struct PopupItem {
    pub label: SharedString,
    pub icon: Option<Icon>,
    /// Smaller text at the end, such as a keyboard shortcut.
    pub detail: Option<SharedString>,
    pub is_disabled: bool,
    pub is_danger: bool,
    /// Whether a line separates it from the item above.
    pub starts_group: bool,
}

impl From<SharedString> for PopupItem {
    fn from(label: SharedString) -> Self {
        Self {
            label,
            ..Self::default()
        }
    }
}

/// The item that a key moves to, or `None` if the key isn't for moving.
pub(crate) fn item_for_key(key: &str, current: usize, items: &[PopupItem]) -> Option<usize> {
    let is_usable = |index: &usize| !items[*index].is_disabled;
    let last = items.len().checked_sub(1)?;
    match key {
        "down" => (current + 1..=last).find(is_usable).or(Some(current)),
        "up" => (0..current.min(items.len()))
            .rev()
            .find(is_usable)
            .or(Some(current)),
        "home" => (0..=last).find(is_usable),
        "end" => (0..=last).rev().find(is_usable),
        _ => None,
    }
}

/// The next item that starts with the typed letter.
pub(crate) fn item_for_letter(typed: &str, current: usize, items: &[PopupItem]) -> Option<usize> {
    if typed.chars().count() != 1 || typed == " " {
        return None;
    }
    let typed = typed.to_lowercase();
    let next = (current + 1).min(items.len());
    (next..items.len()).chain(0..next).find(|index| {
        let item = &items[*index];
        !item.is_disabled && item.label.to_lowercase().starts_with(&typed)
    })
}

/// An invisible child of the control that keeps the list next to it.
pub(crate) fn track_anchor(state: &Entity<PopupState>) -> impl IntoElement + use<> {
    let state = state.clone();
    overlay(move |bounds, window, cx| {
        let moved = state.update(cx, |state, _| {
            std::mem::replace(&mut state.anchor, bounds) != bounds && state.is_open
        });
        if moved {
            // The list was placed at the control's old position.
            window.defer(cx, |window, _| window.refresh());
        }
    })
}

/// How wide the list is.
pub(crate) enum Width {
    /// As wide as the control.
    Anchor,
    /// As wide as the items need, within limits.
    Content,
}

pub(crate) struct Popup {
    pub state: Entity<PopupState>,
    pub items: Vec<PopupItem>,
    pub selected: Option<usize>,
    pub width: Width,
    pub role: Role,
    pub item_role: Role,
    /// Shown when there are no items.
    pub empty: SharedString,
    pub choose: ChooseHandler,
}

impl Popup {
    pub(crate) fn render(self, window: &Window, cx: &App) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let state = self.state.clone();
        let anchor = state.read(cx).anchor;
        let container = Container {
            radius: theme.radius.card,
            padding: Space::S8.inside(theme.border_width),
            border_width: theme.border_width,
        };
        let gap = Space::S8.px();
        // The list opens on the side of the control that has more room.
        let room = anchor
            .top()
            .max(window.viewport_size().height - anchor.bottom());
        let max_height = Space::eights(44).px().min(room - gap * 2.);
        let has_scrollbar = theme.min_target * self.items.len() as f32 > max_height;
        let role = self.role;
        let panel = div()
            .id("popup")
            .role(role)
            .flex()
            .flex_col()
            .map(|panel| match self.width {
                Width::Anchor => panel.w(anchor.size.width),
                Width::Content => panel.min_w(Space::eights(24)).max_w(Space::eights(44)),
            })
            .max_h(max_height)
            .py(container.padding)
            .rounded(container.radius)
            .border(theme.border_width)
            .border_color(theme.border)
            .bg(theme.surface)
            .shadow(theme.card_shadows())
            .text_color(theme.text)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .font_family(theme.font_family.clone())
            .occlude()
            .on_mouse_down_out(move |event, _, cx| {
                // A click on the control closes the list by itself.
                if !anchor.contains(&event.position) {
                    close(&state, cx);
                }
            })
            .child(self.list(container, has_scrollbar, cx));
        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .attach(anchor, Anchor::BottomLeft)
                .offset(point(gpui::px(0.), gap))
                .snap_to_window_with_margin(Space::S8.px())
                .child(panel),
        )
        .with_priority(PRIORITY)
    }

    /// The items, for a list in `container`.
    pub(crate) fn list(
        self,
        container: Container,
        has_scrollbar: bool,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let state = self.state;
        let highlighted = state.read(cx).highlighted;
        let count = self.items.len();
        let item_radius = container.inner_radius(theme.radius.min);
        let item_height = theme.min_target;
        let is_listbox = self.role == Role::ListBox;
        let has_icons = is_listbox || self.items.iter().any(|item| item.icon.is_some());

        let (highlight, highlighted_text): (Background, _) = match theme.corners {
            // The accent color is for the bar beside the selected item.
            Corners::Sharp => (theme.hover.into(), theme.text),
            Corners::Soft | Corners::Round => (theme.primary.background(), theme.primary.text),
        };

        let item_role = self.item_role;
        let selected = self.selected;
        let choose = self.choose;
        let is_empty = self.items.is_empty();
        let hover_state = state;
        let items = self
            .items
            .into_iter()
            .enumerate()
            .map(move |(index, item)| {
                let is_highlighted = index == highlighted && !item.is_disabled;
                let is_selected = Some(index) == selected;
                let color = if item.is_disabled {
                    theme.text_muted
                } else if is_highlighted {
                    highlighted_text
                } else if item.is_danger {
                    theme.text_danger
                } else {
                    theme.text
                };
                let choose = choose.clone();
                let hover_state = hover_state.clone();
                let reveal_state = hover_state.clone();
                let is_disabled = item.is_disabled;
                let element = div()
                    .id(index)
                    .role(item_role)
                    .aria_label(item.label.clone())
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .when(is_listbox, |item| item.aria_selected(is_selected))
                    .when_some(item.detail.clone(), |item, detail| {
                        item.aria_keyshortcuts(detail)
                    })
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(Space::S8)
                    .h(item_height)
                    .px(Space::S8)
                    .rounded(item_radius)
                    .text_color(color)
                    .when(is_highlighted, |item| {
                        item.aria_active_descendant().bg(highlight)
                    })
                    .map(|item| {
                        if is_disabled {
                            // The list must stay open.
                            return item
                                .cursor_not_allowed()
                                .on_click(|_, _, cx| cx.stop_propagation());
                        }
                        item.cursor_pointer()
                            .on_mouse_move(move |_, _, cx| {
                                if hover_state.read(cx).highlighted != index {
                                    hover_state.update(cx, |state, cx| {
                                        state.highlighted = index;
                                        cx.notify();
                                    });
                                }
                            })
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                choose(index, window, cx);
                            })
                    })
                    .when(has_icons, |element| {
                        let icon = if is_selected {
                            Some(Icon::Tick)
                        } else {
                            item.icon
                        };
                        element.child(div().flex_none().size(Space::S16).children(icon))
                    })
                    .child(div().flex_1().min_w_0().truncate().child(item.label))
                    .when_some(item.detail, |element, detail| {
                        element.child(
                            div()
                                .flex_none()
                                .pl(Space::S16)
                                .text_size(theme.small.size)
                                .when(!is_highlighted, |detail| {
                                    detail.text_color(theme.text_muted)
                                })
                                .child(detail),
                        )
                    })
                    .when(is_selected, |item| {
                        item.children(accent_bar(Edge::Left, theme.text_accent, theme))
                    })
                    .when(is_highlighted, |item| {
                        item.child(overlay(move |bounds, window, cx| {
                            if reveal_state.read(cx).reveal {
                                reveal_state.update(cx, |state, _| state.reveal = false);
                                window.request_autoscroll(bounds);
                            }
                        }))
                    });
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .when(item.starts_group && index > 0, |group| {
                        group.child(
                            div()
                                .flex_none()
                                .h(theme.border_width)
                                .my(Space::S4)
                                .bg(theme.border),
                        )
                    })
                    .child(accessible(element, move |node| {
                        if is_disabled {
                            node.set_disabled();
                        }
                    }))
            });

        ScrollArea::new("items").child(
            div()
                .flex()
                .flex_col()
                .pl(container.padding)
                .pr(if has_scrollbar {
                    scroll_area::TRACK_WIDTH
                } else {
                    container.padding
                })
                .when(is_empty, |list| {
                    list.child(
                        div()
                            .p(Space::S8)
                            .text_color(theme.text_muted)
                            .child(self.empty),
                    )
                })
                .children(items),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_skip_disabled_items() {
        let items = ["Copy", "Cut", "Paste"].map(|label| PopupItem {
            is_disabled: label == "Cut",
            ..SharedString::from(label).into()
        });
        assert_eq!(item_for_key("down", 0, &items), Some(2));
        assert_eq!(item_for_key("down", 2, &items), Some(2));
        assert_eq!(item_for_key("up", 2, &items), Some(0));
        assert_eq!(item_for_key("end", 0, &items), Some(2));
        assert_eq!(item_for_key("x", 0, &items), None);
        assert_eq!(item_for_letter("c", 0, &items), Some(0));
        assert_eq!(item_for_letter("P", 0, &items), Some(2));
        assert_eq!(item_for_key("down", 0, &[]), None);
        assert_eq!(item_for_letter("c", 0, &[]), None);
    }
}
