//! Shared window startup helpers for the examples.

use gpui::{
    App, Bounds, Entity, Render, TitlebarOptions, Window, WindowBounds, WindowOptions, prelude::*,
    px, size,
};

#[allow(dead_code)]
pub(crate) fn run_window<V: Render + 'static>(
    title: &'static str,
    width: f32,
    height: f32,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    run_app(
        width,
        height,
        |_| {},
        move |window_bounds| WindowOptions {
            window_bounds: Some(window_bounds),
            window_min_size: Some(size(px(320.), px(400.))),
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                ..Default::default()
            }),
            ..Default::default()
        },
        build,
    );
}

pub(crate) fn run_app<V: Render + 'static>(
    width: f32,
    height: f32,
    setup: impl FnOnce(&mut App) + 'static,
    options: impl FnOnce(WindowBounds) -> WindowOptions + 'static,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    gpui_platform::application().run(move |cx: &mut App| {
        crisp_ui::init(cx);
        setup(cx);

        let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
        cx.open_window(options(WindowBounds::Windowed(bounds)), build)
            .detach_and_log_err(cx);

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
