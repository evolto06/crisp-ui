use gpui::{AnyElement, App, ElementId, Role, SharedString, Window, div, prelude::*};

use crate::{Container, Edge, Space, Theme, nested, style::corners::rounded_except};

/// A raised bar that holds a row of related buttons.
///
/// The buttons' corners run parallel to the corners of the bar.
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    label: SharedString,
    touching: Vec<Edge>,
    children: Vec<AnyElement>,
}

impl Toolbar {
    /// `label` is what a screen reader calls the toolbar. It isn't drawn.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            touching: Vec::new(),
            children: Vec::new(),
        }
    }

    /// The toolbar is against this edge of the window, so its corners there are
    /// square. Call it once for each edge.
    pub fn touching(mut self, edge: Edge) -> Self {
        self.touching.push(edge);
        self
    }
}

impl ParentElement for Toolbar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Toolbar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let container = Container {
            radius: theme.radius.card,
            padding: Space::S8.inside(theme.border_width),
            border_width: theme.border_width,
        };
        rounded_except(div(), container.radius, &self.touching)
            .id(self.id)
            .role(Role::Toolbar)
            .aria_label(self.label)
            .flex()
            .max_w_full()
            .border(container.border_width)
            .border_color(theme.border)
            .bg(theme.surface)
            .shadow(theme.card_shadows())
            .child(nested(
                container,
                div()
                    .flex()
                    .flex_wrap()
                    .gap(Space::S8)
                    .p(container.padding)
                    .children(self.children),
            ))
    }
}
