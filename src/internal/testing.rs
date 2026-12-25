//! What the tests of the components share: a window, a view and its input.

use gpui::{
    AnyElement, App, Context, Entity, Focusable, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
    Render, TestAppContext, VisualTestContext, Window, point, prelude::*, px, size,
};

type Draw<S> = Box<dyn Fn(&S, &mut Context<TestView<S>>) -> AnyElement>;

/// A view that keeps the state of a test and draws it with a function.
pub(crate) struct TestView<S: 'static> {
    pub(crate) state: S,
    draw: Draw<S>,
}

impl<S> Render for TestView<S> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.draw)(&self.state, cx)
    }
}

/// Opens an active window with a view.
pub(crate) fn open<V: Render>(
    cx: &mut TestAppContext,
    new: impl FnOnce(&mut Window, &mut Context<V>) -> V,
) -> (Entity<V>, &mut VisualTestContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        new(window, cx)
    });
    cx.run_until_parked();
    (view, cx)
}

/// Opens a window that draws a state with a function.
pub(crate) fn show<S, E: IntoElement>(
    cx: &mut TestAppContext,
    state: S,
    draw: impl Fn(&S, &mut Context<TestView<S>>) -> E + 'static,
) -> (Entity<TestView<S>>, &mut VisualTestContext) {
    let draw: Draw<S> = Box::new(move |state, cx| draw(state, cx).into_any_element());
    open(cx, |_, _| TestView { state, draw })
}

/// A handler that puts what a component reports into the state.
pub(crate) fn keep<S, T: 'static, F: Fn(&mut S, T) + 'static>(
    cx: &Context<TestView<S>>,
    change: F,
) -> impl Fn(T, &mut Window, &mut App) + use<S, T, F> {
    let view = cx.entity();
    move |value, _, cx| {
        view.update(cx, |view, cx| {
            change(&mut view.state, value);
            cx.notify();
        });
    }
}

/// Focuses a view. Unlike Tab, this doesn't select the text of a field.
pub(crate) fn focus<V: Focusable>(view: &Entity<V>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| view.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
}

pub(crate) fn state<S: Clone>(view: &Entity<TestView<S>>, cx: &VisualTestContext) -> S {
    view.read_with(cx, |view, _| view.state.clone())
}

pub(crate) fn change<S>(
    view: &Entity<TestView<S>>,
    cx: &mut VisualTestContext,
    change: impl FnOnce(&mut S),
) {
    view.update(cx, |view, cx| {
        change(&mut view.state);
        cx.notify();
    });
    cx.run_until_parked();
}

/// Presses and releases each key. `simulate_keystrokes` only presses, which
/// isn't enough for a control that acts when the key is released.
pub(crate) fn press(cx: &mut VisualTestContext, keys: &'static str) {
    for key in keys.split(' ') {
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }
    cx.run_until_parked();
}

pub(crate) fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    cx.run_until_parked();
}

/// Clicks the middle of the element with this debug selector.
pub(crate) fn click_on(cx: &mut VisualTestContext, name: &'static str) {
    let bounds = cx.debug_bounds(name).unwrap();
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

pub(crate) fn resize(cx: &mut VisualTestContext, width: f32, height: f32) {
    cx.simulate_resize(size(px(width), px(height)));
    cx.run_until_parked();
}
