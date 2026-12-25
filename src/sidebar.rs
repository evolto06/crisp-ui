use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, KeyDownEvent, Pixels, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::{
    Breakpoint, Button, ButtonVariant, Container, Edge, Icon, ScrollArea, Space, Theme, Tone,
    corners::{accent_bar, rounded_except, surface_border},
    focus::{choice_for_key, control_focus, focus_ring, reveal_when_focused, shows_focus},
    modal::{Modal, Placement},
    nested,
};

type ChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

const WIDTH: Pixels = Space::eights(30).px();

/// The root of a window with several pages: a list of them on the left, and the
/// current one next to it.
///
/// Give it the current page as its child, usually a [`Page`](crate::Page). In a
/// narrow window, the list moves behind a menu button at the top. Tab goes to
/// the list, and the arrow keys change the page.
#[derive(IntoElement)]
pub struct Sidebar {
    id: ElementId,
    title: SharedString,
    items: Vec<(SharedString, Option<Icon>)>,
    selected: usize,
    on_change: Option<ChangeHandler>,
    children: Vec<AnyElement>,
}

impl Sidebar {
    /// `title` is above the list, such as the name of the application.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, selected: usize) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            items: Vec::new(),
            selected,
            on_change: None,
            children: Vec::new(),
        }
    }

    pub fn item(mut self, label: impl Into<SharedString>, icon: impl Into<Option<Icon>>) -> Self {
        self.items.push((label.into(), icon.into()));
        self
    }

    /// Called with the index of the item the user selects.
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Sidebar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Sidebar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_compact = Breakpoint::of(window) == Breakpoint::Compact;
        let is_open = window.use_keyed_state(self.id.clone(), cx, |_, _| false);
        if !is_compact && *is_open.read(cx) {
            is_open.update(cx, |is_open, _| *is_open = false);
        }
        let shows_drawer = is_compact && *is_open.read(cx);
        let current = self
            .items
            .get(self.selected)
            .map(|(label, _)| label.clone())
            .unwrap_or_default();

        let navigation = Navigation {
            id: (self.id.clone(), "items").into(),
            title: self.title.clone(),
            items: self.items,
            selected: self.selected,
            on_change: {
                let on_change = self.on_change;
                let is_open = is_open.clone();
                Rc::new(move |index, is_click, window, cx| {
                    // The arrow keys go through the pages with the list open.
                    if is_click {
                        is_open.update(cx, |is_open, cx| {
                            *is_open = false;
                            cx.notify();
                        });
                    }
                    if let Some(on_change) = &on_change {
                        on_change(index, window, cx);
                    }
                })
            },
        };

        let theme = Theme::get(cx);
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .children(self.children);
        let layout = div()
            .id(self.id)
            .flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.text)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .font_family(theme.font_family.clone());

        if !is_compact {
            return layout
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .w(WIDTH)
                        .h_full()
                        .border_r(theme.border_width)
                        .border_color(theme.border)
                        .bg(theme.surface)
                        .child(navigation),
                )
                .child(content);
        }

        let bar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(Space::S8)
            .w_full()
            .p(Space::S8)
            .border_b(theme.border_width)
            .border_color(theme.border)
            .bg(theme.surface)
            .child({
                let is_open = is_open.clone();
                Button::new("open", "Pages")
                    .variant(ButtonVariant::Ghost)
                    .icon(Icon::Menu)
                    .icon_only()
                    .expanded(shows_drawer)
                    .on_click(move |_, _, cx| {
                        is_open.update(cx, |is_open, cx| {
                            *is_open = true;
                            cx.notify();
                        })
                    })
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(current),
            );
        let container = Container {
            radius: theme.radius.sheet,
            padding: Space::S8.px(),
            border_width: surface_border(theme),
        };
        let drawer = shows_drawer.then(|| Modal {
            id: "drawer".into(),
            label: self.title,
            role: Role::Dialog,
            placement: Placement::Left,
            first_focus: None,
            on_close: Rc::new(move |_, cx| {
                is_open.update(cx, |is_open, cx| {
                    *is_open = false;
                    cx.notify();
                })
            }),
            content: nested(
                container,
                rounded_except(div(), container.radius, &[Edge::Left])
                    .flex()
                    .flex_col()
                    .w(WIDTH)
                    .max_w_full()
                    .h_full()
                    .border(container.border_width)
                    .border_color(theme.border)
                    .bg(theme.surface)
                    .shadow(theme.card_shadows())
                    .child(navigation),
            )
            .into_any_element(),
        });
        layout.flex_col().child(bar).child(content).children(drawer)
    }
}

