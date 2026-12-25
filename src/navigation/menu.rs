use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, Entity, FocusHandle, KeyDownEvent, MouseButton,
    MouseDownEvent, Pixels, Role, SharedString, Window, div, prelude::*,
};

use crate::{
    Button, ButtonVariant, Icon,
    internal::focus::{Dismiss, control_focus},
    internal::popup::{self, Popup, PopupItem, PopupState, Width},
};

/// Opens the list below these bounds.
type OpenHandler = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>;

type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// An action in a [`Menu`] or [`ContextMenu`].
#[derive(Clone)]
pub struct MenuItem {
    item: PopupItem,
    on_click: Option<ClickHandler>,
}

impl MenuItem {
    /// Creates a menu entry with the given `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            item: label.into().into(),
            on_click: None,
        }
    }

    /// Displays a leading icon beside the item label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.item.icon = Some(icon);
        self
    }

    /// Shows a keyboard shortcut. The application has to handle it by itself.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.item.detail = Some(shortcut.into());
        self
    }

    /// For an action that destroys something.
    pub fn danger(mut self) -> Self {
        self.item.is_danger = true;
        self
    }

    /// Disables the item so it cannot be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.item.is_disabled = disabled;
        self
    }

    /// Draws a line above the item, to set it apart from those before it.
    pub fn starts_group(mut self) -> Self {
        self.item.starts_group = true;
        self
    }

    /// Runs `handler` when the item is activated.
    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// What a menu needs while it is open.
#[derive(Clone)]
struct OpenMenu {
    state: Entity<PopupState>,
    items: Rc<[MenuItem]>,
    /// Gets the focus back when the menu closes.
    return_focus: Option<FocusHandle>,
}

impl OpenMenu {
    fn popup_items(&self) -> Vec<PopupItem> {
        self.items.iter().map(|item| item.item.clone()).collect()
    }

    fn close(&self, window: &mut Window, cx: &mut App) {
        popup::close(&self.state, cx);
        if let Some(focus) = &self.return_focus {
            focus.focus(window, cx);
        }
    }

    fn choose(&self, index: usize, window: &mut Window, cx: &mut App) {
        let Some(item) = self.items.get(index).filter(|item| !item.item.is_disabled) else {
            return;
        };
        // The action may move the focus, so the menu gives it back before.
        self.close(window, cx);
        if let Some(on_click) = &item.on_click {
            on_click(window, cx);
        }
    }

    /// Whether the key was for the menu.
    fn key_down(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        if event.keystroke.modifiers.modified() {
            return false;
        }
        let key = event.keystroke.key.as_str();
        let highlighted = self.state.read(cx).highlighted;
        if let "enter" | "space" = key {
            self.choose(highlighted, window, cx);
            return true;
        }
        let items = self.popup_items();
        let typed = event.keystroke.key_char.as_deref().unwrap_or(key);
        let next = popup::item_for_key(key, highlighted, &items)
            .or_else(|| popup::item_for_letter(typed, highlighted, &items));
        let Some(next) = next else {
            return false;
        };
        self.state.update(cx, |state, cx| {
            state.highlight(next);
            cx.notify();
        });
        true
    }

    fn popup(&self, window: &Window, cx: &App) -> impl IntoElement + use<> {
        let menu = self.clone();
        Popup {
            state: self.state.clone(),
            items: self.popup_items(),
            selected: None,
            width: Width::Content,
            role: Role::Menu,
            item_role: Role::MenuItem,
            empty: "No actions".into(),
            choose: Rc::new(move |index, window, cx| menu.choose(index, window, cx)),
        }
        .render(window, cx)
    }
}

fn first_usable(items: &[MenuItem]) -> usize {
    items
        .iter()
        .position(|item| !item.item.is_disabled)
        .unwrap_or(0)
}

/// A button that opens a list of actions.
///
/// With the keyboard, Enter, Space and the Down key open it. In the menu, the
/// arrow keys, Home and End move, a letter jumps to the next action that
/// starts with it, Enter and Space choose, and Escape closes.
#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    button: Button,
    items: Vec<MenuItem>,
}

impl Menu {
    /// Creates a dropdown menu triggered by a button labeled `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            button: Button::new("button", label),
            id,
            items: Vec::new(),
        }
    }

    /// Sets the visual style of the trigger button.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.button = self.button.variant(variant);
        self
    }

    /// Shows only an icon on the button, such as [`Icon::More`]. The label is
    /// then a tooltip.
    pub fn icon_only(mut self, icon: Icon) -> Self {
        self.button = self.button.icon(icon).icon_only();
        self
    }

    /// Appends an entry to the menu.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.items.push(item);
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| PopupState::default());
        if state.read(cx).is_open && !focus.is_focused(window) {
            state.update(cx, |state, _| state.is_open = false);
        }
        let is_open = state.read(cx).is_open;
        let menu = OpenMenu {
            state: state.clone(),
            items: self.items.into(),
            return_focus: Some(focus.clone()),
        };
        let open = {
            let menu = menu.clone();
            move |cx: &mut App| {
                menu.state.update(cx, |state, cx| {
                    state.open(first_usable(&menu.items));
                    cx.notify();
                });
            }
        };
        let open_on_key = open.clone();
        let key_menu = menu.clone();
        let click_menu = menu.clone();
        let escape_menu = menu.clone();
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .when(is_open, |element| element.key_context(popup::KEY_CONTEXT))
            .on_action(move |_: &Dismiss, window, cx| escape_menu.close(window, cx))
            .capture_key_down(move |event, window, cx| {
                // Before the button, for which Enter and Space are clicks.
                let is_used = if is_open {
                    key_menu.key_down(event, window, cx)
                } else if event.keystroke.key == "down" && !event.keystroke.modifiers.modified() {
                    open_on_key(cx);
                    true
                } else {
                    false
                };
                if is_used {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
            .child(
                self.button
                    .opens_panel(is_open, &focus)
                    .on_click(move |_, window, cx| {
                        if is_open {
                            click_menu.close(window, cx);
                        } else {
                            click_menu
                                .return_focus
                                .iter()
                                .for_each(|focus| focus.focus(window, cx));
                            open(cx);
                        }
                    }),
            )
            .child(popup::track_anchor(&state))
            .when(is_open, |element| element.child(menu.popup(window, cx)))
    }
}

/// Actions for whatever is inside it, which open with a right click.
///
/// Shift+F10 and the menu key open it when something inside has the focus.
/// People can't see that it is there, so offer the same actions elsewhere too.
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    items: Vec<MenuItem>,
    children: Vec<AnyElement>,
}

