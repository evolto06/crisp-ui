use std::rc::Rc;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton, Role,
    SharedString, Subscription, Window, div, prelude::*,
};

use crate::{
    Icon, TextField, TextFieldEvent, Theme,
    inputs::text_field::Embedding,
    internal::focus::Dismiss,
    internal::popup::{self, Popup, PopupItem, PopupState, Width},
    internal::search::search,
};

/// Events emitted by [`Combobox`].
pub enum ComboboxEvent {
    /// The user chose an option. Read it with [`Combobox::selected`].
    Changed,
}

/// A dropdown with a search field, for lists that are too long to scroll
/// through.
///
/// Typing narrows the list down to the options that contain the text. The
/// arrow keys move, Enter chooses, and Escape goes back to the chosen option.
///
/// It keeps its own text, so create it once and store the entity:
///
/// ```ignore
/// let person = cx.new(|cx| Combobox::new("Person", names, None, window, cx));
/// cx.subscribe(&person, |this, person, _: &ComboboxEvent, cx| { /* ... */ });
/// ```
pub struct Combobox {
    field: Entity<TextField>,
    options: Vec<SharedString>,
    selected: Option<usize>,
    /// The options in the list, by their index in `options`.
    matches: Vec<usize>,
    popup: Entity<PopupState>,
    _subscriptions: [Subscription; 4],
}

impl EventEmitter<ComboboxEvent> for Combobox {}

impl Focusable for Combobox {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Combobox {
    /// Creates a searchable dropdown labeled `label` with `options` and an optional `selected` index.
    pub fn new(
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
        let text = selected
            .and_then(|index| options.get(index).cloned())
            .unwrap_or_default();
        let field = cx.new(|cx| {
            TextField::new(label, window, cx)
                .with_text(text)
                .with_placeholder("Type to search")
                .embedded(Embedding {
                    role: Some(Role::EditableComboBox),
                    icon: Some(Icon::ChevronDown),
                    is_expanded: Some(false),
                    is_bare: true,
                    ..Embedding::default()
                })
        });
        let popup = cx.new(|_| PopupState::default());
        let focus = field.focus_handle(cx);
        let subscriptions = [
            cx.subscribe(&field, |this, _, _: &TextFieldEvent, cx| this.search(cx)),
            cx.observe(&popup, |this, popup, cx| {
                let is_open = popup.read(cx).is_open;
                this.field.update(cx, |field, cx| {
                    field.embedding_mut().is_expanded = Some(is_open);
                    cx.notify();
                });
                cx.notify();
            }),
            cx.on_focus(&focus, window, |_, _, cx| cx.notify()),
            cx.on_blur(&focus, window, |this, _, cx| this.reset(cx)),
        ];
        Self {
            matches: (0..options.len()).collect(),
            field,
            options,
            selected,
            popup,
            _subscriptions: subscriptions,
        }
    }

    /// An example, shown while the field is empty. Without it, that is "Type to
    /// search".
    pub fn with_placeholder(self, text: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        self.field
            .update(cx, |field, _| field.set_placeholder(text.into()));
        self
    }

    /// The index of the chosen option.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Doesn't emit an event.
    pub fn set_selected(&mut self, selected: Option<usize>, cx: &mut Context<Self>) {
        self.selected = selected;
        self.reset(cx);
    }

    /// Lists every option.
    fn open(&mut self, cx: &mut Context<Self>) {
        self.matches = (0..self.options.len()).collect();
        let highlighted = self.selected.unwrap_or(0);
        self.popup.update(cx, |popup, cx| {
            popup.open(highlighted);
            cx.notify();
        });
    }

    /// Closes the list and shows the chosen option again.
    fn reset(&mut self, cx: &mut Context<Self>) {
        let text = self
            .selected
            .and_then(|index| self.options.get(index).cloned())
            .unwrap_or_default();
        self.field.update(cx, |field, cx| field.set_text(text, cx));
        popup::close(&self.popup, cx);
        cx.notify();
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        let query = self.field.read(cx).text();
        self.matches = search(query, self.options.iter().map(std::convert::AsRef::as_ref));
        self.popup.update(cx, |popup, cx| {
            popup.open(0);
            cx.notify();
        });
        cx.notify();
    }

