use std::{collections::HashMap, rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, FontWeight, Global, SharedString, Window, WindowId, anchored, deferred, div,
    point, prelude::*, px,
};

use crate::{
    Breakpoint, Button, ButtonVariant, Container, Icon, Space, Theme, Tone,
    feedback::alert::{line_icon, tone_icon, tone_role},
    internal::accessible::accessible,
    nested,
};

/// Long enough to read two lines without hurry.
const VISIBLE_FOR: Duration = Duration::from_secs(6);
/// The oldest one goes when there are more.
const MOST: usize = 3;

type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A short message about something that has just happened, in the corner of the
/// window.
///
/// ```ignore
/// Notification::new(Tone::Success, "File saved").show(window, cx);
/// ```
///
/// It goes away after a few seconds, but not while the mouse is on it. One that
/// reports an error or has an action stays until the user closes it.
///
/// They show in any window that has a [`Page`](crate::Page).
#[derive(Clone)]
pub struct Notification {
    tone: Tone,
    title: SharedString,
    description: Option<SharedString>,
    action: Option<(SharedString, ClickHandler)>,
}

impl Notification {
    /// Creates a notification with the given semantic `tone` and `title`.
    pub fn new(tone: Tone, title: impl Into<SharedString>) -> Self {
        Self {
            tone,
            title: title.into(),
            description: None,
            action: None,
        }
    }

    /// Adds supporting text below the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Adds a button, such as "Undo". A click also closes the notification.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(on_click)));
        self
    }

    fn goes_away(&self) -> bool {
        self.tone != Tone::Danger && self.action.is_none()
    }

    /// Displays this notification in the corner of `window`.
    pub fn show(self, window: &mut Window, cx: &mut App) {
        let window_id = window.window_handle().window_id();
        let goes_away = self.goes_away();
        let notifications = cx.default_global::<Notifications>();
        notifications.last_id += 1;
        let id = notifications.last_id;
        let shown = notifications.windows.entry(window_id).or_default();
        if shown.len() == MOST {
            shown.remove(0);
        }
        shown.push(Shown {
            id,
            notification: self,
            is_hovered: false,
        });
        window.refresh();
        if goes_away {
            close_later(id, window, cx);
        }
    }
}

struct Shown {
    id: usize,
    notification: Notification,
    is_hovered: bool,
}

#[derive(Default)]
struct Notifications {
    windows: HashMap<WindowId, Vec<Shown>>,
    last_id: usize,
}

impl Global for Notifications {}

fn close_later(id: usize, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(VISIBLE_FOR).await;
            // An error means the window has closed.
            cx.update(|window, cx| {
                let window_id = window.window_handle().window_id();
                let is_hovered = cx
                    .default_global::<Notifications>()
                    .windows
                    .get(&window_id)
                    .is_some_and(|shown| {
                        shown.iter().any(|shown| shown.id == id && shown.is_hovered)
                    });
                // Leaving it with the mouse starts the time again.
                if !is_hovered {
                    close(id, window, cx);
                }
            })
            .ok();
        })
        .detach();
}

fn close(id: usize, window: &mut Window, cx: &mut App) {
    let window_id = window.window_handle().window_id();
    let windows = &mut cx.default_global::<Notifications>().windows;
    if let Some(shown) = windows.get_mut(&window_id) {
        shown.retain(|shown| shown.id != id);
        if shown.is_empty() {
            windows.remove(&window_id);
        }
        window.refresh();
    }
}

/// The notifications of this window.
#[derive(IntoElement)]
pub(crate) struct NotificationArea;

