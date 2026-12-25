use gpui::{App, ElementId, Role, SharedString, Window, div, prelude::*, px};

use crate::{
    Icon, Space, Theme,
    internal::focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    style::nested::control_radius,
};

type ClickHandler = Box<dyn Fn(&mut Window, &mut App)>;

/// Where a page is in the application, with links to the pages above it.
#[derive(IntoElement)]
pub struct Breadcrumbs {
    id: ElementId,
    links: Vec<(SharedString, ClickHandler)>,
    current: SharedString,
}

impl Breadcrumbs {
    /// `current` is the name of the page that the user is on.
    pub fn new(id: impl Into<ElementId>, current: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            links: Vec::new(),
            current: current.into(),
        }
    }

    /// Adds a page above the current one, from the top down.
    pub fn link(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.links.push((label.into(), Box::new(on_click)));
        self
    }
}

impl RenderOnce for Breadcrumbs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let radius = control_radius(cx);
        let links: Vec<_> = self
            .links
            .into_iter()
            .enumerate()
            .map(|(index, (label, on_click))| {
                let id = ElementId::from((self.id.clone(), index.to_string()));
                let focus = control_focus(&id, window, cx);
                let shows_focus = shows_focus(&focus, window);
                let theme = Theme::get(cx);
                let text = theme.text;
                let link = div()
                    .id(id)
                    .role(Role::Link)
                    .aria_label(label.clone())
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(theme.min_target)
                    .min_w(theme.min_target)
                    .px(Space::S8)
                    .rounded(radius)
                    .cursor_pointer()
                    .hover(move |style| style.text_color(text).underline())
                    .track_focus(&focus)
                    .child(reveal_when_focused(&focus))
                    .on_click(move |_, window, cx| on_click(window, cx))
                    .child(label)
                    .when(shows_focus, |link| {
                        link.child(focus_ring(radius, px(0.), theme))
                    });
                div()
                    .flex()
                    .items_center()
                    // Room for the focus ring.
                    .gap(Space::S4)
                    .child(link)
                    .child(Icon::ChevronRight)
            })
            .collect();
        let theme = Theme::get(cx);
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label("Breadcrumbs")
            .flex()
            .flex_wrap()
            .items_center()
            // Lines the first word up with what is below.
            .ml(-Space::S8.px())
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text_muted)
            .children(links)
            .child(
                div()
                    .px(Space::S8)
                    .text_color(theme.text)
                    .child(self.current),
            )
    }
}
