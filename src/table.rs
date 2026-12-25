use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, KeyDownEvent, Pixels, Role, ScrollHandle,
    ScrollStrategy, SharedString, UniformListScrollHandle, Window, accesskit, div, point,
    prelude::*, px, uniform_list,
};

use crate::{
    Breakpoint, Edge, Icon, Space, Theme, Tone,
    accessible::accessible,
    corners::accent_bar,
    focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    nested::control_radius,
    scroll_area,
};

type Cell = Rc<dyn Fn(usize, usize, &mut Window, &mut App) -> AnyElement>;
type IndexHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortOrder {
    Ascending,
    Descending,
}

impl SortOrder {
    pub fn reversed(self) -> Self {
        match self {
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Ascending,
        }
    }
}

/// A column of a [`Table`].
#[derive(Clone)]
pub struct TableColumn {
    title: SharedString,
    width: Pixels,
    is_numeric: bool,
    is_optional: bool,
}

impl TableColumn {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            width: px(120.),
            is_numeric: false,
            is_optional: false,
        }
    }

    /// The least width. Columns share the space that is left in proportion to
    /// this. Without it, that is 120.
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into();
        self
    }

    /// Lines the cells up on the right, so that digits are below each other.
    pub fn numeric(mut self) -> Self {
        self.is_numeric = true;
        self
    }

    /// Leaves the column out in a narrow window.
    pub fn optional(mut self) -> Self {
        self.is_optional = true;
        self
    }
}

/// Rows of data. Only the rows in view are drawn, so it stays fast with many
/// thousands of them.
///
/// The table doesn't sort by itself. When the user clicks a title, sort your
/// rows and pass the new order to [`Table::sorted`].
///
/// ```ignore
/// let columns = [TableColumn::new("Name").width(px(200.)), TableColumn::new("Attack").numeric()];
/// Table::new("invoices", "Invoices", columns, rows.len(), move |row, column, _, _| {
///     match column {
///         0 => rows[row].name.clone().into_any_element(),
///         _ => rows[row].attack.to_string().into_any_element(),
///     }
/// })
/// ```
///
/// With the keyboard, the arrow keys, Page Up, Page Down, Home and End change
/// the selected row, or scroll when rows can't be selected.
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    label: SharedString,
    columns: Vec<TableColumn>,
    row_count: usize,
    cell: Cell,
    visible_rows: usize,
    sorted: Option<(usize, SortOrder)>,
    on_sort: Option<IndexHandler>,
    selected: Option<usize>,
    on_select: Option<IndexHandler>,
    empty: SharedString,
}

#[derive(Clone, Default)]
struct TableScroll {
    rows: UniformListScrollHandle,
    columns: ScrollHandle,
}

impl Table {
    /// `label` is what a screen reader calls the table. It isn't drawn. `cell`
    /// draws the cell in a row and column.
    pub fn new<E: IntoElement>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        columns: impl IntoIterator<Item = TableColumn>,
        row_count: usize,
        cell: impl Fn(usize, usize, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            columns: columns.into_iter().collect(),
            row_count,
            cell: Rc::new(move |row, column, window, cx| {
                cell(row, column, window, cx).into_any_element()
            }),
            visible_rows: 8,
            sorted: None,
            on_sort: None,
            selected: None,
            on_select: None,
            empty: "Nothing to show".into(),
        }
    }

    /// The most rows to show before the table scrolls. Without it, that is 8.
    pub fn visible_rows(mut self, rows: usize) -> Self {
        self.visible_rows = rows.max(1);
        self
    }

    /// Marks the column that the rows are sorted by.
    pub fn sorted(mut self, column: usize, order: SortOrder) -> Self {
        self.sorted = Some((column, order));
        self
    }

    /// Turns the titles into buttons. Called with the index of the column.
    pub fn on_sort(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_sort = Some(Rc::new(handler));
        self
    }

    pub fn selected(mut self, row: Option<usize>) -> Self {
        self.selected = row;
        self
    }

    /// Lets the user select a row. Called with its index.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// What to show when there are no rows.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }
}

