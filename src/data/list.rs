use gpui::{
    AnyElement, App, ElementId, FontWeight, Role, SharedString, Window, div, prelude::*, px,
};

use crate::{
    Edge, Space, Theme, Tone,
    internal::focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    style::corners::accent_bar,
    style::nested::control_radius,
};

type ClickHandler = Box<dyn Fn(&mut Window, &mut App)>;

/// Things of the same kind below each other, such as saved files.
///
/// It draws every item, so use a [`Table`](crate::Table) for hundreds of them.
#[derive(IntoElement)]
pub struct List {
    id: ElementId,
    label: SharedString,
    items: Vec<ListItem>,
}

/// An item of a [`List`].
pub struct ListItem {
    title: SharedString,
    description: Option<SharedString>,
    leading: Option<AnyElement>,
    trailing: Option<AnyElement>,
    is_selected: bool,
    on_click: Option<ClickHandler>,
}

impl ListItem {
    /// Creates a list item with the given `title`.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            leading: None,
            trailing: None,
            is_selected: false,
            on_click: None,
        }
    }

    /// Adds secondary text below the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Goes before the text, such as an icon or an [`Avatar`](crate::Avatar).
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }

    /// Goes after the text, such as a [`Tag`](crate::Tag) or a button.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }

    /// Marks the item as currently selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.is_selected = selected;
        self
    }

    /// Makes the whole item react to clicks, Enter and Space.
    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl List {
    /// `label` is what a screen reader calls the list. It isn't drawn.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: Vec::new(),
        }
    }

    /// Appends a single item to the list.
    pub fn item(mut self, item: ListItem) -> Self {
        self.items.push(item);
        self
    }

    /// Appends multiple items to the list.
    pub fn items(mut self, items: impl IntoIterator<Item = ListItem>) -> Self {
        self.items.extend(items);
        self
    }
}

impl RenderOnce for List {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let radius = control_radius(cx);
        let count = self.items.len();
        let items: Vec<_> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let id = ElementId::from((self.id.clone(), index.to_string()));
                let focus = item
                    .on_click
                    .is_some()
                    .then(|| control_focus(&id, window, cx));
                let shows_focus = focus
                    .as_ref()
                    .is_some_and(|focus| shows_focus(focus, window));
                let theme = Theme::get(cx);
                let hover = theme.hover;
                let pressed = theme.border;
                let is_selected = item.is_selected;
                div()
                    .id(id)
                    .role(Role::ListItem)
                    .aria_label(item.title.clone())
                    .when_some(item.description.clone(), |item, text| {
                        item.aria_description(text)
                    })
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .relative()
                    .flex()
                    .items_center()
                    .gap(Space::S16)
                    .min_h(theme.min_target)
                    .p(Space::S8)
                    .rounded(radius)
                    .when(is_selected, |item| {
                        item.aria_selected(true)
                            .bg(theme.tone(Tone::Accent).background)
                            .children(accent_bar(Edge::Left, theme.text_accent, theme))
                    })
                    .children(item.leading)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(item.title),
                            )
                            .when_some(item.description, |text, description| {
                                text.child(
                                    div()
                                        .truncate()
                                        .text_size(theme.small.size)
                                        .line_height(theme.small.line_height)
                                        .text_color(theme.text_muted)
                                        .child(description),
                                )
                            }),
                    )
                    .when_some(item.trailing, |item, trailing| {
                        item.child(div().flex_none().child(trailing))
                    })
                    .when_some(item.on_click.zip(focus), |item, (on_click, focus)| {
                        item.track_focus(&focus)
                            .child(reveal_when_focused(&focus))
                            .cursor_pointer()
                            .when(!is_selected, |item| {
                                item.hover(|style| style.bg(hover))
                                    .active(|style| style.bg(pressed))
                            })
                            .on_click(move |_, window, cx| on_click(window, cx))
                            .when(shows_focus, |item| {
                                item.child(focus_ring(radius, px(0.), theme))
                            })
                    })
            })
            .collect();
        let theme = Theme::get(cx);
        div()
            .id(self.id)
            .role(Role::List)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .gap(Space::S4)
            .w_full()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .children(items)
    }
}
