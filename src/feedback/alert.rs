use gpui::{
    AnyElement, App, ElementId, FontWeight, Role, SharedString, Window, accesskit, div, prelude::*,
};

use crate::{
    Button, ButtonVariant, Container, Icon, Space, Theme, Tone, internal::accessible::accessible,
    nested,
};

type CloseHandler = Box<dyn Fn(&mut Window, &mut App)>;

/// A message that stays in the page, next to what it is about.
///
/// Use a [`Notification`](crate::Notification) instead for something that has
/// just happened and doesn't have to stay.
#[derive(IntoElement)]
pub struct Alert {
    id: ElementId,
    tone: Tone,
    title: SharedString,
    children: Vec<AnyElement>,
    on_close: Option<CloseHandler>,
}

impl Alert {
    /// The tone also picks the icon, so that the meaning doesn't depend on
    /// seeing the color.
    pub fn new(id: impl Into<ElementId>, tone: Tone, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            tone,
            title: title.into(),
            children: Vec::new(),
            on_close: None,
        }
    }

    /// Adds a button that closes the alert. Stop drawing it when this is called.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Box::new(handler));
        self
    }
}

impl ParentElement for Alert {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

pub(crate) fn tone_icon(tone: Tone) -> Icon {
    match tone {
        Tone::Neutral | Tone::Accent => Icon::Info,
        Tone::Success => Icon::Success,
        Tone::Warning => Icon::Warning,
        Tone::Danger => Icon::Error,
    }
}

/// How urgently a screen reader reads a message.
pub(crate) fn tone_role(tone: Tone) -> (Role, accesskit::Live) {
    match tone {
        Tone::Danger => (Role::Alert, accesskit::Live::Assertive),
        _ => (Role::Status, accesskit::Live::Polite),
    }
}

/// An icon in the middle of the first line of text beside it.
pub(crate) fn line_icon(icon: Icon, tone: Tone, theme: &Theme) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(theme.body.line_height)
        .text_color(theme.tone(tone).text)
        .child(icon)
}

impl RenderOnce for Alert {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let colors = theme.tone(self.tone);
        let container = Container {
            radius: theme.radius.card,
            padding: Space::S16.inside(theme.border_width),
            border_width: theme.border_width,
        };
        let (role, live) = tone_role(self.tone);
        let content = div()
            .flex()
            .gap(Space::S8)
            .p(container.padding)
            .child(line_icon(tone_icon(self.tone), self.tone, theme))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(Space::S8)
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.title.clone()),
                    )
                    .children(self.children),
            )
            .when_some(self.on_close, |content, on_close| {
                content.child(
                    // Centers the button on the first line, without making the
                    // alert higher.
                    div()
                        .flex_none()
                        .my(-Space::S8.px())
                        .mr(-Space::S8.px())
                        .child(
                            Button::new("close", "Close")
                                .variant(ButtonVariant::Ghost)
                                .icon(Icon::Close)
                                .icon_only()
                                .on_click(move |_, window, cx| on_close(window, cx)),
                        ),
                )
            });
        let element = div()
            .id(self.id)
            .role(role)
            .aria_label(self.title)
            .w_full()
            .rounded(container.radius)
            .border(container.border_width)
            .border_color(colors.border)
            .bg(colors.background)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .child(nested(container, content));
        accessible(element, move |node| node.set_live(live))
    }
}