/// A cell that is as wide as its column.
fn column_cell(column: &TableColumn) -> Div {
    let mut cell = div()
        .flex()
        .items_center()
        .flex_basis(column.width)
        .min_w(column.width)
        .flex_shrink_0()
        .h_full()
        .px(Space::S8)
        .when(column.is_numeric, |cell| cell.justify_end());
    cell.style().flex_grow = Some(column.width.into());
    cell
}

impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = control_focus(&self.id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let scroll = window
            .use_keyed_state(self.id.clone(), cx, |_, _| TableScroll::default())
            .read(cx)
            .clone();
        let row_handle = scroll.rows.0.borrow().base_handle.clone();
        let scrollbar = window.use_keyed_state((self.id.clone(), "scrollbar"), cx, |_, _| {
            scroll_area::ScrollState::new(row_handle)
        });
        let theme = Theme::get(cx);
        let radius = control_radius(cx);
        let row_height = theme.min_target;
        let is_compact = Breakpoint::of(window) == Breakpoint::Compact;
        let columns: Rc<[(usize, TableColumn)]> = self
            .columns
            .into_iter()
            .enumerate()
            .filter(|(_, column)| !(is_compact && column.is_optional))
            .collect();
        let has_scrollbar = self.row_count > self.visible_rows;
        let side = Space::S8.px();
        let scrollbar_space = if has_scrollbar {
            scroll_area::TRACK_WIDTH
        } else {
            side
        };
        let min_width = columns
            .iter()
            .fold(side + scrollbar_space, |width, (_, column)| {
                width + column.width
            });

        let titles = columns.iter().map(|(index, column)| {
            let index = *index;
            let order = self
                .sorted
                .filter(|(sorted, _)| *sorted == index)
                .map(|(_, order)| order);
            let on_sort = self.on_sort.clone();
            let icon = order.map(|order| match order {
                SortOrder::Ascending => Icon::ChevronUp,
                SortOrder::Descending => Icon::ChevronDown,
            });
            let title_focus = on_sort
                .is_some()
                .then(|| ElementId::from((self.id.clone(), format!("title {index}"))));
            (index, column.clone(), order, icon, on_sort, title_focus)
        });
        let titles: Vec<_> = titles.collect();
        let titles: Vec<_> = titles
            .into_iter()
            .map(|(index, column, order, icon, on_sort, focus_id)| {
                let focus = focus_id.map(|id| control_focus(&id, window, cx));
                let shows_focus = focus
                    .as_ref()
                    .is_some_and(|focus| crate::focus::shows_focus(focus, window));
                let theme = Theme::get(cx);
                let text = theme.text;
                let cell = column_cell(&column)
                    .id(index)
                    .role(Role::ColumnHeader)
                    .aria_label(column.title.clone())
                    .aria_column_index(index + 1)
                    .relative()
                    .gap(Space::S4)
                    .rounded(radius)
                    .when(order.is_some(), |cell| cell.text_color(text))
                    // On the side away from the edge that the text lines up with.
                    .when(column.is_numeric, |cell| cell.children(icon.clone()))
                    .child(div().min_w_0().truncate().child(column.title))
                    .when(!column.is_numeric, |cell| cell.children(icon))
                    .when_some(on_sort.zip(focus), |cell, (on_sort, focus)| {
                        cell.track_focus(&focus)
                            .child(reveal_when_focused(&focus))
                            .cursor_pointer()
                            .hover(move |style| style.text_color(text))
                            .on_click(move |_, window, cx| on_sort(index, window, cx))
                            .when(shows_focus, |cell| {
                                // Inside the cell, because the scrolling table cuts off
                                // what is outside it.
                                cell.child(focus_ring(radius, -Space::S4.px(), theme))
                            })
                    });
                accessible(cell, move |node| {
                    if let Some(order) = order {
                        node.set_sort_direction(match order {
                            SortOrder::Ascending => accesskit::SortDirection::Ascending,
                            SortOrder::Descending => accesskit::SortDirection::Descending,
                        });
                    }
                })
            })
            .collect();
        let theme = Theme::get(cx);
        let header = div()
            .id("titles")
            .role(Role::Row)
            .flex()
            .flex_none()
            .h(row_height)
            .pl(side)
            .pr(scrollbar_space)
            .border_b(theme.border_width)
            .border_color(theme.control_border)
            .text_color(theme.text_muted)
            .font_weight(FontWeight::MEDIUM)
            .children(titles);

        let row_count = self.row_count;
        let selected = self.selected;
        let on_select = self.on_select.clone();
        let cell = self.cell;
        let row_columns = columns.clone();
        let rows = uniform_list("rows", row_count, move |range, window, cx| {
            range
                .map(|row| {
                    let cells: Vec<_> = row_columns
                        .iter()
                        .map(|(index, column)| {
                            column_cell(column)
                                .id(*index)
                                .role(Role::Cell)
                                .aria_column_index(index + 1)
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .child(cell(row, *index, window, cx)),
                                )
                        })
                        .collect();
                    let theme = Theme::get(cx);
                    let is_selected = Some(row) == selected;
                    let hover = theme.hover;
                    div()
                        .id(row)
                        .role(Role::Row)
                        .aria_row_index(row + 1)
                        .relative()
                        .flex()
                        .w_full()
                        .h(row_height)
                        .pl(side)
                        .pr(scrollbar_space)
                        .when(row + 1 < row_count, |row| {
                            row.border_b(theme.border_width).border_color(theme.border)
                        })
                        .children(cells)
                        .when_some(on_select.clone(), |element, on_select| {
                            element
                                .aria_selected(is_selected)
                                .cursor_pointer()
                                .when(!is_selected, |row| row.hover(|style| style.bg(hover)))
                                .on_click(move |_, window, cx| on_select(row, window, cx))
                        })
                        .when(is_selected, |row| {
                            row.aria_active_descendant()
                                .bg(theme.tone(Tone::Accent).background)
                                .children(accent_bar(Edge::Left, theme.text_accent, theme))
                        })
                })
                .collect()
        })
        .track_scroll(&scroll.rows)
        .w_full()
        .h_full();

        let shown_rows = row_count.min(self.visible_rows);
        let on_select = self.on_select;
        let page = self.visible_rows;
        let key_scroll = scroll.clone();
        let body = div().relative().flex_none().w_full().map(|body| {
            if row_count == 0 {
                return body
                    .p(Space::S16)
                    .text_color(theme.text_muted)
                    .child(self.empty);
            }
            body.h(row_height * shown_rows as f32)
                .child(rows)
                .child(scroll_area::scrollbar(scrollbar, px(0.)))
        });

        div()
            .id(self.id)
            .role(Role::Table)
            .aria_label(self.label)
            .aria_row_count(row_count)
            .aria_column_count(columns.len())
            .track_focus(&focus)
            .relative()
            .w_full()
            .rounded(radius)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .text_color(theme.text)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() || row_count == 0 {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if let "left" | "right" = key {
                    let shift = sideways_step(key);
                    let handle = &key_scroll.columns;
                    let hidden = handle.max_offset().x;
                    let x = (handle.offset().x + shift).max(-hidden).min(px(0.));
                    handle.set_offset(point(x, handle.offset().y));
                    cx.stop_propagation();
                    window.refresh();
                    return;
                }
                let current = match on_select {
                    Some(_) => selected,
                    None => Some(key_scroll.rows.logical_scroll_top_index()),
                };
                let last = row_count - 1;
                let next = match (key, current) {
                    ("home", _) => 0,
                    ("end", _) => last,
                    ("down" | "up" | "pagedown" | "pageup", None) => 0,
                    ("down", Some(row)) => (row + 1).min(last),
                    ("up", Some(row)) => row.saturating_sub(1),
                    ("pagedown", Some(row)) => (row + page).min(last),
                    ("pageup", Some(row)) => row.saturating_sub(page),
                    _ => return,
                };
                cx.stop_propagation();
                match &on_select {
                    Some(on_select) => {
                        key_scroll
                            .rows
                            .scroll_to_item(next, ScrollStrategy::Nearest);
                        on_select(next, window, cx);
                    }
                    None => key_scroll
                        .rows
                        .scroll_to_item_strict(next, ScrollStrategy::Top),
                }
                window.refresh();
            })
            .child(
                div()
                    .id("columns")
                    .w_full()
                    .overflow_x_scroll()
                    .track_scroll(&scroll.columns)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .min_w(min_width)
                            .child(header)
                            .child(body),
                    ),
            )
            .child(reveal_when_focused(&focus))
            .when(shows_focus, |table| {
                table.child(focus_ring(radius, px(0.), theme))
            })
    }
}

