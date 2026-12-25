use std::rc::Rc;

use gpui::{App, ElementId, FontWeight, Role, SharedString, Window, div, prelude::*, px};

use crate::{
    Breakpoint, Button, ButtonVariant, Edge, Icon, Space, Theme, Tone,
    internal::focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    style::corners::accent_bar,
    style::nested::control_radius,
};

type ChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// How many page numbers and gaps are shown at most.
const SLOTS: usize = 7;

/// Buttons for the pages of a long list.
///
/// In a narrow window, it shows "3 of 20" instead of the page numbers.
#[derive(IntoElement)]
pub struct Pagination {
    id: ElementId,
    page: usize,
    count: usize,
    on_change: Option<ChangeHandler>,
}

impl Pagination {
    /// `page` is the index of the current page, so the first one is 0.
    pub fn new(id: impl Into<ElementId>, page: usize, count: usize) -> Self {
        Self {
            id: id.into(),
            page,
            count,
            on_change: None,
        }
    }

    /// Called with the index of the page the user chooses.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// The pages to show, with `None` where some are left out. It always has the
/// same length for the same `count`, so the buttons don't move.
fn slots(page: usize, count: usize) -> Vec<Option<usize>> {
    if count <= SLOTS {
        return (0..count).map(Some).collect();
    }
    let last = count - 1;
    // Both ends, two gaps, and the current page with its neighbors.
    let start = page.saturating_sub(1).clamp(2, last - 4);
    let mut slots = vec![Some(0)];
    slots.push((start == 2).then_some(1));
    slots.extend((start..start + 3).map(Some));
    slots.push((start + 3 == last - 1).then_some(last - 1));
    slots.push(Some(last));
    slots
}

impl RenderOnce for Pagination {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_compact = Breakpoint::of(window) == Breakpoint::Compact;
        let count = self.count;
        let page = self.page.min(count.saturating_sub(1));
        let on_change = self.on_change;
        let go_to = |target: usize| {
            let on_change = on_change.clone();
            move |window: &mut Window, cx: &mut App| {
                if target != page
                    && let Some(on_change) = &on_change
                {
                    on_change(target, window, cx);
                }
            }
        };
        let previous = go_to(page.saturating_sub(1));
        let next = go_to(page + 1);
        let radius = control_radius(cx);

        let numbers = slots(page, count)
            .into_iter()
            .enumerate()
            .filter(|_| !is_compact)
            .map(|(slot, target)| {
                let Some(target) = target else {
                    let theme = Theme::get(cx);
                    return div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(theme.min_target)
                        .text_color(theme.text_muted)
                        .child(Icon::More)
                        .into_any_element();
                };
                // By slot, so that the focus stays where it is.
                let id = ElementId::from((self.id.clone(), slot.to_string()));
                let focus = control_focus(&id, window, cx);
                let shows_focus = shows_focus(&focus, window);
                let theme = Theme::get(cx);
                let is_current = target == page;
                let (hover, pressed) = (theme.hover, theme.border);
                let go = go_to(target);
                div()
                    .id(id)
                    .role(Role::Button)
                    .aria_label(format!("Page {}", target + 1))
                    .aria_selected(is_current)
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(theme.min_target)
                    .min_w(theme.min_target)
                    .px(Space::S4)
                    .rounded(radius)
                    .font_weight(FontWeight::MEDIUM)
                    .track_focus(&focus)
                    .child(reveal_when_focused(&focus))
                    .cursor_pointer()
                    .on_click(move |_, window, cx| go(window, cx))
                    .map(|number| {
                        if is_current {
                            let colors = theme.tone(Tone::Accent);
                            number
                                .bg(colors.background)
                                .text_color(colors.text)
                                .children(accent_bar(Edge::Bottom, theme.text_accent, theme))
                        } else {
                            number
                                .hover(move |style| style.bg(hover))
                                .active(move |style| style.bg(pressed))
                        }
                    })
                    .child((target + 1).to_string())
                    .when(shows_focus, |number| {
                        number.child(focus_ring(radius, px(0.), theme))
                    })
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        let theme = Theme::get(cx);
        let position = SharedString::from(format!("{} of {count}", page + 1));
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label("Pages")
            .flex()
            .items_center()
            .gap(Space::S4)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .child(
                Button::new("previous", "Previous page")
                    .variant(ButtonVariant::Ghost)
                    .icon(Icon::ChevronLeft)
                    .icon_only()
                    .disabled(page == 0)
                    .on_click(move |_, window, cx| previous(window, cx)),
            )
            .children(numbers)
            .when(is_compact, |row| {
                row.child(div().px(Space::S8).child(position))
            })
            .child(
                Button::new("next", "Next page")
                    .variant(ButtonVariant::Ghost)
                    .icon(Icon::ChevronRight)
                    .icon_only()
                    .disabled(page + 1 >= count)
                    .on_click(move |_, window, cx| next(window, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lists_leave_out_pages_away_from_the_current_one() {
        let text = |page, count| {
            slots(page, count)
                .into_iter()
                .map(|slot| slot.map_or("…".into(), |page| (page + 1).to_string()))
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(text(0, 0), "");
        assert_eq!(text(3, 7), "1 2 3 4 5 6 7");
        assert_eq!(text(0, 20), "1 2 3 4 5 … 20");
        assert_eq!(text(3, 20), "1 2 3 4 5 … 20");
        assert_eq!(text(4, 20), "1 … 4 5 6 … 20");
        assert_eq!(text(15, 20), "1 … 15 16 17 … 20");
        assert_eq!(text(16, 20), "1 … 16 17 18 19 20");
        assert_eq!(text(19, 20), "1 … 16 17 18 19 20");
        assert_eq!(text(7, 8), "1 … 4 5 6 7 8");
    }
}
