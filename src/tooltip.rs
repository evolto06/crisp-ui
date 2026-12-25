use gpui::{
    Anchor, AnyView, App, Context, Pixels, Render, SharedString, Window, anchored, deferred, div,
    point, prelude::*, px,
};

use crate::{Space, Theme, modal::open_modals, nested::modal_depth};

const MARGIN: Pixels = Space::S8.px();

struct Tooltip {
    text: SharedString,
    /// How many modals its control is inside of.
    modal_depth: usize,
}

impl Render for Tooltip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI keeps a tooltip while the mouse is where the control is, even
        // when a modal has covered the control.
        let is_covered = open_modals(window, cx) > self.modal_depth;
        div().when(!is_covered, |tooltip| {
            tooltip.child(bubble(self.text.clone(), cx))
        })
    }
}

/// The tooltip that GPUI shows while the mouse rests on a control. Call it while
/// the control is rendered.
pub(crate) fn on_hover(
    text: SharedString,
    cx: &App,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let modal_depth = modal_depth(cx);
    move |_, cx| {
        cx.new(|_| Tooltip {
            text: text.clone(),
            modal_depth,
        })
        .into()
    }
}

/// The same tooltip below a control that has the keyboard focus. Without it,
/// people who don't use a mouse could never read the text.
pub(crate) fn on_focus(text: SharedString, cx: &App) -> impl IntoElement + use<> {
    div().absolute().left_0().bottom_0().child(
        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .offset(point(px(0.), MARGIN))
                .snap_to_window_with_margin(MARGIN)
                .child(bubble(text, cx)),
        )
        .with_priority(20),
    )
}

fn bubble(text: SharedString, cx: &App) -> impl IntoElement + use<> {
    let theme = Theme::get(cx);
    div()
        .max_w(px(280.))
        .px(Space::S8)
        .py(Space::S4)
        .rounded(theme.radius.chip)
        // The page's colors swapped, so that it stands out from everything.
        .bg(theme.text)
        .text_color(theme.background)
        .text_size(theme.small.size)
        .line_height(theme.small.line_height)
        .font_family(theme.font_family.clone())
        .shadow(theme.card_shadows())
        .debug_selector({
            let text = text.clone();
            move || format!("tooltip {text}")
        })
        .child(text)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::{Button, Dialog};

    struct TestView {
        is_open: bool,
    }

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let set_open = |is_open| {
                cx.processor(move |this: &mut Self, _: (), _, cx| {
                    this.is_open = is_open;
                    cx.notify();
                })
            };
            let (open, close) = (set_open(true), set_open(false));
            div()
                .size_full()
                .child(
                    Button::new("open", "Open")
                        .tooltip("outside")
                        .on_click(move |_, window, cx| open((), window, cx)),
                )
                .when(self.is_open, |view| {
                    view.child(
                        Dialog::new("dialog", "Sure?", move |window, cx| close((), window, cx))
                            .action(
                                div()
                                    .debug_selector(|| "action".into())
                                    .child(Button::new("yes", "Yes").tooltip("inside")),
                            ),
                    )
                })
        }
    }

    fn hover(position: gpui::Point<Pixels>, cx: &mut VisualTestContext) {
        cx.simulate_mouse_move(position, None, Modifiers::none());
    }

    fn wait(cx: &mut VisualTestContext) {
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_dialog_hides_only_the_tooltips_below_it(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView { is_open: false }
        });
        let button = point(px(20.), px(20.));
        hover(button, cx);
        wait(cx);
        assert!(cx.debug_bounds("tooltip outside").is_some());

        // Both for a tooltip that shows already, and for one that is due.
        for is_due in [false, true] {
            if is_due {
                hover(point(px(700.), px(500.)), cx);
                wait(cx);
                hover(button, cx);
            }
            cx.simulate_click(button, Modifiers::none());
            wait(cx);
            let action = cx.debug_bounds("action").expect("the dialog is open");
            assert!(cx.debug_bounds("tooltip outside").is_none());

            hover(action.center(), cx);
            wait(cx);
            assert!(cx.debug_bounds("tooltip inside").is_some());
            cx.simulate_keystrokes("escape");
            wait(cx);
            assert!(cx.debug_bounds("action").is_none());
        }

        // The next tooltip shows again.
        hover(button, cx);
        wait(cx);
        assert!(cx.debug_bounds("tooltip outside").is_some());
    }
}
