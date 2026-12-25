use gpui::{
    AnyElement, App, ElementId, FontWeight, Role, SharedString, Window, div, prelude::*, px,
};

use crate::{
    Icon, Space, Theme,
    focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    nested::control_radius,
};

/// Sections below each other that open and close, for content that most people
/// need only a part of.
///
/// It remembers which sections are open for as long as it is drawn.
#[derive(IntoElement)]
pub struct Accordion {
    id: ElementId,
    items: Vec<AccordionItem>,
    is_single: bool,
}

/// A section of an [`Accordion`]. Its children are the content.
pub struct AccordionItem {
    title: SharedString,
    is_open: bool,
    children: Vec<AnyElement>,
}

impl AccordionItem {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            is_open: false,
            children: Vec::new(),
        }
    }

    /// Whether the section is open when the accordion first shows.
    pub fn initially_open(mut self, open: bool) -> Self {
        self.is_open = open;
        self
    }
}

impl ParentElement for AccordionItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Accordion {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            is_single: false,
        }
    }

    pub fn item(mut self, item: AccordionItem) -> Self {
        self.items.push(item);
        self
    }

    /// Closes the open section when another one opens.
    pub fn single(mut self) -> Self {
        self.is_single = true;
        self
    }
}

impl RenderOnce for Accordion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_single = self.is_single;
        let first_open: Vec<_> = self.items.iter().map(|item| item.is_open).collect();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| first_open);
        let open = state.read(cx).clone();
        let radius = control_radius(cx);
        let items: Vec<_> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let id = ElementId::from((self.id.clone(), index.to_string()));
                let focus = control_focus(&id, window, cx);
                let shows_focus = shows_focus(&focus, window);
                // Sections can be added later.
                let is_open = open.get(index).copied().unwrap_or(item.is_open);
                let state = state.clone();
                let theme = Theme::get(cx);
                let hover = theme.hover;
                let header = div()
                    .id(id)
                    .role(Role::Button)
                    .aria_label(item.title.clone())
                    .aria_expanded(is_open)
                    .relative()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(Space::S16)
                    .min_h(theme.min_target)
                    .p(Space::S8)
                    .rounded(radius)
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .track_focus(&focus)
                    .child(reveal_when_focused(&focus))
                    .on_click(move |_, _, cx| {
                        state.update(cx, |open, cx| {
                            if index >= open.len() {
                                open.resize(index + 1, false);
                            }
                            if is_single {
                                open.fill(false);
                            }
                            open[index] = !is_open;
                            cx.notify();
                        })
                    })
                    .child(div().flex_1().min_w_0().child(item.title.clone()))
                    .child(if is_open {
                        Icon::ChevronUp
                    } else {
                        Icon::ChevronDown
                    })
                    .when(shows_focus, |header| {
                        header.child(focus_ring(radius, px(0.), theme))
                    });
                div()
                    .flex()
                    .flex_col()
                    .py(Space::S4)
                    .when(index > 0, |item| {
                        item.border_t(theme.border_width).border_color(theme.border)
                    })
                    .child(header)
                    .when(is_open, |section| {
                        section.child(
                            div()
                                .id((ElementId::from("content"), index.to_string()))
                                .role(Role::Region)
                                .aria_label(item.title)
                                .flex()
                                .flex_col()
                                .gap(Space::S16)
                                .px(Space::S8)
                                .pt(Space::S4)
                                .pb(Space::S16)
                                .children(item.children),
                        )
                    })
            })
            .collect();
        let theme = Theme::get(cx);
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .w_full()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .children(items)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, point};

    use super::*;

    struct TestView;

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let item = |title: &'static str| {
                AccordionItem::new(title).child(div().debug_selector(move || title.into()))
            };
            Accordion::new("accordion")
                .single()
                .item(item("first").initially_open(true))
                .item(item("second"))
        }
    }

    #[gpui::test]
    fn opening_one_section_closes_the_other(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, _| TestView);
        assert!(cx.debug_bounds("first").is_some());
        assert!(cx.debug_bounds("second").is_none());
        // The first section is 4 + 40 + 4 + 16 + 4 high.
        cx.simulate_click(point(px(20.), px(68. + 24.)), Modifiers::none());
        assert!(cx.debug_bounds("first").is_none());
        assert!(cx.debug_bounds("second").is_some());
        cx.simulate_click(point(px(20.), px(48. + 24.)), Modifiers::none());
        assert!(cx.debug_bounds("second").is_none());
    }
}
