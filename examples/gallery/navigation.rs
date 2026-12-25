use crisp_ui::{
    Accordion, AccordionItem, Button, ButtonVariant, Checkbox, ContextMenu, Icon, Menu, MenuItem,
    Pagination, Popover, Space, Stepper, Switch, Tabs, Theme,
};
use gpui::{AnyElement, App, Context, Window, div, prelude::*};

use super::{Gallery, section};

impl Gallery {
    pub(super) fn navigation(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let act = |action: &'static str| {
            let this = cx.entity();
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |this, cx| {
                    this.last_action = action;
                    cx.notify();
                });
            }
        };
        let items = [
            MenuItem::new("Rename")
                .icon(Icon::Edit)
                .shortcut("F2")
                .on_click(act("rename")),
            MenuItem::new("Duplicate")
                .icon(Icon::Copy)
                .shortcut("Ctrl D")
                .on_click(act("duplicate")),
            MenuItem::new("Share").icon(Icon::Send).disabled(true),
            MenuItem::new("Delete")
                .icon(Icon::Trash)
                .danger()
                .starts_group()
                .on_click(act("delete")),
        ];
        let menu = items
            .iter()
            .cloned()
            .fold(Menu::new("menu", "Actions"), Menu::item);
        let more = items.iter().cloned().fold(
            Menu::new("more", "More actions")
                .variant(ButtonVariant::Ghost)
                .icon_only(Icon::More),
            Menu::item,
        );
        let context_menu = items
            .into_iter()
            .fold(ContextMenu::new("context"), ContextMenu::item);
        let theme = Theme::get(cx);
        let commands = self.commands.clone();
        vec![
            section(
                "Tabs and accordion",
                Tabs::new(
                    "tabs",
                    "Help",
                    ["Questions", "Contact", "Changes"],
                    self.tab,
                )
                .on_change(cx.processor(|this: &mut Self, tab, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
                .child(match self.tab {
                    0 => Accordion::new("questions")
                        .item(
                            AccordionItem::new("Can I work without an internet connection?")
                                .initially_open(true)
                                .child("Yes. Your changes are sent once you are online again."),
                        )
                        .item(
                            AccordionItem::new("How do I invite someone?")
                                .child("Open the project, and choose Share in its menu."),
                        )
                        .item(
                            AccordionItem::new("Where are my files?")
                                .child("In the folder that you chose during the setup."),
                        )
                        .into_any_element(),
                    1 => "We answer within a day.".into_any_element(),
                    _ => "This version starts twice as fast.".into_any_element(),
                }),
            ),
            section(
                "Steps and pages",
                div()
                    .flex()
                    .flex_col()
                    .gap(Space::S24)
                    .child(
                        Stepper::new(
                            "stepper",
                            "Setup",
                            ["Account", "Workspace", "Invite", "Done"],
                            self.step,
                        )
                        .on_select(cx.processor(
                            |this: &mut Self, step, _, cx| {
                                this.step = step;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(Space::S16)
                            .child(
                                Button::new("next-step", "Next step")
                                    .disabled(self.step == 3)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.step += 1;
                                        cx.notify();
                                    })),
                            )
                            .child(Pagination::new("pages", self.results, 20).on_change(
                                cx.processor(|this: &mut Self, page, _, cx| {
                                    this.results = page;
                                    cx.notify();
                                }),
                            )),
                    ),
            ),
            section(
                "Menus, popover and commands",
                div()
                    .flex()
                    .flex_col()
                    .gap(Space::S16)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(Space::S8)
                            .child(menu)
                            .child(
                                Popover::new("filters", "Filters")
                                    .child(
                                        Switch::new("unread", "Only unread", self.only_unread)
                                            .on_change(cx.processor(
                                                |this: &mut Self, on, _, cx| {
                                                    this.only_unread = on;
                                                    cx.notify();
                                                },
                                            )),
                                    )
                                    .child(
                                        Checkbox::new("archived", "Archived", self.show_archived)
                                            .on_change(cx.processor(
                                                |this: &mut Self, checked, _, cx| {
                                                    this.show_archived = checked;
                                                    cx.notify();
                                                },
                                            )),
                                    ),
                            )
                            .child(
                                Button::new("commands", "Search commands")
                                    .icon(Icon::Search)
                                    .tooltip("Ctrl K")
                                    .on_click(move |_, _, cx| {
                                        commands.update(cx, crisp_ui::CommandPalette::open);
                                    }),
                            )
                            .child(more),
                    )
                    .child(
                        context_menu.child(
                            div()
                                .p(Space::S24)
                                .rounded(theme.radius.min)
                                .border_1()
                                .border_dashed()
                                .border_color(theme.control_border)
                                .text_color(theme.text_muted)
                                .child(format!(
                                    "Right-click here. Last action: {}",
                                    self.last_action
                                )),
                        ),
                    ),
            ),
        ]
    }
}
