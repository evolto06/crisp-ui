use gpui::{AnyElement, App, FontWeight, Role, SharedString, Window, div, prelude::*, px};

use crate::{
    Breakpoint, Container, Edge, Space, Theme, nested,
    style::corners::{rounded_except, surface_border},
};

/// A raised panel that groups related content. Its children are stacked from the
/// top, with space between them.
#[derive(IntoElement, Default)]
pub struct Card {
    title: Option<SharedString>,
    touching: Vec<Edge>,
    children: Vec<AnyElement>,
}

impl Card {
    /// Creates an empty card surface.
    pub fn new() -> Self {
        Self::default()
    }

    /// A heading above the content.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The card is against this edge of the window, so its corners there are
    /// square. Call it once for each edge.
    pub fn touching(mut self, edge: Edge) -> Self {
        self.touching.push(edge);
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let padding = match Breakpoint::of(window) {
            Breakpoint::Compact if theme.padding.card > Space::S16 => Space::S16,
            _ => theme.padding.card,
        };
        let container = Container {
            radius: theme.radius.card,
            padding: padding.inside(surface_border(theme)),
            border_width: surface_border(theme),
        };
        rounded_except(div(), container.radius, &self.touching)
            .w_full()
            .border(container.border_width)
            .border_color(theme.border)
            .bg(theme.surface)
            .shadow(theme.card_shadows())
            .text_color(theme.text)
            .child(nested(
                container,
                div()
                    .flex()
                    .flex_col()
                    .gap(Space::S24)
                    .w_full()
                    .p(container.padding)
                    .when_some(self.title, |card, title| {
                        card.child(
                            div()
                                .id("title")
                                .role(Role::Heading)
                                .aria_label(title.clone())
                                .text_size(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                    })
                    .children(self.children),
            ))
    }
}