type ItemHandler = Rc<dyn Fn(usize, bool, &mut Window, &mut App)>;

/// The title and the list.
#[derive(IntoElement)]
struct Navigation {
    id: ElementId,
    title: SharedString,
    items: Vec<(SharedString, Option<Icon>)>,
    selected: usize,
    /// Called with the index, and whether it was a click.
    on_change: ItemHandler,
}

impl RenderOnce for Navigation {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let theme = Theme::get(cx);
        let radius = theme.radius.control;
        let count = self.items.len();
        let selected = self.selected;
        let on_key = self.on_change.clone();
        let on_change = self.on_change;
        let items = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, (label, icon))| {
                let is_selected = index == selected;
                let on_change = on_change.clone();
                let hover = theme.hover;
                div()
                    .id(index)
                    .role(Role::Link)
                    .aria_label(label.clone())
                    .aria_selected(is_selected)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(Space::S8)
                    .h(theme.min_target)
                    .px(Space::S8)
                    .rounded(radius)
                    .cursor_pointer()
                    .map(|item| {
                        if is_selected {
                            item.aria_active_descendant()
                                .bg(theme.tone(Tone::Accent).background)
                                .text_color(theme.tone(Tone::Accent).text)
                                .font_weight(FontWeight::MEDIUM)
                                .children(accent_bar(Edge::Left, theme.text_accent, theme))
                        } else {
                            item.hover(move |style| style.bg(hover))
                        }
                    })
                    .children(icon)
                    .child(div().min_w_0().truncate().child(label))
                    .when(is_selected && shows_focus, |item| {
                        item.child(focus_ring(radius, px(0.), theme))
                    })
                    .on_click(move |_, window, cx| on_change(index, true, window, cx))
            });
        let list = div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(self.title.clone())
            .track_focus(&focus)
            .child(reveal_when_focused(&focus))
            .flex()
            .flex_col()
            .gap(Space::S4)
            .p(Space::S8)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if let Some(next) = choice_for_key(event, selected, count) {
                    cx.stop_propagation();
                    on_key(next, false, window, cx);
                }
            })
            .children(items);
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex_none()
                    .px(Space::S16)
                    .pt(Space::S16)
                    .pb(Space::S8)
                    .text_size(theme.title.size)
                    .line_height(theme.title.line_height)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title),
            )
            .child(ScrollArea::new("navigation").child(list))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, point, size};

    use super::*;

    struct TestView(usize);

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Sidebar::new("sidebar", "App", self.0)
                .item("First", None)
                .item("Second", None)
                .item("Third", None)
                .on_change(cx.processor(|this: &mut Self, index, _, cx| {
                    this.0 = index;
                    cx.notify();
                }))
                .child(div().debug_selector(|| "content".into()).child("Content"))
        }
    }

    #[gpui::test]
    fn moves_behind_a_button_in_a_narrow_window(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView(0)
        });
        cx.simulate_resize(size(px(1000.), px(600.)));
        let left = |cx: &mut gpui::VisualTestContext| cx.debug_bounds("content").unwrap().left();
        assert_eq!(left(cx), WIDTH);
        cx.simulate_keystrokes("tab down");
        assert_eq!(view.read_with(cx, |view, _| view.0), 1);

        cx.simulate_resize(size(px(400.), px(600.)));
        assert_eq!(left(cx), px(0.));
        cx.simulate_click(point(px(28.), px(28.)), Modifiers::none());
        cx.run_until_parked();
        // The title is 48 high, then 8 of padding and two items with a gap.
        let third = point(px(100.), px(48. + 8. + 44. * 2. + 20.));
        cx.simulate_click(third, Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.0), 2);
        // The list is gone, so the same click doesn't reach the first item.
        cx.run_until_parked();
        cx.simulate_click(point(px(100.), px(76.)), Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.0), 2);
    }
}