    fn choose(&mut self, match_index: usize, cx: &mut Context<Self>) {
        let Some(&index) = self.matches.get(match_index) else {
            return;
        };
        let has_changed = self.selected != Some(index);
        self.set_selected(Some(index), cx);
        if has_changed {
            cx.emit(ComboboxEvent::Changed);
        }
    }

    fn items(&self) -> Vec<PopupItem> {
        self.matches
            .iter()
            .map(|index| self.options[*index].clone().into())
            .collect()
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if event.keystroke.modifiers.modified() || !matches!(key, "up" | "down" | "enter") {
            return;
        }
        let PopupState {
            is_open,
            highlighted,
            ..
        } = *self.popup.read(cx);
        cx.stop_propagation();
        match (is_open, key) {
            (false, _) => self.open(cx),
            (true, "enter") => {
                self.choose(highlighted, cx);
                self.field
                    .update(cx, |field, cx| field.select_text(window, cx));
            }
            (true, _) => {
                if let Some(next) = popup::item_for_key(key, highlighted, &self.items()) {
                    self.popup.update(cx, |popup, cx| {
                        popup.highlight(next);
                        cx.notify();
                    });
                }
            }
        }
    }
}

impl Render for Combobox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = self.popup.read(cx).is_open;
        let list = is_open.then(|| {
            let this = cx.entity();
            let query = self.field.read(cx).text().clone();
            Popup {
                state: self.popup.clone(),
                items: self.items(),
                selected: self
                    .matches
                    .iter()
                    .position(|index| Some(*index) == self.selected),
                width: Width::Anchor,
                role: Role::ListBox,
                item_role: Role::ListBoxOption,
                empty: format!("Nothing matches “{query}”").into(),
                choose: Rc::new(move |index, _, cx| {
                    this.update(cx, |this, cx| this.choose(index, cx));
                }),
            }
            .render(window, cx)
        });
        let input = div()
            .id("combobox")
            .relative()
            .when(is_open, |input| input.key_context(popup::KEY_CONTEXT))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| {
                this.reset(cx);
                this.field
                    .update(cx, |field, cx| field.select_text(window, cx));
            }))
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if !this.popup.read(cx).is_open {
                        this.open(cx);
                        // Typing then replaces the chosen option.
                        this.field
                            .update(cx, |field, cx| field.select_text(window, cx));
                    }
                }),
            )
            .child(self.field.clone())
            .child(popup::track_anchor(&self.popup))
            .children(list);
        self.field.read(cx).frame(input, Theme::get(cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::testing::{self, click, focus};

    fn open(cx: &mut TestAppContext) -> (Entity<Combobox>, &mut VisualTestContext) {
        let options = ["Andrea Pendleton", "Penelope", "Gilbert", "Pen"];
        let (combobox, cx) = testing::open(cx, |window, cx| {
            Combobox::new("Person", options, Some(2), window, cx)
        });
        focus(&combobox, cx);
        (combobox, cx)
    }

    #[gpui::test]
    fn typing_searches_and_enter_chooses(cx: &mut TestAppContext) {
        let (combobox, cx) = open(cx);
        let read = |cx: &mut VisualTestContext| {
            combobox.read_with(cx, |this, cx| {
                (this.field.read(cx).text().to_string(), this.selected)
            })
        };
        let matches =
            |cx: &mut VisualTestContext| combobox.read_with(cx, |this, _| this.matches.clone());
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("pen");
        // Options that start with the text come first.
        assert_eq!(matches(cx), [1, 3, 0]);
        cx.simulate_keystrokes("down enter");
        assert_eq!(read(cx), ("Pen".into(), Some(3)));

        cx.simulate_input("zzz");
        assert_eq!(matches(cx), [] as [usize; 0]);
        cx.simulate_keystrokes("enter escape");
        assert_eq!(read(cx), ("Pen".into(), Some(3)));
    }

    #[gpui::test]
    fn a_click_opens_every_option(cx: &mut TestAppContext) {
        let (combobox, cx) = open(cx);
        let field = 24. + 8. + 20.;
        click(cx, 100., field);
        assert_eq!(combobox.read_with(cx, |this, _| this.matches.len()), 4);
        click(cx, 100., field + 20. + 8. + 8. + 40. * 1.5);
        assert_eq!(combobox.read_with(cx, |this, _| this.selected), Some(1));
        assert!(!combobox.read_with(cx, |this, cx| this.popup.read(cx).is_open));
    }
}
