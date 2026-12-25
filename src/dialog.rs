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
