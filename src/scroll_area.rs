use gpui::{
    AnyElement, App, Bounds, CursorStyle, DispatchPhase, ElementId, Entity, Hitbox, HitboxBehavior,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, ScrollHandle, Window,
    canvas, div, fill, point, prelude::*, px, size,
};

use crate::{Space, Theme};

/// The width of the strip that reacts to the mouse.
pub(crate) const TRACK_WIDTH: Pixels = Space::S16.px();
const THUMB_WIDTH: Pixels = Space::S8.px();
const THUMB_MIN_HEIGHT: Pixels = Space::S32.px();
/// Kept free around a control that is scrolled into view. This is enough for
/// its tooltip, which would otherwise cover the control.
const REVEAL_MARGIN: Pixels = Space::eights(5).px();

/// Content that scrolls up and down when it is taller than the space it gets.
///
/// Put it in a `flex_col` parent with a limited height. It shows a scrollbar
/// when there is something to scroll, and scrolls to controls that are reached
/// with Tab.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    reveal_margin: Pixels,
    fills_parent: bool,
    children: Vec<AnyElement>,
}

#[derive(Default)]
pub(crate) struct ScrollState {
    handle: ScrollHandle,
    /// While the thumb is dragged, how far below its top it was grabbed.
    grabbed_at: Option<Pixels>,
}

impl ScrollState {
    pub fn new(handle: ScrollHandle) -> Self {
        Self {
            handle,
            grabbed_at: None,
        }
    }
}

impl ScrollArea {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            reveal_margin: REVEAL_MARGIN,
            fills_parent: false,
            children: Vec::new(),
        }
    }

    /// The space to keep around what is scrolled into view.
    pub(crate) fn reveal_margin(mut self, margin: Pixels) -> Self {
        self.reveal_margin = margin;
        self
    }

    /// Takes all the height of the parent, so that the shadows of short
    /// content aren't cut off below it.
    pub(crate) fn fill_parent(mut self) -> Self {
        self.fills_parent = true;
        self
    }
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ScrollState::default());
        let handle = state.read(cx).handle.clone();
        div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .when(self.fills_parent, |area| area.flex_1())
            .child(
                div()
                    .id(self.id)
                    .w_full()
                    .min_h_0()
                    .when(self.fills_parent, |area| area.flex_1())
                    .overflow_y_scroll()
                    .track_scroll(&handle)
                    .children(self.children),
            )
            .child(scrollbar(state, self.reveal_margin))
    }
}

struct Scrollbar {
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    hitbox: Hitbox,
}

