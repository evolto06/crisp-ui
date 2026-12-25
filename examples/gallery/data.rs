use crisp_ui::{
    Avatar, Columns, Icon, List, ListItem, Skeleton, Space, SplitPanels, Table, TableColumn, Tag,
    Theme, Tone, Tree, TreeItem,
};
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::{Gallery, STATES, section};

impl Gallery {
    pub(super) fn data(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rows = self.invoices.clone();
        let columns = [
            TableColumn::new("Customer").width(px(160.)),
            TableColumn::new("State").optional(),
            TableColumn::new("Amount").width(px(104.)).numeric(),
        ];
        let table = Table::new(
            "invoices",
            "Invoices",
            columns,
            rows.len(),
            move |row, column, _, _| {
                let invoice = &rows[row];
                let (state, tone) = STATES[invoice.state];
                match column {
                    0 => invoice.customer.clone().into_any_element(),
                    1 => Tag::new(state).tone(tone).into_any_element(),
                    _ => format!("${}", invoice.amount).into_any_element(),
                }
            },
        )
        .visible_rows(6)
        .sorted(self.sorted.0, self.sorted.1)
        .on_sort(cx.processor(|this: &mut Self, column, _, cx| this.sort_by(column, cx)))
        .selected(self.row)
        .on_select(cx.processor(|this: &mut Self, row, _, cx| {
            this.row = Some(row);
            cx.notify();
        }));

        let person = |index: usize, name: &'static str, role: &'static str, tag: Tag| {
            let this = cx.entity();
            ListItem::new(name)
                .description(role)
                .leading(Avatar::new(name))
                .trailing(tag)
                .selected(self.person == index)
                .on_click(move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.person = index;
                        cx.notify();
                    });
                })
        };
        let file = |path: &'static str| {
            let name = path.rsplit('/').next().unwrap_or(path);
            TreeItem::new(path, name).icon(Icon::File)
        };
        let folder = |path: &'static str| {
            TreeItem::new(path, path)
                .icon(Icon::Folder)
                .initially_open(true)
        };
        let files = [
            folder("src").children(["src/main.rs", "src/window.rs"].map(file)),
            folder("assets").children(["assets/logo.png", "assets/icon.svg"].map(file)),
            file("Cargo.toml"),
        ];
        let this = cx.entity();
        let tree = Tree::new("files", "Files", files)
            .selected(self.file.clone())
            .on_select(move |file, _, cx| {
                this.update(cx, |this, cx| {
                    this.file = Some(file.clone());
                    cx.notify();
                });
            });
        let muted = Theme::get(cx).text_muted;
        let panels = SplitPanels::new(
            "panels",
            div().pr(Space::S16).child(tree),
            div()
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(muted)
                .child(self.file.clone().unwrap_or_else(|| "Choose a file".into())),
        );
        vec![
            section("Table of 5,000 rows", table),
            section(
                "Tree and split panels",
                div().h(Space::eights(39)).child(panels),
            ),
            Columns::new(px(304.))
                .gap(Space::S32)
                .child(section(
                    "List, avatars and tags",
                    List::new("people", "People")
                        .item(person(
                            0,
                            "Mara Lindqvist",
                            "Design",
                            Tag::new("Online").tone(Tone::Success).icon(Icon::Tick),
                        ))
                        .item(person(
                            1,
                            "Tomas Okafor",
                            "Engineering",
                            Tag::new("Away").tone(Tone::Warning),
                        ))
                        .item(person(2, "Ines Duarte", "Support", Tag::new("Offline"))),
                ))
                .child(section(
                    "Loading",
                    div()
                        .flex()
                        .gap(Space::S16)
                        .child(Skeleton::circle(Space::eights(5)))
                        .child(Skeleton::text(3)),
                ))
                .into_any_element(),
        ]
    }
}
