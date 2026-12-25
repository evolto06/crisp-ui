use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, KeyDownEvent, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::{
    Space, Theme,
    focus::{choice_for_key, control_focus, focus_ring, overlay, reveal_when_focused, shows_focus},
    nested::control_radius,
};

type ChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Switches between views in the same place.
///
/// Give it the content of the selected tab as its child. The arrow keys, Home
/// and End change the tab.
#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    label: SharedString,
    tabs: Vec<SharedString>,
    selected: usize,
    on_change: Option<ChangeHandler>,
    children: Vec<AnyElement>,
}

impl Tabs {
    /// `label` is what a screen reader calls the row of tabs. It isn't drawn.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        tabs: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tabs: tabs.into_iter().map(Into::into).collect(),
            selected,
            on_change: None,
            children: Vec::new(),
        }
    }

    /// Called with the index of the tab the user selects.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Tabs {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        // A row of tabs that is too wide scrolls to the selected one.
        let scroll = window
            .use_keyed_state(self.id.clone(), cx, |_, _| gpui::ScrollHandle::new())
            .read(cx)
            .clone();
        let revealed = window.use_keyed_state((self.id.clone(), "tab"), cx, |_, _| usize::MAX);
        let theme = Theme::get(cx);
        let radius = control_radius(cx);
        let count = self.tabs.len();
        let selected = self.selected;
        let title = self.tabs.get(selected).cloned().unwrap_or_default();
        let on_change = self.on_change;
        let on_key = on_change.clone();

        let tabs = self.tabs.into_iter().enumerate().map(|(index, tab)| {
            let is_selected = index == selected;
            let on_change = on_change.clone();
            let text = theme.text;
            div()
                .id(index)
                .role(Role::Tab)
                .aria_label(tab.clone())
                .aria_selected(is_selected)
                .aria_position_in_set(index + 1)
                .aria_size_of_set(count)
                .when(is_selected, |tab| tab.aria_active_descendant())
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(theme.min_target)
                .min_w(theme.min_target)
                .px(Space::S16)
                .rounded(radius)
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .cursor_pointer()
                .map(|tab| {
                    if is_selected {
                        tab.text_color(theme.text_accent)
                    } else {
                        tab.text_color(theme.text_muted)
                            .hover(move |style| style.text_color(text))
                    }
                })
                .on_click(move |_, window, cx| {
                    if !is_selected && let Some(on_change) = &on_change {
                        on_change(index, window, cx);
                    }
                })
                .child(tab)
                .when(is_selected, |tab| {
                    tab.child(
                        div()
                            .absolute()
                            .bottom(-Space::S4.px())
                            .left_0()
                            .w_full()
                            .h(Space::S4)
                            .bg(theme.text_accent),
                    )
                    .when(shows_focus, |tab| {
                        tab.child(focus_ring(radius, px(0.), theme))
                    })
                })
        });

        let row = div()
            .id(self.id)
            .role(Role::TabList)
            .aria_label(self.label)
            .track_focus(&focus)
            .flex()
            .w_full()
            // The scrolling row cuts off what is outside it, so this leaves
            // room for the focus ring.
            .pt(Space::S4)
            .px(Space::S4)
            .pb(Space::S4)
            .border_b(theme.border_width)
            .border_color(theme.border)
            .overflow_x_scroll()
            .track_scroll(&scroll)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let Some(next) = choice_for_key(event, selected, count) else {
                    return;
                };
                cx.stop_propagation();
                if let Some(on_change) = &on_key {
                    on_change(next, window, cx);
                }
            })
            .children(tabs);
        div()
            .flex()
            .flex_col()
            .gap(Space::S24)
            .w_full()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .child(
                div()
                    .relative()
                    .child(row)
                    .child(reveal_when_focused(&focus))
                    .child(overlay(move |_, window, cx| {
                        if *revealed.read(cx) != selected {
                            revealed.update(cx, |revealed, _| *revealed = selected);
                            scroll.scroll_to_item(selected);
                            window.defer(cx, |window, _| window.refresh());
                        }
                    })),
            )
            .child(
                div()
                    .id("panel")
                    .role(Role::TabPanel)
                    .aria_label(title)
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(self.children),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, point};

    use super::*;

    struct TestView(usize);

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let names = ["Details", "Recent changes", "Files"];
            Tabs::new("tabs", "Person", names, self.0).on_change(cx.processor(
                |this: &mut Self, index, _, cx| {
                    this.0 = index;
                    cx.notify();
                },
            ))
        }
    }

    #[gpui::test]
    fn keys_and_clicks_change_the_tab(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView(0)
        });
        cx.simulate_keystrokes("tab left");
        assert_eq!(view.read_with(cx, |view, _| view.0), 2);
        cx.simulate_keystrokes("home right");
        assert_eq!(view.read_with(cx, |view, _| view.0), 1);
        cx.simulate_click(point(px(20.), px(20.)), Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.0), 0);
    }
}
