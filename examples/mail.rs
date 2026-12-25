//! A mail app: its own title bar, panels that can be resized, and one panel at
//! a time in a narrow window. Run it with `cargo run --example mail`. All data
//! is made up, and nothing is sent.

// Without this, Windows opens a console next to the window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Focusable, FontWeight, KeyBinding, SharedString,
    Window, WindowBounds, WindowOptions, actions, div, prelude::*, px, size,
};
use rust_ui_library::{
    Avatar, Breakpoint, Button, ButtonVariant, Dialog, EmptyState, Icon, List, ListItem, Mode,
    Notification, Page, ScrollArea, Select, Space, SplitPanels, Tag, TextField, TextFieldEvent,
    Theme, TitleBar, Tone,
};

actions!(mail, [NewMessage]);

const FOLDERS: [&str; 3] = ["Inbox", "Archive", "Trash"];
const INBOX: usize = 0;
const ARCHIVE: usize = 1;
const TRASH: usize = 2;

struct Message {
    sender: &'static str,
    subject: &'static str,
    time: &'static str,
    text: &'static str,
    folder: usize,
    is_new: bool,
}

fn messages() -> Vec<Message> {
    let message = |sender, subject, time, folder, is_new, text| Message {
        sender,
        subject,
        time,
        text,
        folder,
        is_new,
    };
    vec![
        message(
            "Tomas Okafor",
            "Plan for the garden",
            "9:42",
            INBOX,
            true,
            "Hi,\n\nI drew a first plan for the garden behind the library. The \
             beds are on the south side, where they get the sun until the \
             evening, and the benches are below the two old trees.\n\nCan you \
             look at the path? It has to be wide enough for a wheelchair, and I \
             am not sure about the turn near the gate.\n\nTomas",
        ),
        message(
            "Ines Duarte",
            "Lunch on Thursday?",
            "9:10",
            INBOX,
            true,
            "Hello,\n\nThe new noodle place opens this week. Do you want to go \
             on Thursday at 12:30?\n\nInes",
        ),
        message(
            "City Library",
            "Two books are due soon",
            "8:00",
            INBOX,
            false,
            "Two of your books are due on Friday.\n\nYou can keep them for two \
             more weeks if nobody else is waiting for them.",
        ),
        message(
            "Yuki Tanabe",
            "Photos from the workshop",
            "Yesterday",
            INBOX,
            false,
            "Here are the photos from Saturday. The group picture turned out \
             well, even with the rain.\n\nYuki",
        ),
        message(
            "Felix Brandt",
            "Numbers for the last quarter",
            "Yesterday",
            INBOX,
            false,
            "The numbers are ready. We spent less than planned on materials, \
             and a little more on transport.\n\nLet me know if you want to go \
             through them together.\n\nFelix",
        ),
        message(
            "Noor Haddad",
            "Thank you",
            "Monday",
            ARCHIVE,
            false,
            "Thank you for your help with the move. The shelves look great in \
             the new room.\n\nNoor",
        ),
    ]
}

struct Mail {
    folder: usize,
    messages: Vec<Message>,
    open: Option<usize>,
    search: Entity<TextField>,
    draft: Option<Draft>,
}

struct Draft {
    to: Entity<TextField>,
    subject: Entity<TextField>,
    text: Entity<TextField>,
}

