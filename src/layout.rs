use gpui::{AnyElement, App, Pixels, Window, div, prelude::*, px};

use crate::{ScrollArea, Space, Theme, notification::NotificationArea};

/// How wide the window is.
///
/// Use this for changes to the structure of a screen, such as hiding a panel.
/// [`Columns`] and [`Split`] rearrange themselves without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Breakpoint {
    /// Narrower than 600 pixels.
    Compact,
    /// From 600 up to 960 pixels.
    Medium,
    /// 960 pixels and wider.
    Expanded,
}

impl Breakpoint {
    pub fn of(window: &Window) -> Self {
        Self::from_width(window.viewport_size().width)
    }

    pub fn from_width(width: Pixels) -> Self {
        if width < px(600.) {
            Self::Compact
        } else if width < px(960.) {
            Self::Medium
        } else {
            Self::Expanded
        }
    }
}

/// The root of a window: the background, a margin that suits the window's
/// width, and vertical scrolling when the content is too tall.
#[derive(IntoElement)]
pub struct Page {
    max_width: Pixels,
    is_edge_to_edge: bool,
    children: Vec<AnyElement>,
}

impl Page {
    pub fn new() -> Self {
        Self {
            max_width: px(1120.),
            is_edge_to_edge: false,
            children: Vec::new(),
        }
    }

    /// The content stays centered and stops growing at this width.
    pub fn max_width(mut self, max_width: Pixels) -> Self {
        self.max_width = max_width;
        self
    }

    /// Leaves out the margin and the scrolling, for a window whose parts reach
    /// its edges and scroll by themselves. The children are stacked from the
    /// top, such as a [`TitleBar`](crate::TitleBar) and [`SplitPanels`](crate::SplitPanels).
    pub fn edge_to_edge(mut self) -> Self {
        self.is_edge_to_edge = true;
        self
    }
}

impl Default for Page {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for Page {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Page {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let margin = match Breakpoint::of(window) {
            Breakpoint::Compact => Space::S16,
            Breakpoint::Medium => Space::S24,
            Breakpoint::Expanded => Space::S32,
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .text_color(theme.text)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .font_family(theme.font_family.clone())
            .map(|page| {
                if self.is_edge_to_edge {
                    return page.children(self.children);
                }
                page.child(
                    ScrollArea::new("page").fill_parent().child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(Space::S32)
                            .w_full()
                            .max_w(self.max_width)
                            .mx_auto()
                            .p(margin)
                            .children(self.children),
                    ),
                )
            })
            .child(NotificationArea)
    }
}

/// Equal columns, as many as fit.
///
/// A column is never narrower than `min_width` unless the whole layout is.
/// Items left over in the last row grow to fill it.
#[derive(IntoElement)]
pub struct Columns {
    min_width: Pixels,
    gap: Space,
    children: Vec<AnyElement>,
}

impl Columns {
    pub fn new(min_width: impl Into<Pixels>) -> Self {
        Self {
            min_width: min_width.into(),
            gap: Space::S16,
            children: Vec::new(),
        }
    }

    /// The default is 16. Use 32 between columns that are sections.
    pub fn gap(mut self, gap: Space) -> Self {
        self.gap = gap;
        self
    }
}

impl ParentElement for Columns {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Columns {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let min_width = self.min_width;
        div().flex().flex_wrap().w_full().gap(self.gap).children(
            self.children
                .into_iter()
                .map(|child| div().flex_1().flex_basis(min_width).min_w_0().child(child)),
        )
    }
}

/// A main area with a narrower one to its right, which moves below the main
/// area when there isn't room for both.
#[derive(IntoElement)]
pub struct Split {
    main: AnyElement,
    aside: AnyElement,
    main_min_width: Pixels,
    aside_width: Pixels,
}

impl Split {
    pub fn new(main: impl IntoElement, aside: impl IntoElement) -> Self {
        Self {
            main: main.into_any_element(),
            aside: aside.into_any_element(),
            main_min_width: px(416.),
            aside_width: px(304.),
        }
    }

    /// The areas stack when the main area would get narrower than this.
    pub fn main_min_width(mut self, width: impl Into<Pixels>) -> Self {
        self.main_min_width = width.into();
        self
    }

    pub fn aside_width(mut self, width: impl Into<Pixels>) -> Self {
        self.aside_width = width.into();
        self
    }
}

impl RenderOnce for Split {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        // The main area takes nearly all the spare width of a shared row. Once
        // the areas are on separate rows, each one fills its own.
        let main = div()
            .flex_1()
            .flex_grow(1000.)
            .flex_basis(self.main_min_width)
            .min_w_0()
            .child(self.main);

        div()
            .flex()
            .flex_wrap()
            .items_start()
            .w_full()
            .gap(Space::S32)
            .child(main)
            .child(
                div()
                    .flex_1()
                    .flex_basis(self.aside_width)
                    .min_w_0()
                    .child(self.aside),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Context, Render, TestAppContext, VisualTestContext, size};

    use super::*;

    struct TestView;

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let item = |name: &'static str| div().h(px(10.)).debug_selector(move || name.into());
            div()
                .w_full()
                .child(Split::new(item("main"), item("aside")))
                .child(
                    Columns::new(px(200.))
                        .child(item("first"))
                        .child(item("second"))
                        .child(item("third")),
                )
        }
    }

    fn bounds_at(
        cx: &mut VisualTestContext,
        width: f32,
        names: [&'static str; 3],
    ) -> [Bounds<Pixels>; 3] {
        cx.simulate_resize(size(px(width), px(600.)));
        cx.run_until_parked();
        names.map(|name| cx.debug_bounds(name).unwrap())
    }

    #[gpui::test]
    fn columns_fit_as_many_as_the_width_allows(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| TestView);
        let names = ["first", "second", "third"];

        let [first, second, third] = bounds_at(cx, 800., names);
        assert!(first.top() == second.top() && second.top() == third.top());
        assert!((first.size.width - third.size.width).abs() < px(1.));

        let [first, second, third] = bounds_at(cx, 500., names);
        assert!(first.top() == second.top() && second.top() < third.top());

        let [first, second, third] = bounds_at(cx, 150., names);
        assert!(first.top() < second.top() && second.top() < third.top());
        assert_eq!(first.size.width, px(150.));
    }

    #[gpui::test]
    fn split_stacks_when_narrow(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| TestView);
        let names = ["main", "aside", "first"];

        let [main, aside, _] = bounds_at(cx, 1000., names);
        assert_eq!(main.top(), aside.top());
        assert!((aside.size.width - px(304.)).abs() < px(2.));

        let [main, aside, _] = bounds_at(cx, 500., names);
        assert!(main.bottom() < aside.top());
        assert_eq!((main.size.width, aside.size.width), (px(500.), px(500.)));
    }
}