/// A scrollbar on the right of a scrolling sibling. It has to come after that
/// sibling, in the same parent.
pub(crate) fn scrollbar(state: Entity<ScrollState>, reveal_margin: Pixels) -> impl IntoElement {
    let paint_state = state.clone();
    // This comes after the content, whose size and requests are known by now.
    canvas(
        move |bounds, window, cx| {
            let handle = state.read(cx).handle.clone();
            reveal_requested(&handle, reveal_margin, window, cx);
            measure(&handle, bounds).map(|(track, thumb)| Scrollbar {
                track,
                thumb,
                hitbox: window.insert_hitbox(track, HitboxBehavior::BlockMouseExceptScroll),
            })
        },
        move |_, scrollbar, window, cx| {
            if let Some(scrollbar) = scrollbar {
                paint_scrollbar(scrollbar, paint_state, window, cx);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Scrolls to whatever the content asked to have in view.
fn reveal_requested(handle: &ScrollHandle, margin: Pixels, window: &mut Window, cx: &mut App) {
    let Some(target) = window.take_autoscroll() else {
        return;
    };
    let view = handle.bounds();
    let offset = handle.offset();
    let above = view.top() + margin - target.top();
    let below = target.bottom() + margin - view.bottom();
    let shift = if above > px(0.) {
        above
    } else if below > px(0.) {
        // A target that is taller than the view shows its top.
        -below.min(-above)
    } else {
        px(0.)
    };
    let y = (offset.y + shift).clamp(-handle.max_offset().y, px(0.));
    let shift = y - offset.y;
    if shift != px(0.) {
        handle.set_offset(point(offset.x, y));
        window.defer(cx, |window, _| window.refresh());
    }
    // This area may itself be out of view, inside another one.
    window.request_autoscroll(target + point(px(0.), shift));
}

/// The bounds of the track and the thumb. `None` when everything fits.
fn measure(
    handle: &ScrollHandle,
    bounds: Bounds<Pixels>,
) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
    let hidden = handle.max_offset().y;
    let height = bounds.size.height;
    if hidden < px(1.) || height <= THUMB_MIN_HEIGHT {
        return None;
    }
    let track = Bounds::new(
        point(bounds.right() - TRACK_WIDTH, bounds.top()),
        size(TRACK_WIDTH, height),
    );
    let thumb_height = (height * (height / (height + hidden))).max(THUMB_MIN_HEIGHT);
    let progress = (-handle.offset().y / hidden).clamp(0., 1.);
    let thumb = Bounds::new(
        point(
            track.right() - THUMB_WIDTH - Space::S4.px(),
            track.top() + (height - thumb_height) * progress,
        ),
        size(THUMB_WIDTH, thumb_height),
    );
    Some((track, thumb))
}

fn paint_scrollbar(
    scrollbar: Scrollbar,
    state: Entity<ScrollState>,
    window: &mut Window,
    cx: &mut App,
) {
    let Scrollbar {
        track,
        thumb,
        hitbox,
    } = scrollbar;
    let theme = Theme::get(cx);
    let is_dragging = state.read(cx).grabbed_at.is_some();
    let color = if is_dragging {
        theme.text_muted
    } else {
        theme.control_border
    };
    window.paint_quad(fill(thumb, color).corner_radii(theme.radius.full.min(THUMB_WIDTH / 2.)));
    window.set_cursor_style(CursorStyle::Arrow, &hitbox);

    let scroll_to = move |state: &Entity<ScrollState>, thumb_top: Pixels, cx: &mut App| {
        state.update(cx, |state, cx| {
            let progress = (thumb_top - track.top()) / (track.size.height - thumb.size.height);
            let hidden = state.handle.max_offset().y;
            let x = state.handle.offset().x;
            state
                .handle
                .set_offset(point(x, -hidden * progress.clamp(0., 1.)));
            cx.notify();
        });
    };

    window.on_mouse_event({
        let state = state.clone();
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble
                || event.button != MouseButton::Left
                || !hitbox.is_hovered(window)
            {
                return;
            }
            // A click beside the thumb first centers the thumb on the mouse.
            let is_on_thumb = (thumb.top()..thumb.bottom()).contains(&event.position.y);
            let grabbed_at = if is_on_thumb {
                event.position.y - thumb.top()
            } else {
                thumb.size.height / 2.
            };
            state.update(cx, |state, _| state.grabbed_at = Some(grabbed_at));
            scroll_to(&state, event.position.y - grabbed_at, cx);
            window.refresh();
            cx.stop_propagation();
        }
    });
    if !is_dragging {
        return;
    }
    window.on_mouse_event({
        let state = state.clone();
        move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && let Some(grabbed_at) = state.read(cx).grabbed_at
            {
                scroll_to(&state, event.position.y - grabbed_at, cx);
                window.refresh();
                cx.stop_propagation();
            }
        }
    });
    window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            state.update(cx, |state, _| state.grabbed_at = None);
            window.refresh();
        }
    });
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext};

    use super::*;
    use crate::Button;

    struct TestView;

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(
                    ScrollArea::new("scroll").children((0..20usize).map(|index| {
                        div()
                            .h(px(100.))
                            .debug_selector(move || format!("row {index}"))
                            .child(Button::new(index, "Button"))
                    })),
                )
        }
    }

    fn open(cx: &mut TestAppContext) -> &mut VisualTestContext {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView
        });
        cx.simulate_resize(size(px(400.), px(500.)));
        cx.run_until_parked();
        cx
    }

    fn top_of(cx: &mut VisualTestContext, row: &'static str) -> Pixels {
        cx.debug_bounds(row).unwrap().top()
    }

    #[gpui::test]
    fn tab_scrolls_to_the_focused_control(cx: &mut TestAppContext) {
        let cx = open(cx);
        for _ in 0..4 {
            cx.simulate_keystrokes("tab");
        }
        assert_eq!(top_of(cx, "row 0"), px(0.));
        for _ in 0..8 {
            cx.simulate_keystrokes("tab");
        }
        let top = top_of(cx, "row 11");
        assert!(top > px(0.) && top < px(464.), "{top:?}");
        for _ in 0..11 {
            cx.simulate_keystrokes("shift-tab");
        }
        assert_eq!(top_of(cx, "row 0"), px(0.));
    }

    #[gpui::test]
    fn dragging_the_thumb_scrolls(cx: &mut TestAppContext) {
        let cx = open(cx);
        let x = px(394.);
        cx.simulate_mouse_down(point(x, px(10.)), MouseButton::Left, Modifiers::none());
        // The mouse may leave the scrollbar during a drag.
        let below = point(px(100.), px(900.));
        cx.simulate_mouse_move(below, MouseButton::Left, Modifiers::none());
        assert_eq!(top_of(cx, "row 19"), px(400.));
        cx.simulate_mouse_up(below, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(point(x, px(10.)), None, Modifiers::none());
        assert_eq!(top_of(cx, "row 19"), px(400.));
    }
}
