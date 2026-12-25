use std::rc::Rc;

use gpui::{
    App, Context, Entity, Focusable, KeyDownEvent, Pixels, Role, SharedString, Subscription,
    Window, div, prelude::*,
};

use crate::{
    Container, Icon, Space, TextField, TextFieldEvent, Theme,
    inputs::text_field::Embedding,
    internal::modal::{Modal, Placement},
    internal::popup::{self, Popup, PopupItem, PopupState, Width},
    internal::search::search,
    nested,
};

const WIDTH: Pixels = Space::eights(70).px();
const MAX_HEIGHT: Pixels = Space::eights(48).px();

type RunHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Something that a [`CommandPalette`] can do.
#[derive(Clone)]
pub struct Command {
    item: PopupItem,
    run: RunHandler,
}

impl Command {
    /// `label` starts with a verb, such as "Open settings".
    pub fn new(
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            item: label.into().into(),
            run: Rc::new(run),
        }
    }

    /// Displays an icon next to the command label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.item.icon = Some(icon);
        self
    }

    /// Shows the keys that do the same. It doesn't make them work, so bind
    /// them yourself.
    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.item.detail = Some(keys.into());
        self
    }
}

/// Everything an application can do, in a list that people search by typing.
///
/// Draw the entity at the root of the window, and call [`CommandPalette::open`]
/// from a button and a key binding. Ctrl+K is common.
///
/// ```ignore
/// let palette = cx.new(|cx| CommandPalette::new(commands, window, cx));
/// // Later:
/// palette.update(cx, |palette, cx| palette.open(cx));
/// ```
pub struct CommandPalette {
    commands: Vec<Command>,
    field: Entity<TextField>,
    /// The commands in the list, by their index in `commands`.
    matches: Vec<usize>,
    popup: Entity<PopupState>,
    _subscriptions: [Subscription; 2],
}

impl CommandPalette {
    /// Creates a command palette populated with `commands`.
    pub fn new(
        commands: impl IntoIterator<Item = Command>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            TextField::new("Search commands", window, cx)
                .with_placeholder("What do you want to do?")
                .embedded(Embedding {
                    role: Some(Role::EditableComboBox),
                    icon: Some(Icon::Search),
                    is_expanded: Some(true),
                    is_bare: true,
                    ..Embedding::default()
                })
        });
        let popup = cx.new(|_| PopupState::default());
        let subscriptions = [
            cx.subscribe(&field, |this, _, _: &TextFieldEvent, cx| this.search(cx)),
            cx.observe(&popup, |_, _, cx| cx.notify()),
        ];
        Self {
            commands: commands.into_iter().collect(),
            field,
            matches: Vec::new(),
            popup,
            _subscriptions: subscriptions,
        }
    }

    /// Replaces the commands, for example when another page has others.
    pub fn set_commands(
        &mut self,
        commands: impl IntoIterator<Item = Command>,
        cx: &mut Context<Self>,
    ) {
        self.commands = commands.into_iter().collect();
        self.search(cx);
    }

    /// Opens the command palette and clears the search field.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_text("", cx));
        self.popup.update(cx, |popup, _| popup.is_open = true);
        self.search(cx);
    }

    /// Closes the command palette.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        popup::close(&self.popup, cx);
    }

    /// Returns whether the command palette is currently open.
    pub fn is_open(&self, cx: &App) -> bool {
        self.popup.read(cx).is_open
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        let query = self.field.read(cx).text();
        let labels = self.commands.iter().map(|command| &*command.item.label);
        self.matches = search(query, labels);
        self.popup.update(cx, |popup, cx| {
            popup.highlight(0);
            cx.notify();
        });
    }

    fn run(&mut self, match_index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&index) = self.matches.get(match_index) else {
            return;
        };
        self.close(cx);
        let run = self.commands[index].run.clone();
        // The command may use this palette, which is busy now.
        window.defer(cx, move |window, cx| run(window, cx));
    }

    fn items(&self) -> Vec<PopupItem> {
        self.matches
            .iter()
            .map(|index| self.commands[*index].item.clone())
            .collect()
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if event.keystroke.modifiers.modified() || !matches!(key, "up" | "down" | "enter") {
            return;
        }
        cx.stop_propagation();
        let highlighted = self.popup.read(cx).highlighted;
        if key == "enter" {
            self.run(highlighted, window, cx);
        } else if let Some(next) = popup::item_for_key(key, highlighted, &self.items()) {
            self.popup.update(cx, |popup, cx| {
                popup.highlight(next);
                cx.notify();
            });
        }
    }
}

impl Render for CommandPalette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.is_open(cx) {
            return div().into_any_element();
        }
        let theme = Theme::get(cx);
        let container = Container {
            radius: theme.radius.card,
            padding: Space::S8.inside(theme.border_width),
            border_width: theme.border_width,
        };
        let items = self.items();
        let has_scrollbar = theme.min_target * items.len() as f32 > MAX_HEIGHT;
        let query = self.field.read(cx).text().clone();
        let this = cx.entity();
        let list = Popup {
            state: self.popup.clone(),
            items,
            selected: None,
            width: Width::Content,
            role: Role::ListBox,
            item_role: Role::ListBoxOption,
            empty: format!("Nothing matches “{query}”").into(),
            choose: Rc::new({
                let this = this.clone();
                move |index, window, cx| this.update(cx, |this, cx| this.run(index, window, cx))
            }),
        }
        .list(container, has_scrollbar, cx);
        let panel = div()
            .flex()
            .flex_col()
            .rounded(container.radius)
            .border(container.border_width)
            .border_color(theme.border)
            .bg(theme.surface)
            .shadow(theme.card_shadows())
            .on_key_down(cx.listener(Self::key_down))
            .child(div().p(container.padding).child(self.field.clone()))
            .child(
                div()
                    .id("commands")
                    .role(Role::ListBox)
                    .aria_label("Commands")
                    .flex()
                    .flex_col()
                    .max_h(MAX_HEIGHT)
                    .pb(container.padding)
                    .child(list),
            );
        Modal {
            id: ("command-palette", cx.entity_id()).into(),
            label: "Commands".into(),
            role: Role::Dialog,
            placement: Placement::Top(WIDTH),
            on_close: Rc::new(move |_, cx| this.update(cx, CommandPalette::close)),
            first_focus: Some(self.field.focus_handle(cx)),
            content: nested(container, panel).into_any_element(),
        }
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::TestAppContext;

    use super::*;
    use crate::testing::open;

    #[gpui::test]
    fn runs_the_command_that_was_searched_for(cx: &mut TestAppContext) {
        let log = Rc::new(RefCell::new(Vec::new()));
        let commands = ["New file", "Open file", "Open settings"].map(|name| {
            let log = log.clone();
            Command::new(name, move |_, _| log.borrow_mut().push(name))
        });
        let (palette, cx) = open(cx, |window, cx| CommandPalette::new(commands, window, cx));
        for (search, keys) in [
            ("open", "down enter"),
            // The last search is gone.
            ("", "enter"),
            ("nothing", "enter escape"),
        ] {
            palette.update(cx, super::CommandPalette::open);
            cx.run_until_parked();
            cx.simulate_input(search);
            cx.simulate_keystrokes(keys);
            assert!(!palette.read_with(cx, super::CommandPalette::is_open));
        }
        assert_eq!(*log.borrow(), ["Open settings", "New file"]);
    }
}