impl Mail {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            TextField::new("Search", window, cx).with_placeholder("Name, subject or text")
        });
        cx.subscribe(&search, |_, _, event, cx| {
            if matches!(event, TextFieldEvent::Changed) {
                cx.notify();
            }
        })
        .detach();
        // For the whole app, so that the shortcut works without a focused control.
        let this = cx.weak_entity();
        let handle = window.window_handle();
        App::on_action(cx, move |_: &NewMessage, cx| {
            let this = this.clone();
            // The window is busy with the key press until then.
            cx.defer(move |cx| {
                let written = handle.update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| {
                        if this.draft.is_none() {
                            this.write("".into(), "".into(), window, cx)
                        }
                    })
                });
                written.flatten().ok();
            });
        });
        let is_compact = Breakpoint::of(window) == Breakpoint::Compact;
        Self {
            folder: INBOX,
            messages: messages(),
            open: (!is_compact).then_some(0),
            search,
            draft: None,
        }
    }

    fn write(
        &mut self,
        to: SharedString,
        subject: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.draft = Some(Draft {
            to: cx.new(|cx| TextField::new("To", window, cx).with_text(to)),
            subject: cx.new(|cx| TextField::new("Subject", window, cx).with_text(subject)),
            text: cx.new(|cx| TextField::new("Message", window, cx).with_rows(6)),
        });
        cx.notify();
    }

    /// Moves a message, and offers to move it back.
    fn move_to(
        &mut self,
        folder: usize,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = std::mem::replace(&mut self.messages[index].folder, folder);
        self.open = None;
        cx.notify();
        let this = cx.entity();
        Notification::new(Tone::Neutral, format!("Moved to {}", FOLDERS[folder]))
            .action("Undo", move |_, cx| {
                this.update(cx, |this, cx| {
                    this.messages[index].folder = previous;
                    this.folder = previous;
                    this.open = Some(index);
                    cx.notify();
                })
            })
            .show(window, cx);
    }

    fn list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let search = self.search.read(cx).text().to_lowercase();
        let found: Vec<_> = self
            .messages
            .iter()
            .enumerate()
            .filter(|(_, message)| {
                message.folder == self.folder
                    && [message.sender, message.subject, message.text]
                        .iter()
                        .any(|text| text.to_lowercase().contains(&search))
            })
            .map(|(index, message)| {
                let this = cx.entity();
                let item = ListItem::new(message.sender)
                    .description(message.subject)
                    .leading(Avatar::new(message.sender))
                    .selected(self.open == Some(index))
                    .on_click(move |_, cx| {
                        this.update(cx, |this, cx| {
                            this.open = Some(index);
                            this.messages[index].is_new = false;
                            cx.notify();
                        })
                    });
                if message.is_new {
                    item.trailing(Tag::new("New").tone(Tone::Accent))
                } else {
                    item.trailing(
                        div()
                            .text_size(Theme::get(cx).small.size)
                            .text_color(Theme::get(cx).text_muted)
                            .child(message.time),
                    )
                }
            })
            .collect();
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.surface)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .flex_col()
                    .gap(Space::S16)
                    .p(Space::S16)
                    .child(
                        Select::new("folder", "Folder", FOLDERS, self.folder).on_change(
                            cx.processor(|this: &mut Self, folder, _, cx| {
                                this.folder = folder;
                                this.open = None;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(self.search.clone()),
            )
            .child(if found.is_empty() {
                EmptyState::new("Nothing here")
                    .icon(Icon::Inbox)
                    .description(if search.is_empty() {
                        "Messages that you move here show up in this list."
                    } else {
                        "No message in this folder matches your search."
                    })
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        ScrollArea::new("messages").child(
                            div()
                                .px(Space::S8)
                                .pb(Space::S16)
                                .child(List::new("list", "Messages").items(found)),
                        ),
                    )
                    .into_any_element()
            })
    }

    fn message(&self, is_compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(index) = self.open else {
            return div()
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(
                    EmptyState::new("No message is open")
                        .icon(Icon::Mail)
                        .description("Choose one in the list to read it."),
                )
                .into_any_element();
        };
        let message = &self.messages[index];
        let theme = Theme::get(cx);
        let tool = |id: &'static str, label: &'static str, icon| {
            Button::new(id, label)
                .icon(icon)
                .icon_only()
                .variant(ButtonVariant::Ghost)
        };
        let move_button = |id, label, icon, folder| {
            tool(id, label, icon)
                .disabled(message.folder == folder)
                .on_click(
                    cx.listener(move |this, _, window, cx| this.move_to(folder, index, window, cx)),
                )
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(Space::S8)
                    .p(Space::S8)
                    .border_b(theme.border_width)
                    .border_color(theme.border)
                    .when(is_compact, |bar| {
                        bar.child(tool("back", "Back to the list", Icon::ArrowLeft).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.open = None;
                                cx.notify();
                            }),
                        ))
                    })
                    .child(tool("reply", "Reply", Icon::Send).on_click(cx.listener(
                        move |this, _, window, cx| {
                            let message = &this.messages[index];
                            let subject = format!("Re: {}", message.subject).into();
                            this.write(message.sender.into(), subject, window, cx)
                        },
                    )))
                    .child(move_button("archive", "Archive", Icon::Archive, ARCHIVE))
                    .child(move_button("trash", "Move to Trash", Icon::Trash, TRASH)),
            )
            .child(
                div().flex_1().min_h_0().child(
                    // The id makes another message start at its top.
                    ScrollArea::new(("message", index)).child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(Space::S24)
                            .max_w(px(680.))
                            .p(Space::S24)
                            .child(
                                div()
                                    .text_size(theme.title.size)
                                    .line_height(theme.title.line_height)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(message.subject),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(Space::S16)
                                    .child(Avatar::new(message.sender))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(message.sender),
                                    )
                                    .child(div().text_color(theme.text_muted).child(message.time)),
                            )
                            .child(message.text),
                    ),
                ),
            )
            .into_any_element()
    }

    fn draft_dialog(&self, draft: &Draft, cx: &mut Context<Self>) -> Dialog {
        let this = cx.entity();
        let close = move |_: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.draft = None;
                cx.notify();
            })
        };
        // A reply already has a name.
        let first = if draft.to.read(cx).text().is_empty() {
            draft.to.read(cx)
        } else {
            draft.text.read(cx)
        };
        Dialog::new("draft", "New message", close.clone())
            .width(px(560.))
            .first_focus(first.focus_handle(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(Space::S24)
                    .child(draft.to.clone())
                    .child(draft.subject.clone())
                    .child(draft.text.clone()),
            )
            .action(Button::new("discard", "Discard").on_click({
                let close = close.clone();
                move |_, window, cx| close(window, cx)
            }))
            .action(
                Button::new("send", "Send message")
                    .variant(ButtonVariant::Primary)
                    .icon(Icon::Send)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let Some(draft) = &this.draft else { return };
                        if draft.to.read(cx).text().trim().is_empty() {
                            draft.to.update(cx, |to, cx| {
                                to.set_error(Some("Enter who gets the message".into()), cx)
                            });
                            return;
                        }
                        this.draft = None;
                        cx.notify();
                        Notification::new(Tone::Neutral, "This is only an example")
                            .description("The message wasn't sent.")
                            .show(window, cx);
                    })),
            )
    }
}

