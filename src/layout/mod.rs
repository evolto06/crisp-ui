//! Adaptive layouts and surface containers.

pub(crate) mod card;
pub(crate) mod scroll_area;
pub(crate) mod split_panels;
pub(crate) mod toolbar;

pub use card::Card;
pub use scroll_area::ScrollArea;
pub use split_panels::SplitPanels;
pub use toolbar::Toolbar;

use gpui::{AnyElement, App, Pixels, Window, div, prelude::*, px};

use crate::{Space, Theme, feedback::notification::NotificationArea};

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
    /// Returns the breakpoint for the current viewport width of `window`.
    pub fn of(window: &Window) -> Self {
        Self::from_width(window.viewport_size().width)
    }

    /// Classifies `width` into a responsive breakpoint.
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
    /// Creates a scrollable root page with responsive margins.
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
    /// Creates a responsive grid where each column is at least `min_width` wide.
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
    /// Creates a two-pane layout with a primary `main` area and secondary `aside`.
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

    /// Sets the width of the secondary pane when shown side by side.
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
    use gpui::{Bounds, TestAppContext, VisualTestContext};

    use super::*;
    use crate::testing::{resize, show};

    fn open(cx: &mut TestAppContext) -> &mut VisualTestContext {
        let (_, cx) = show(cx, (), |(), _| {
            let item = |name: &'static str| div().h(px(10.)).debug_selector(move || name.into());
            let columns = ["first", "second", "third"].map(item);
            div()
                .w_full()
                .child(Split::new(item("main"), item("aside")))
                .child(Columns::new(px(200.)).children(columns))
        });
        cx
    }

    fn bounds_at<const N: usize>(
        cx: &mut VisualTestContext,
        width: f32,
        names: [&'static str; N],
    ) -> [Bounds<Pixels>; N] {
        resize(cx, width, 600.);
        names.map(|name| cx.debug_bounds(name).unwrap())
    }

    #[gpui::test]
    fn columns_fit_as_many_as_the_width_allows(cx: &mut TestAppContext) {
        let cx = open(cx);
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
        let cx = open(cx);
        let [main, aside] = bounds_at(cx, 1000., ["main", "aside"]);
        assert_eq!(main.top(), aside.top());
        assert!((aside.size.width - px(304.)).abs() < px(2.));

        let [main, aside] = bounds_at(cx, 500., ["main", "aside"]);
        assert!(main.bottom() < aside.top());
        assert_eq!((main.size.width, aside.size.width), (px(500.), px(500.)));
    }
}
