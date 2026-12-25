//! What a dialog and a drawer have in common: they cover the window, keep the
//! focus inside, and close with Escape or a click beside them.

use std::{cell::Cell, collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, AnyWindowHandle, App, AsyncApp, ElementId, FocusHandle, Global, KeyBinding,
    MouseButton, Pixels, Role, SharedString, Window, WindowId, anchored, black, deferred, div,
    point, prelude::*, px,
};

use crate::{
    Space, Theme,
    internal::focus::{Dismiss, FocusNext, FocusPrevious, move_focus_within},
    style::nested::in_modal,
};

const KEY_CONTEXT: &str = "Modal";

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Dismiss, Some(KEY_CONTEXT))]);
}

pub(crate) type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// How many modals are open in each window. A modal closes while its window is
/// being drawn, when it can only reach its own copy of the counter.
#[derive(Default)]
struct OpenModals(HashMap<WindowId, Rc<Cell<usize>>>);

impl Global for OpenModals {}

pub(crate) fn open_modals(window: &Window, cx: &App) -> usize {
    cx.try_global::<OpenModals>()
        .and_then(|open| open.0.get(&window.window_handle().window_id()))
        .map_or(0, |count| count.get())
}

/// Exists for as long as the modal is drawn.
struct OpenModal {
    focus: FocusHandle,
    window: AnyWindowHandle,
    previous_focus: Option<FocusHandle>,
    open_modals: Rc<Cell<usize>>,
    cx: AsyncApp,
}

impl OpenModal {
    fn new(first_focus: Option<FocusHandle>, window: &mut Window, cx: &mut App) -> Self {
        let focus = cx.focus_handle();
        let previous_focus = window.focused(cx);
        window.defer(cx, {
            let focus = first_focus.unwrap_or_else(|| focus.clone());
            move |window, cx| focus.focus(window, cx)
        });
        let window = window.window_handle();
        let open_modals = cx.default_global::<OpenModals>();
        let open_modals = open_modals.0.entry(window.window_id()).or_default().clone();
        open_modals.set(open_modals.get() + 1);
        Self {
            focus,
            window,
            previous_focus,
            open_modals,
            cx: cx.to_async(),
        }
    }
}

impl Drop for OpenModal {
    fn drop(&mut self) {
        self.open_modals.set(self.open_modals.get() - 1);
        let Some(previous_focus) = self.previous_focus.take() else {
            return;
        };
        let window = self.window;
        // The window is being drawn at this point, so it can't be updated until
        // later.
        self.cx
            .spawn(async move |cx| {
                // An error means the window has closed.
                window
                    .update(cx, |_, window, cx| previous_focus.focus(window, cx))
                    .ok();
            })
            .detach();
    }
}

pub(crate) enum Placement {
    /// In the middle, with a margin, and at most this wide.
    Center(Pixels),
    /// The same, but near the top, so that it doesn't move when it grows.
    Top(Pixels),
    /// Against the bottom edge of the window.
    Bottom,
    /// Against the left edge of the window.
    Left,
}

#[derive(IntoElement)]
pub(crate) struct Modal {
    pub id: ElementId,
    pub label: SharedString,
    pub role: Role,
    pub placement: Placement,
    pub on_close: CloseHandler,
    /// What has the focus at first, if not the modal itself.
    pub first_focus: Option<FocusHandle>,
    pub content: AnyElement,
}

impl RenderOnce for Modal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window.with_global_id(self.id.clone(), |id, window| {
            window.with_element_state(id, |modal, window| {
                let modal = modal.unwrap_or_else(|| OpenModal::new(self.first_focus, window, cx));
                (modal.focus.clone(), modal)
            })
        });
        let theme = Theme::get(cx);
        let window_size = window.viewport_size();
        let margin = Space::S16;
        let move_within = |direction| {
            let focus = focus.clone();
            move |window: &mut Window, cx: &mut App| {
                move_focus_within(&focus, direction, window, cx);
            }
        };
        let next = move_within(Window::focus_next);
        let previous = move_within(Window::focus_prev);
        let close_on_escape = self.on_close.clone();
        let close_on_click = self.on_close;

        // Clicks on the content must not reach the backdrop, which closes it.
        let content = div()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(in_modal(self.content));
        let backdrop = div()
            .id(self.id)
            .role(self.role)
            .aria_label(self.label)
            .key_context(KEY_CONTEXT)
            .track_focus(&focus)
            .on_action(move |_: &Dismiss, window, cx| close_on_escape(window, cx))
            .on_action(move |_: &FocusNext, window, cx| next(window, cx))
            .on_action(move |_: &FocusPrevious, window, cx| previous(window, cx))
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                close_on_click(window, cx);
            })
            .flex()
            .w(window_size.width)
            .h(window_size.height)
            .bg(black().opacity(0.45))
            .text_color(theme.text)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .font_family(theme.font_family.clone())
            .map(|backdrop| match self.placement {
                Placement::Center(width) => backdrop
                    .items_center()
                    .justify_center()
                    .p(margin)
                    .child(content.w_full().max_w(width).max_h_full()),
                Placement::Top(width) => backdrop
                    .items_start()
                    .justify_center()
                    .p(margin)
                    .pt((window_size.height / 8.).max(margin.px()))
                    .child(content.w_full().max_w(width).max_h_full()),
                Placement::Bottom => backdrop
                    .items_end()
                    .pt(margin)
                    .child(content.w_full().max_h_full()),
                Placement::Left => backdrop
                    .pr(Space::eights(6))
                    .child(content.h_full().max_w_full()),
            });
        deferred(anchored().position(point(px(0.), px(0.))).child(backdrop)).with_priority(10)
    }
}