/// How far a key scrolls sideways.
fn sideways_step(key: &str) -> Pixels {
    let step = Space::eights(8).px();
    if key == "left" { step } else { -step }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Entity, Modifiers, Render, TestAppContext, VisualTestContext, size};

    use super::*;

    #[derive(Default)]
    struct TestView {
        selected: Option<usize>,
        sorted_by: Option<usize>,
        drawn_rows: Rc<std::cell::RefCell<std::collections::BTreeSet<usize>>>,
    }

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let drawn_rows = self.drawn_rows.clone();
            drawn_rows.borrow_mut().clear();
            let columns = [
                TableColumn::new("Name"),
                TableColumn::new("Class").optional(),
                TableColumn::new("Attack").numeric(),
            ];
            Table::new(
                "table",
                "Invoices",
                columns,
                10_000,
                move |row, column, _, _| {
                    drawn_rows.borrow_mut().insert(row);
                    div()
                        .debug_selector(move || format!("{row} {column}"))
                        .child(format!("{row}"))
                },
            )
            .visible_rows(5)
            .selected(self.selected)
            .on_select(cx.processor(|this: &mut Self, row, _, cx| {
                this.selected = Some(row);
                cx.notify();
            }))
            .on_sort(cx.processor(|this: &mut Self, column, _, cx| {
                this.sorted_by = Some(column);
                cx.notify();
            }))
        }
    }

    fn open(cx: &mut TestAppContext) -> (Entity<TestView>, &mut VisualTestContext) {
        cx.update(crate::init);
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            TestView::default()
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        (view, cx)
    }

    #[gpui::test]
    fn draws_only_the_rows_in_view(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("tab end");
        cx.run_until_parked();
        view.read_with(cx, |view, _| {
            assert_eq!(view.selected, Some(9_999));
            let rows = view.drawn_rows.borrow();
            assert!(rows.contains(&9_999) && rows.len() < 20, "{rows:?}");
        });
        cx.simulate_keystrokes("pageup up");
        assert_eq!(view.read_with(cx, |view, _| view.selected), Some(9_993));
    }

    #[gpui::test]
    fn mouse_selects_and_sorts(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_click(point(px(300.), px(40. + 40. * 2.5)), Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.selected), Some(2));
        cx.simulate_click(point(px(700.), px(20.)), Modifiers::none());
        assert_eq!(view.read_with(cx, |view, _| view.sorted_by), Some(2));
    }

    #[gpui::test]
    fn a_narrow_window_leaves_out_optional_columns(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        assert!(cx.debug_bounds("0 1").is_some());
        cx.simulate_resize(size(px(400.), px(600.)));
        assert!(cx.debug_bounds("0 1").is_none());
        // A number ends at the right edge, beside the scrollbar.
        let attack = cx.debug_bounds("0 2").unwrap();
        assert_eq!(attack.right(), px(400. - 16. - 8.));
    }
}