#[derive(Default)]
struct ContextMenuState {
    previous_focus: Option<FocusHandle>,
    area: Bounds<Pixels>,
}

impl ContextMenu {
    /// Creates a right-click context menu wrapper identified by `id`.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Appends an entry to the context menu.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.items.push(item);
        self
    }
}

impl ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| PopupState::default());
        let context =
            window.use_keyed_state(self.id.clone(), cx, |_, _| ContextMenuState::default());
        let is_open = state.read(cx).is_open;
        let menu = OpenMenu {
            state: state.clone(),
            items: self.items.into(),
            return_focus: context.read(cx).previous_focus.clone(),
        };
        let open: OpenHandler = {
            let menu = menu.clone();
            let focus = focus.clone();
            let context = context.clone();
            Rc::new(move |anchor, window: &mut Window, cx: &mut App| {
                let previous_focus = window.focused(cx).filter(|focused| *focused != focus);
                context.update(cx, |context, _| {
                    context.previous_focus = previous_focus;
                });
                menu.state.update(cx, |state, cx| {
                    state.open(first_usable(&menu.items));
                    state.anchor = anchor;
                    cx.notify();
                });
                focus.focus(window, cx);
            })
        };
        let open_on_key = open.clone();
        let key_menu = menu.clone();
        let escape_menu = menu.clone();
        let key_context = context.clone();

        div()
            .id(self.id)
            .relative()
            .on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    let at_mouse = Bounds {
                        origin: event.position,
                        ..Bounds::default()
                    };
                    open(at_mouse, window, cx);
                },
            )
            .on_key_down(move |event, window, cx| {
                let keystroke = &event.keystroke;
                let is_menu_key =
                    keystroke.key == "menu" || keystroke.key == "f10" && keystroke.modifiers.shift;
                if !is_open && is_menu_key {
                    cx.stop_propagation();
                    let area = key_context.read(cx).area;
                    open_on_key(area, window, cx);
                }
            })
            .children(self.children)
            .child(crate::internal::focus::overlay(move |bounds, _, cx| {
                context.update(cx, |context, _| context.area = bounds);
            }))
            .when(is_open, |element| {
                element.child(
                    div()
                        .track_focus(&focus)
                        .key_context(popup::KEY_CONTEXT)
                        .on_action(move |_: &Dismiss, window, cx| escape_menu.close(window, cx))
                        .on_key_down(move |event, window, cx| {
                            if key_menu.key_down(event, window, cx) {
                                cx.stop_propagation();
                            }
                        })
                        .child(menu.popup(window, cx)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};

    use super::*;
    use crate::testing::{TestView, click, press, show, state};

    /// What was chosen, in order.
    type Log = Vec<&'static str>;

    fn open(cx: &mut TestAppContext) -> (Entity<TestView<Log>>, &mut VisualTestContext) {
        show(cx, Log::new(), |_, cx| {
            let item = |label: &'static str| {
                let view = cx.entity();
                MenuItem::new(label).on_click(move |_, cx| {
                    view.update(cx, |view, _| view.state.push(label));
                })
            };
            let inside = Button::new("inside", "Inside")
                .on_click(cx.listener(|view, _, _, _| view.state.push("Inside")));
            div()
                .flex()
                .items_start()
                .child(
                    Menu::new("menu", "Actions")
                        .item(item("Copy").disabled(true))
                        .item(item("Rename"))
                        .item(item("Delete").starts_group().danger()),
                )
                .child(
                    ContextMenu::new("context")
                        .item(item("Open"))
                        .item(item("Close"))
                        .child(inside),
                )
        })
    }

    #[gpui::test]
    fn keyboard_opens_moves_and_chooses(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        press(cx, "tab enter enter");
        assert_eq!(state(&view, cx), ["Rename"]);
        // The focus is still on the button, and the menu is closed.
        press(cx, "down d space enter escape tab");
        assert_eq!(state(&view, cx), ["Rename", "Delete"]);
    }

    #[gpui::test]
    fn mouse_chooses(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        click(cx, 20., 20.);
        // A disabled item does nothing.
        click(cx, 40., 40. + 16. + 20.);
        click(cx, 40., 40. + 16. + 60.);
        assert_eq!(state(&view, cx), ["Rename"]);
    }

    #[gpui::test]
    fn right_click_opens_a_context_menu(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("tab tab");
        let inside = point(px(160.), px(20.));
        cx.simulate_mouse_down(inside, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(inside, MouseButton::Right, Modifiers::none());
        press(cx, "down enter");
        assert_eq!(state(&view, cx), ["Close"]);
        // The focus went back to the button.
        press(cx, "enter shift-f10 enter");
        assert_eq!(state(&view, cx), ["Close", "Inside", "Open"]);
    }
}