impl Render for Mail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_compact = Breakpoint::of(window) == Breakpoint::Compact;
        let is_dark = Theme::get(cx).mode == Mode::Dark;
        let bar = TitleBar::new("Mail")
            .child(
                Button::new(
                    "mode",
                    if is_dark {
                        "Use light colors"
                    } else {
                        "Use dark colors"
                    },
                )
                .icon(if is_dark { Icon::Sun } else { Icon::Moon })
                .icon_only()
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, _, cx| {
                    let theme = Theme::get(cx);
                    let mode = if is_dark { Mode::Light } else { Mode::Dark };
                    Theme::new(theme.palette, mode)
                        .with_corners(theme.corners)
                        .apply(cx);
                }),
            )
            .child(
                Button::new("write", "New message")
                    .icon(Icon::Edit)
                    .variant(ButtonVariant::Primary)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.write("".into(), "".into(), window, cx)
                    })),
            );
        let panels = if !is_compact {
            SplitPanels::new("panels", self.list(cx), self.message(false, cx))
                .initial_size(px(344.))
                .min_sizes(px(256.), px(304.))
                .into_any_element()
        } else if self.open.is_some() {
            self.message(true, cx)
        } else {
            self.list(cx).into_any_element()
        };
        Page::new()
            .edge_to_edge()
            .child(bar)
            .child(div().flex_1().min_h_0().child(panels))
            .children(
                self.draft
                    .as_ref()
                    .map(|draft| self.draft_dialog(draft, cx)),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        rust_ui_library::init(cx);
        let keys = if cfg!(target_os = "macos") {
            "cmd-n"
        } else {
            "ctrl-n"
        };
        cx.bind_keys([KeyBinding::new(keys, NewMessage, None)]);

        let bounds = Bounds::centered(None, size(px(1040.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(320.), px(400.))),
                ..TitleBar::window_options("Mail")
            },
            |window, cx| cx.new(|cx| Mail::new(window, cx)),
        )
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
