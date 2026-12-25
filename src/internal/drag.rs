//! Following the mouse while the thumb of a control is dragged.

use std::rc::Rc;

use gpui::{
    App, Bounds, DispatchPhase, Entity, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window,
    canvas, point, prelude::*, px,
};

/// Called with a position inside the control, from 0 to 1 in both directions.
pub(crate) type MoveHandler = Rc<dyn Fn(Point<f32>, &mut Window, &mut App)>;

#[derive(Default)]
pub(crate) struct DragState {
    pub is_dragging: bool,
    bounds: Bounds<Pixels>,
}

impl DragState {
    pub(crate) fn fraction(&self, position: Point<Pixels>) -> Point<f32> {
        let Bounds { origin, size } = self.bounds;
        point(
            ((position.x - origin.x) / size.width).clamp(0., 1.),
            ((position.y - origin.y) / size.height).clamp(0., 1.),
        )
    }
}

/// Fills the parent, which is what the thumb moves in. The mouse can also be
/// outside it during a drag.
pub(crate) fn drag_area(state: Entity<DragState>, move_to: MoveHandler) -> impl IntoElement {
    canvas(
        {
            let state = state.clone();
            move |bounds, _, cx| state.update(cx, |state, _| state.bounds = bounds)
        },
        move |_, (), window, cx| {
            if !state.read(cx).is_dragging {
                return;
            }
            window.on_mouse_event({
                let state = state.clone();
                move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        let fraction = state.read(cx).fraction(event.position);
                        move_to(fraction, window, cx);
                        cx.stop_propagation();
                    }
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    state.update(cx, |state, _| state.is_dragging = false);
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .top(px(0.))
    .left(px(0.))
    .size_full()
}