impl RenderOnce for NotificationArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let window_id = window.window_handle().window_id();
        let shown: Vec<(usize, Notification)> = cx
            .try_global::<Notifications>()
            .and_then(|notifications| notifications.windows.get(&window_id))
            .into_iter()
            .flatten()
            .map(|shown| (shown.id, shown.notification.clone()))
            .collect();
        if shown.is_empty() {
            return div().into_any_element();
        }
        let theme = Theme::get(cx);
        let size = window.viewport_size();
        let (margin, width) = match Breakpoint::of(window) {
            Breakpoint::Compact => (Space::S16, size.width - Space::S16.px() * 2.),
            Breakpoint::Medium | Breakpoint::Expanded => (Space::S24, Space::eights(45).px()),
        };
        let stack = div()
            .flex()
            .flex_col()
            .gap(Space::S8)
            .w(width)
            .text_color(theme.text)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .font_family(theme.font_family.clone())
            .children(
                shown
                    .into_iter()
                    .map(|(id, notification)| card(id, notification, theme)),
            );
        // Above everything but tooltips.
        deferred(
            anchored()
                .anchor(gpui::Anchor::BottomRight)
                .position(point(size.width - margin.px(), size.height - margin.px()))
                .snap_to_window_with_margin(px(0.))
                .child(stack),
        )
        .with_priority(18)
        .into_any_element()
    }
}

fn card(id: usize, notification: Notification, theme: &Theme) -> AnyElement {
    let goes_away = notification.goes_away();
    let Notification {
        tone,
        title,
        description,
        action,
    } = notification;
    let container = Container {
        radius: theme.radius.card,
        padding: Space::S16.inside(theme.border_width),
        border_width: theme.border_width,
    };
    let (role, live) = tone_role(tone);
    let content =
        div()
            .flex()
            .gap(Space::S8)
            .p(container.padding)
            .child(line_icon(tone_icon(tone), tone, theme))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).child(title.clone()))
                    .when_some(description.clone(), |text, description| {
                        text.child(div().text_color(theme.text_muted).child(description))
                    })
                    .when_some(action, |text, (label, on_click)| {
                        text.child(div().mt(Space::S8).child(
                            Button::new("action", label).on_click(move |_, window, cx| {
                                close(id, window, cx);
                                on_click(window, cx);
                            }),
                        ))
                    }),
            )
            .child(
                // Centers the button on the first line.
                div()
                    .flex_none()
                    .my(-Space::S8.px())
                    .mr(-Space::S8.px())
                    .child(
                        Button::new("close", "Close")
                            .variant(ButtonVariant::Ghost)
                            .icon(Icon::Close)
                            .icon_only()
                            .on_click(move |_, window, cx| close(id, window, cx)),
                    ),
            );
    let element = div()
        .id(("notification", id))
        .role(role)
        .aria_label(title)
        .when_some(
            description,
            gpui::StatefulInteractiveElement::aria_description,
        )
        .occlude()
        .w_full()
        .rounded(container.radius)
        .border(container.border_width)
        .border_color(theme.border)
        .bg(theme.surface)
        .shadow(theme.card_shadows())
        .on_hover(move |is_hovered, window, cx| {
            let window_id = window.window_handle().window_id();
            let notifications = cx.default_global::<Notifications>();
            let shown = notifications
                .windows
                .get_mut(&window_id)
                .and_then(|shown| shown.iter_mut().find(|shown| shown.id == id));
            if let Some(shown) = shown {
                shown.is_hovered = *is_hovered;
                if !is_hovered && goes_away {
                    close_later(id, window, cx);
                }
            }
        })
        .child(nested(container, content));
    accessible(element, move |node| node.set_live(live)).into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::{Page, testing::show};

    #[gpui::test]
    fn messages_go_away_but_errors_and_actions_stay(cx: &mut TestAppContext) {
        let (_, cx) = show(cx, (), |(), _| Page::new());
        let titles = |cx: &mut gpui::VisualTestContext| -> Vec<SharedString> {
            cx.update(|_, cx| {
                cx.default_global::<Notifications>()
                    .windows
                    .values()
                    .flatten()
                    .map(|shown| shown.notification.title.clone())
                    .collect()
            })
        };
        cx.update(|window, cx| {
            Notification::new(Tone::Success, "Oldest").show(window, cx);
            Notification::new(Tone::Success, "Saved").show(window, cx);
            Notification::new(Tone::Danger, "Failed").show(window, cx);
            Notification::new(Tone::Neutral, "Deleted")
                .action("Undo", |_, _| ())
                .show(window, cx);
        });
        cx.run_until_parked();
        assert_eq!(titles(cx), ["Saved", "Failed", "Deleted"]);
        cx.executor().advance_clock(VISIBLE_FOR);
        cx.run_until_parked();
        assert_eq!(titles(cx), ["Failed", "Deleted"]);
    }
}
