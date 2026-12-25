//! Corners of controls that follow the corners of the container around them.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Global, GlobalElementId, InspectorElementId,
    LayoutId, Pixels, Window, prelude::*,
};

use crate::Theme;

/// The outline of a rounded container, such as a card or a toolbar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Container {
    /// The outer corner radius.
    pub radius: Pixels,
    /// The space between the border and the content.
    pub padding: Pixels,
    pub border_width: Pixels,
}

impl Container {
    /// The radius that keeps a control's corners parallel to the container's,
    /// but never less than `min`.
    pub fn inner_radius(&self, min: Pixels) -> Pixels {
        (self.radius - self.padding - self.border_width).max(min)
    }
}

#[derive(Clone, Copy)]
enum Surrounding {
    Container(Container),
    /// A dialog or drawer, which is above everything outside it.
    Modal,
}

/// What is around the element that is being laid out, innermost last.
#[derive(Default)]
struct Surroundings(Vec<Surrounding>);

impl Global for Surroundings {}

/// Tells the controls in `child` that they are inside `container`, so that
/// their corners follow its corners.
///
/// The library's own containers do this already. Use it around the content of
/// a rounded container that you draw yourself.
pub fn nested(container: Container, child: impl IntoElement) -> Nested {
    Nested {
        surrounding: Surrounding::Container(container),
        child: child.into_any_element(),
    }
}

/// Tells the controls in `child` that they are inside a modal.
pub(crate) fn in_modal(child: impl IntoElement) -> Nested {
    Nested {
        surrounding: Surrounding::Modal,
        child: child.into_any_element(),
    }
}

/// How many modals the element that is being laid out is inside of.
pub(crate) fn modal_depth(cx: &App) -> usize {
    cx.try_global::<Surroundings>().map_or(0, |surroundings| {
        let is_modal = |surrounding: &&Surrounding| matches!(surrounding, Surrounding::Modal);
        surroundings.0.iter().filter(is_modal).count()
    })
}

/// The corner radius that the innermost container asks for, if there is one.
pub(crate) fn nested_radius(cx: &App) -> Option<Pixels> {
    let Surrounding::Container(container) = cx.try_global::<Surroundings>()?.0.last()? else {
        return None;
    };
    Some(container.inner_radius(Theme::get(cx).radius.min))
}

/// The corner radius for a control at this place in the layout.
pub(crate) fn control_radius(cx: &App) -> Pixels {
    nested_radius(cx).unwrap_or(Theme::get(cx).radius.control)
}

/// Created with [`nested`].
pub struct Nested {
    surrounding: Surrounding,
    child: AnyElement,
}

impl Element for Nested {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        // Components are rendered as part of the layout request.
        cx.default_global::<Surroundings>().0.push(self.surrounding);
        let layout_id = self.child.request_layout(window, cx);
        cx.default_global::<Surroundings>().0.pop();
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{Context, Render, TestAppContext, div, px};

    use super::*;
    use crate::{Card, Toolbar};

    #[test]
    fn inner_radius_follows_the_concentric_rule() {
        let container = |radius, padding, border_width| Container {
            radius: px(radius),
            padding: px(padding),
            border_width: px(border_width),
        };
        assert_eq!(container(16., 8., 1.).inner_radius(px(4.)), px(7.));
        assert_eq!(container(16., 24., 0.).inner_radius(px(4.)), px(4.));
    }

    type Radii = Rc<RefCell<Vec<(&'static str, Pixels)>>>;

    /// Records the radius that a control would get in its place.
    #[derive(IntoElement)]
    struct Probe(&'static str, Radii);

    impl RenderOnce for Probe {
        fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
            self.1.borrow_mut().push((self.0, control_radius(cx)));
            div()
        }
    }

    struct TestView(Radii);

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.borrow_mut().clear();
            let probe = |name| Probe(name, self.0.clone());
            div()
                .child(probe("standalone"))
                .child(
                    Card::new()
                        .child(probe("card"))
                        .child(
                            Toolbar::new("toolbar", "Tools").child(div().child(probe("toolbar"))),
                        )
                        .child(probe("card again")),
                )
                .child(probe("standalone again"))
        }
    }

    #[gpui::test]
    fn controls_follow_the_innermost_container(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let radii = Radii::default();
        let view_radii = radii.clone();
        cx.add_window_view(move |_, _| TestView(view_radii));
        assert_eq!(
            *radii.borrow(),
            [
                ("standalone", px(8.)),
                ("card", px(4.)),
                ("toolbar", px(8.)),
                ("card again", px(4.)),
                ("standalone again", px(8.)),
            ]
        );
    }
}
