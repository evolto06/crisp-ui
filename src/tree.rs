use std::{collections::HashMap, rc::Rc};

use gpui::{App, ElementId, KeyDownEvent, Role, SharedString, Window, div, prelude::*, px};

use crate::{
    Edge, Icon, Space, Theme, Tone,
    corners::accent_bar,
    focus::{control_focus, focus_ring, overlay, reveal_when_focused, shows_focus},
    nested::control_radius,
};

type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Things inside other things, such as folders with files.
///
/// Up and Down move through the rows, Right opens a row and Left closes it. It
/// draws every row that isn't inside a closed one, so keep big branches closed.
/// It remembers which rows are open for as long as it is drawn.
#[derive(IntoElement)]
pub struct Tree {
    id: ElementId,
    label: SharedString,
    items: Vec<TreeItem>,
    selected: Option<SharedString>,
    on_select: Option<SelectHandler>,
}

/// A row of a [`Tree`], with the rows inside it.
pub struct TreeItem {
    id: SharedString,
    label: SharedString,
    icon: Option<Icon>,
    is_open: bool,
    children: Vec<TreeItem>,
}

impl TreeItem {
    /// `id` must be unique in the whole tree, such as the path of a file.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            is_open: false,
            children: Vec::new(),
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether the row is open when the tree first shows.
    pub fn initially_open(mut self, open: bool) -> Self {
        self.is_open = open;
        self
    }

    pub fn child(mut self, item: TreeItem) -> Self {
        self.children.push(item);
        self
    }

    pub fn children(mut self, items: impl IntoIterator<Item = TreeItem>) -> Self {
        self.children.extend(items);
        self
    }
}

impl Tree {
    /// `label` is what a screen reader calls the tree. It isn't drawn.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        items: impl IntoIterator<Item = TreeItem>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: items.into_iter().collect(),
            selected: None,
            on_select: None,
        }
    }

    /// The `id` of the selected row.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Called with the `id` of the row the user selects.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

/// A row that isn't inside a closed one.
struct Row {
    id: SharedString,
    label: SharedString,
    icon: Option<Icon>,
    depth: usize,
    parent: Option<usize>,
    /// `None` if nothing is inside.
    is_open: Option<bool>,
    position: usize,
    siblings: usize,
}

type OpenRows = HashMap<SharedString, bool>;

fn add_rows(
    items: Vec<TreeItem>,
    parent: Option<usize>,
    depth: usize,
    open: &OpenRows,
    rows: &mut Vec<Row>,
) {
    let siblings = items.len();
    for (index, item) in items.into_iter().enumerate() {
        let is_open = open.get(&item.id).copied().unwrap_or(item.is_open);
        let has_children = !item.children.is_empty();
        let row = rows.len();
        rows.push(Row {
            id: item.id,
            label: item.label,
            icon: item.icon,
            depth,
            parent,
            is_open: has_children.then_some(is_open),
            position: index + 1,
            siblings,
        });
        if is_open {
            add_rows(item.children, Some(row), depth + 1, open, rows);
        }
    }
}

enum Step {
    Select(usize),
    SetOpen(usize, bool),
}

type StepHandler = Rc<dyn Fn(Step, &mut Window, &mut App)>;

/// What a key does while `current` is selected.
fn step_for_key(key: &str, current: Option<usize>, rows: &[Row]) -> Option<Step> {
    let last = rows.len().checked_sub(1)?;
    let Some(current) = current else {
        return match key {
            "down" | "home" => Some(Step::Select(0)),
            "up" | "end" => Some(Step::Select(last)),
            _ => None,
        };
    };
    let row = &rows[current];
    match key {
        "down" => Some(Step::Select((current + 1).min(last))),
        "up" => Some(Step::Select(current.saturating_sub(1))),
        "home" => Some(Step::Select(0)),
        "end" => Some(Step::Select(last)),
        "right" => Some(match row.is_open? {
            true => Step::Select(current + 1),
            false => Step::SetOpen(current, true),
        }),
        "left" => match row.is_open {
            Some(true) => Some(Step::SetOpen(current, false)),
            _ => row.parent.map(Step::Select),
        },
        "enter" | "space" => Some(Step::SetOpen(current, !row.is_open?)),
        _ => None,
    }
}

