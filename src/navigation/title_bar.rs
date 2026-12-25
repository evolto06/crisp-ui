use gpui::{
    AnyElement, App, Decorations, FontWeight, MouseButton, Pixels, SharedString, TitlebarOptions,
    Window, WindowControlArea, WindowDecorations, WindowOptions, div, point, prelude::*, px,
};

use crate::{Icon, Space, Theme};

/// The room that macOS needs for its own three buttons.
const MAC_BUTTONS_WIDTH: Pixels = Space::eights(10).px();

/// The top of a window, in the colors of the theme. It takes the place of the
/// system's title bar, so open the window with [`TitleBar::window_options`].
///
/// Dragging it moves the window, and a double click makes it as large as the
/// screen. Its children go next to the title, such as a [`Menu`](crate::Menu).
#[derive(IntoElement)]
pub struct TitleBar {
    title: SharedString,
    children: Vec<AnyElement>,
}

impl TitleBar {
    /// Creates a custom title bar displaying `title`.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            children: Vec::new(),
        }
    }

    /// The options of a window that draws its own title bar. The system still
    /// uses `title`, such as in the taskbar.
    pub fn window_options(title: impl Into<SharedString>) -> WindowOptions {
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(12.), px(16.))),
            }),
            window_decorations: Some(WindowDecorations::Client),
            ..WindowOptions::default()
        }
    }
}

impl ParentElement for TitleBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let is_mac = cfg!(target_os = "macos");
        // Some Linux desktops always draw a title bar, with these buttons.
        let has_system_bar = cfg!(any(target_os = "linux", target_os = "freebsd"))
            && matches!(window.window_decorations(), Decorations::Server);
        let has_buttons = !is_mac && !has_system_bar;
        let controls = window.window_controls();
        let is_maximized = window.is_maximized();

        div()
            .id("title-bar")
            .flex()
            .flex_none()
            .items_center()
            .w_full()
            .h(if self.children.is_empty() {
                Space::eights(6)
            } else {
                // 8 pixels above and below a button.
                Space::eights(7)
            })
            .border_b(theme.border_width)
            .border_color(theme.border)
            .bg(theme.surface)
            .text_color(theme.text)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .font_family(theme.font_family.clone())
            .window_control_area(WindowControlArea::Drag)
            // Windows does these two by itself.
            .when(!cfg!(target_os = "windows"), |bar| {
                bar.on_mouse_down(MouseButton::Left, |event, window, _| {
                    if event.click_count == 1 {
                        window.start_window_move();
                    } else if cfg!(target_os = "macos") {
                        window.titlebar_double_click();
                    } else {
                        window.zoom_window();
                    }
                })
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(Space::S16)
                    .pl(if is_mac && !window.is_fullscreen() {
                        MAC_BUTTONS_WIDTH
                    } else {
                        Space::S16.px()
                    })
                    .pr(Space::S8)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title),
                    )
                    .when(!self.children.is_empty(), |bar| {
                        // Clicks on the content must not drag the window.
                        bar.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(Space::S8)
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .children(self.children),
                        )
                    }),
            )
            .when(has_buttons, |bar| {
                bar.when(controls.minimize && window.is_minimizable(), |bar| {
                    bar.child(window_button(WindowControlArea::Min, false, theme))
                })
                .when(controls.maximize, |bar| {
                    bar.child(window_button(WindowControlArea::Max, is_maximized, theme))
                })
                .child(window_button(WindowControlArea::Close, false, theme))
            })
    }
}

/// These have square corners, because they touch the edge of the window. The
/// keyboard doesn't stop at them, because the system has its own keys for them.
fn window_button(
    area: WindowControlArea,
    is_maximized: bool,
    theme: &Theme,
) -> impl IntoElement + use<> {
    let (id, label) = match area {
        WindowControlArea::Min => ("minimize", "Minimize"),
        WindowControlArea::Max if is_maximized => ("maximize", "Restore"),
        WindowControlArea::Max => ("maximize", "Maximize"),
        WindowControlArea::Close | WindowControlArea::Drag => ("close", "Close"),
    };
    let is_close = id == "close";
    let (hover, hover_text) = if is_close {
        (theme.danger.bottom, theme.danger.text)
    } else {
        (theme.hover, theme.text)
    };
    let pressed = if is_close {
        theme.danger.pressed
    } else {
        theme.border
    };
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(Space::eights(6))
        .h_full()
        .hover(move |style| style.bg(hover).text_color(hover_text))
        .active(move |style| style.bg(pressed))
        .occlude()
        .window_control_area(area)
        // Windows does this by itself, but only if nothing here handles the press.
        .when(!cfg!(target_os = "windows"), |button| {
            button
                // The press must not drag the window.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, _| match id {
                    "minimize" => window.minimize_window(),
                    "maximize" => window.zoom_window(),
                    _ => window.remove_window(),
                })
        })
        .child(match id {
            "minimize" => Icon::Minus.into_any_element(),
            "maximize" => div()
                .size(px(if is_maximized { 10. } else { 12. }))
                .border(px(2.))
                .border_color(theme.text)
                .into_any_element(),
            _ => Icon::Close.into_any_element(),
        })
}
