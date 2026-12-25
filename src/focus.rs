//! Moving the keyboard focus, and keeping the focused control in view.

use gpui::{
    App, Bounds, ElementId, FocusHandle, Global, KeyBinding, KeyDownEvent, Pixels, Window, actions,
    canvas, div, prelude::*, px,
};

use crate::{FocusRing, Theme};

actions!(rust_ui_library, [FocusNext, FocusPrevious, Dismiss]);

/// Whether the focus has just moved with the keyboard, so that the focused
/// control has to be scrolled into view when it is next drawn.
#[derive(Default)]
struct RevealFocused(bool);

impl Global for RevealFocused {}

pub(crate) type MoveFocus = fn(&mut Window, &mut App);

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    cx.on_action(|_: &FocusNext, cx| move_focus(cx, Window::focus_next));
    cx.on_action(|_: &FocusPrevious, cx| move_focus(cx, Window::focus_prev));
}

fn move_focus(cx: &mut App, direction: MoveFocus) {
    // The window is still handling the key press here, so it can only be
    // updated once that has finished.
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window() {
            // An error means the window has closed, which leaves no focus to move.
            window
                .update(cx, |_, window, cx| {
                    direction(window, cx);
                    cx.set_global(RevealFocused(true));
                })
                .ok();
        }
    });
}

/// Moves the focus to another control inside `container`, wrapping at its ends.
pub(crate) fn move_focus_within(
    container: &FocusHandle,
    direction: MoveFocus,
    window: &mut Window,
    cx: &mut App,
) {
    let mut first_visited = None;
    loop {
        direction(window, cx);
        let Some(focused) = window.focused(cx) else {
            break;
        };
        if focused != *container && container.contains(&focused, window) {
            break;
        }
        // Back at the first control outside the container, so it has none inside.
        if first_visited.as_ref() == Some(&focused) {
            container.focus(window, cx);
            break;
        }
        first_visited.get_or_insert(focused);
    }
    cx.set_global(RevealFocused(true));
}

/// The focus handle of a control that Tab stops at. It stays the same for as
/// long as the control with this `id` is drawn.
pub(crate) fn control_focus(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true))
        .read(cx)
        .clone()
}

/// The choice that a key moves to in a row of `count`, going around at the ends.
pub(crate) fn choice_for_key(event: &KeyDownEvent, selected: usize, count: usize) -> Option<usize> {
    if event.keystroke.modifiers.modified() || count == 0 {
        return None;
    }
    match event.keystroke.key.as_str() {
        "right" | "down" => Some((selected + 1) % count),
        "left" | "up" => Some((selected + count - 1) % count),
        "home" => Some(0),
        "end" => Some(count - 1),
        _ => None,
    }
}

/// Whether a control should show that it has the keyboard focus.
pub(crate) fn shows_focus(focus: &FocusHandle, window: &Window) -> bool {
    focus.is_focused(window) && window.last_input_was_keyboard()
}

/// A line around the parent, with corners that run parallel to the parent's.
/// `radius` and `border_width` are the parent's.
pub(crate) fn focus_ring(
    radius: Pixels,
    border_width: Pixels,
    theme: &Theme,
) -> impl IntoElement + use<> {
    let FocusRing { width, gap } = theme.focus_ring_size;
    let distance = gap + width;
    div()
        .absolute()
        // GPUI measures this from the inner edge of the parent's border.
        .inset(-(distance + border_width))
        .rounded(if radius > px(0.) {
            radius + distance
        } else {
            radius
        })
        .border(width)
        .border_color(theme.focus_ring)
}

/// An invisible child of a control, which scrolls the control into view when
/// the focus moves to it with the keyboard.
pub(crate) fn reveal_when_focused(focus: &FocusHandle) -> impl IntoElement + use<> {
    let focus = focus.clone();
    overlay(move |bounds, window, cx| {
        if focus.is_focused(window) && cx.default_global::<RevealFocused>().0 {
            cx.set_global(RevealFocused(false));
            window.request_autoscroll(bounds);
        }
    })
}

/// An invisible child that covers its parent, to learn the parent's bounds.
pub(crate) fn overlay(
    on_layout: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    canvas(on_layout, |_, _, _, _| ())
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}
