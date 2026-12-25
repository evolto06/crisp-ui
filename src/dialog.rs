use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FocusHandle, FontWeight, Pixels, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::{
    Breakpoint, Container, Edge, ScrollArea, Space, Theme,
    corners::{rounded_except, surface_border},
    modal::{CloseHandler, Modal, Placement},
    nested,
};

/// A panel above the rest of the window, for something the user has to deal
/// with first.
///
/// It is open for as long as you draw it:
///
/// ```ignore
/// Page::new().when(self.confirming, |page| {
///     page.child(
///         Dialog::new("confirm", "Delete this file?", cx.listener(/* set confirming to false */))
///             .child("You can't undo this.")
///             .action(Button::new("cancel", "Keep file"))
///             .action(Button::new("delete", "Delete file").variant(ButtonVariant::Danger)),
///     )
/// })
/// ```
///
/// While it is open, Tab stays inside it. When it closes, the focus goes back
/// to where it was.
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    title: SharedString,
    width: Pixels,
    children: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    first_focus: Option<FocusHandle>,
    on_close: CloseHandler,
}

impl Dialog {
    /// `on_close` is called when the user presses Escape or clicks beside the
    /// dialog. It should do the same as the button that cancels.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            width: px(440.),
            children: Vec::new(),
            actions: Vec::new(),
            first_focus: None,
            on_close: Rc::new(on_close),
        }
    }

    /// What has the focus when the dialog opens, such as the
    /// [`focus_handle`](gpui::Focusable::focus_handle) of its first field.
    /// Without this, nothing in it has the focus until the user presses Tab.
    pub fn first_focus(mut self, focus: FocusHandle) -> Self {
        self.first_focus = Some(focus);
        self
    }

    /// The width in a window that has room for it. In a narrow window, the
    /// dialog is a sheet along the bottom.
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into();
        self
    }

    /// Adds a button to the row at the bottom. The main action goes last.
    pub fn action(mut self, button: impl IntoElement) -> Self {
        self.actions.push(button.into_any_element());
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let container = Container {
            radius: theme.radius.sheet,
            // The actions are this far from the bottom corners.
            padding: Space::S16.px(),
            border_width: surface_border(theme),
        };

        // A narrow window has no room beside the dialog, so it becomes a sheet
        // along the bottom.
        let is_sheet = Breakpoint::of(window) == Breakpoint::Compact;
        let touching: &[Edge] = if is_sheet { &[Edge::Bottom] } else { &[] };
        let panel = rounded_except(div(), container.radius, touching)
            .flex()
            .flex_col()
            .w_full()
            .max_h_full()
            .border(container.border_width)
            .border_color(theme.border)
            .bg(theme.surface)
            .shadow(theme.card_shadows())
            .child(
                div()
                    .flex_none()
                    .px(theme.padding.sheet)
                    .pt(theme.padding.sheet)
                    .text_size(theme.title.size)
                    .line_height(theme.title.line_height)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            )
            .child(
                ScrollArea::new("content").child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::S16)
                        .px(theme.padding.sheet)
                        .pt(Space::S16)
                        .pb(theme.padding.sheet)
                        .children(self.children),
                ),
            )
            .when(!self.actions.is_empty(), |panel| {
                panel.child(
                    div()
                        .flex()
                        .flex_none()
                        .flex_wrap()
                        .justify_end()
                        .gap(Space::S8)
                        .px(theme.padding.sheet)
                        .pt(Space::S16.inside(theme.border_width))
                        .pb(container.padding)
                        .border_t_1()
                        .border_color(theme.border)
                        .children(self.actions),
                )
            });

        Modal {
            id: self.id,
            label: self.title,
            role: Role::Dialog,
            placement: if is_sheet {
                Placement::Bottom
            } else {
                Placement::Center(self.width)
            },
            on_close: self.on_close,
            first_focus: self.first_focus,
            content: nested(container, panel).into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, FocusHandle, Focusable, Modifiers, Render, TestAppContext, VisualTestContext,
        point,
    };

    use super::*;
    use crate::Button;

    struct TestView {
        outside: FocusHandle,
        open: bool,
        confirmed: usize,
    }

    impl Focusable for TestView {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.outside.clone()
        }
    }

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let close = cx.processor(|this: &mut Self, _: (), _, cx| {
                this.open = false;
                cx.notify();
            });
            div()
                .size_full()
                .child(
                    div()
                        .id("outside")
                        .track_focus(&self.outside)
                        .child("Outside"),
                )
                .child(Button::new("other", "Other"))
                .when(self.open, |view| {
                    view.child(
                        Dialog::new("dialog", "Sure?", move |window, cx| close((), window, cx))
                            .child(div().debug_selector(|| "body".into()).child("Text"))
                            .action(Button::new("cancel", "Cancel"))
                            .action(
                                div()
                                    .debug_selector(|| "last action".into())
                                    .child(Button::new("confirm", "Confirm").on_click(
                                        cx.listener(|this, _, _, _| this.confirmed += 1),
                                    )),
                            ),
                    )
                })
        }
    }

    fn open(cx: &mut TestAppContext) -> (gpui::Entity<TestView>, &mut VisualTestContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            TestView {
                outside: cx.focus_handle().tab_stop(true),
                open: false,
                confirmed: 0,
            }
        });
        cx.update(|window, cx| view.focus_handle(cx).focus(window, cx));
        view.update(cx, |view, cx| {
            view.open = true;
            cx.notify();
        });
        cx.run_until_parked();
        (view, cx)
    }

    fn press(cx: &mut VisualTestContext, key: &'static str) {
        let keystroke = gpui::Keystroke::parse(key).unwrap();
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
    }

    #[gpui::test]
    fn tab_stays_inside(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        // Cancel, then Confirm, then around to Cancel and Confirm again.
        for expected in [0, 1, 1, 2] {
            cx.simulate_keystrokes("tab");
            press(cx, "enter");
            assert_eq!(view.read_with(cx, |view, _| view.confirmed), expected);
        }
        cx.simulate_keystrokes("shift-tab shift-tab");
        press(cx, "enter");
        assert_eq!(view.read_with(cx, |view, _| view.confirmed), 3);
    }

    #[gpui::test]
    fn escape_closes_and_restores_the_focus(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("tab escape");
        cx.run_until_parked();
        assert!(!view.read_with(cx, |view, _| view.open));
        cx.update(|window, cx| assert!(view.focus_handle(cx).is_focused(window)));
    }

    #[gpui::test]
    fn becomes_a_sheet_in_a_narrow_window(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        cx.simulate_resize(gpui::size(px(400.), px(600.)));
        let button = cx.debug_bounds("last action").unwrap();
        assert_eq!(button.bottom(), px(600. - 16.));
        assert_eq!(button.right(), px(400. - 24.));
    }

    #[gpui::test]
    fn only_a_click_beside_the_panel_closes(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let body = cx.debug_bounds("body").unwrap();
        cx.simulate_click(body.center(), Modifiers::none());
        assert!(view.read_with(cx, |view, _| view.open));
        cx.simulate_click(point(px(5.), px(5.)), Modifiers::none());
        assert!(!view.read_with(cx, |view, _| view.open));
    }

    struct FormView(gpui::Entity<crate::TextField>);

    impl Render for FormView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                Dialog::new("dialog", "New file", |_, _| ())
                    .first_focus(self.0.focus_handle(cx))
                    .child(self.0.clone()),
            )
        }
    }

    #[gpui::test]
    fn the_first_field_can_have_the_focus(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            FormView(cx.new(|cx| crate::TextField::new("Name", window, cx)))
        });
        cx.run_until_parked();
        cx.simulate_input("Plan");
        view.read_with(cx, |view, cx| assert_eq!(view.0.read(cx).text(), "Plan"));
    }
}