impl RenderOnce for Tree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let open = window.use_keyed_state(self.id.clone(), cx, |_, _| OpenRows::new());
        let revealed = window.use_keyed_state((self.id.clone(), "revealed"), cx, |_, _| {
            self.selected.clone()
        });
        let mut rows = Vec::new();
        add_rows(self.items, None, 0, open.read(cx), &mut rows);
        let rows = Rc::new(rows);
        let selected = rows
            .iter()
            .position(|row| Some(&row.id) == self.selected.as_ref());

        let on_select = self.on_select;
        let act: StepHandler = Rc::new({
            let rows = rows.clone();
            move |step, window, cx| match step {
                Step::Select(index) => {
                    if Some(index) != selected
                        && let Some(on_select) = &on_select
                    {
                        on_select(&rows[index].id, window, cx);
                    }
                }
                Step::SetOpen(index, is_open) => open.update(cx, |open, cx| {
                    open.insert(rows[index].id.clone(), is_open);
                    cx.notify();
                }),
            }
        });

        let theme = Theme::get(cx);
        let radius = control_radius(cx);
        let selection = theme.tone(Tone::Accent).background;
        let hover = theme.hover;
        let has_icons = rows.iter().any(|row| row.icon.is_some());
        let row_elements = rows.iter().enumerate().map(|(index, row)| {
            let is_selected = Some(index) == selected;
            let is_open = row.is_open;
            let act = act.clone();
            let revealed = revealed.clone();
            let id = row.id.clone();
            div()
                .id(row.id.clone())
                .role(Role::TreeItem)
                .aria_label(row.label.clone())
                .aria_level(row.depth + 1)
                .aria_position_in_set(row.position)
                .aria_size_of_set(row.siblings)
                .aria_selected(is_selected)
                .when_some(is_open, |row, is_open| row.aria_expanded(is_open))
                .relative()
                .flex()
                .items_center()
                .gap(Space::S8)
                .h(theme.min_target)
                .pl(Space::S8.px() + Space::S24.px() * row.depth as f32)
                .pr(Space::S8)
                .rounded(radius)
                .cursor_pointer()
                .map(|element| {
                    if is_selected {
                        element
                            .aria_active_descendant()
                            .bg(selection)
                            .children(accent_bar(Edge::Left, theme.text_accent, theme))
                    } else {
                        element.hover(move |style| style.bg(hover))
                    }
                })
                .on_click(move |_, window, cx| {
                    act(Step::Select(index), window, cx);
                    if let Some(is_open) = is_open {
                        act(Step::SetOpen(index, !is_open), window, cx);
                    }
                })
                .child(
                    div()
                        .flex_none()
                        .size(Space::S16)
                        .text_color(theme.text_muted)
                        .children(is_open.map(|is_open| {
                            if is_open {
                                Icon::ChevronDown
                            } else {
                                Icon::ChevronRight
                            }
                        })),
                )
                .when(has_icons, |element| {
                    element.child(
                        div()
                            .flex_none()
                            .size(Space::S16)
                            .text_color(theme.text_muted)
                            .children(row.icon.clone()),
                    )
                })
                .child(div().flex_1().min_w_0().truncate().child(row.label.clone()))
                .when(is_selected, |row| {
                    row.when(shows_focus, |row| {
                        row.child(focus_ring(radius, px(0.), theme))
                    })
                    .child(overlay(move |bounds, window, cx| {
                        if revealed.read(cx).as_ref() != Some(&id) {
                            revealed.update(cx, |revealed, _| *revealed = Some(id));
                            window.request_autoscroll(bounds);
                        }
                    }))
                })
        });
        div()
            .id(self.id)
            .role(Role::Tree)
            .aria_label(self.label)
            .track_focus(&focus)
            .relative()
            .flex()
            .flex_col()
            .gap(Space::S4)
            .w_full()
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .children(row_elements)
            .child(reveal_when_focused(&focus))
            .when(shows_focus && selected.is_none(), |tree| {
                tree.child(focus_ring(radius, px(0.), theme))
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                if let Some(step) = step_for_key(&event.keystroke.key, selected, &rows) {
                    cx.stop_propagation();
                    act(step, window, cx);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, Render, TestAppContext, point};

    use super::*;

    struct TestView(Option<SharedString>);

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let this = cx.entity();
            let items = [
                TreeItem::new("src", "src")
                    .child(TreeItem::new("src/lib", "lib.rs"))
                    .child(TreeItem::new("src/main", "main.rs")),
                TreeItem::new("readme", "README.md"),
            ];
            Tree::new("tree", "Files", items)
                .selected(self.0.clone())
                .on_select(move |id, _, cx| {
                    this.update(cx, |this, cx| {
                        this.0 = Some(id.clone());
                        cx.notify();
                    })
                })
        }
    }

    #[gpui::test]
    fn keys_and_clicks_go_through_the_open_rows(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView(None)
        });
        cx.simulate_keystrokes("tab");
        for (keys, selected) in [
            ("down", "src"),
            // The files are inside a closed folder.
            ("down", "readme"),
            ("up right right", "src/lib"),
            ("down down down", "readme"),
            ("up left", "src"),
            ("left down", "readme"),
        ] {
            cx.simulate_keystrokes(keys);
            let actual = view.read_with(cx, |view, _| view.0.clone());
            assert_eq!(actual.as_deref(), Some(selected), "{keys}");
        }
        let row = |index: f32| point(px(100.), px(20. + 44. * index));
        cx.simulate_click(row(0.), Modifiers::none());
        cx.simulate_click(row(2.), Modifiers::none());
        assert_eq!(
            view.read_with(cx, |view, _| view.0.clone()).as_deref(),
            Some("src/main")
        );
    }
}
