//! States that GPUI 0.3 has no method for, but that screen readers understand.

use gpui::{
    A11ySubtreeBuilder, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    LayoutId, Pixels, Role, Window, accesskit::Node,
};

/// Lets `describe` add to what screen readers learn about `element`. In every
/// other way, the result is the same as `element`.
pub(crate) fn accessible<E: Element, F: Fn(&mut Node) + 'static>(
    element: E,
    describe: F,
) -> Accessible<E, F> {
    Accessible { element, describe }
}

pub(crate) struct Accessible<E, F> {
    element: E,
    describe: F,
}

impl<E: Element, F: Fn(&mut Node) + 'static> Element for Accessible<E, F> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.element.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.element.source_location()
    }

    fn a11y_role(&self) -> Option<Role> {
        self.element.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut Node) {
        self.element.write_a11y_info(node);
        (self.describe)(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.element.a11y_synthetic_children(prepaint, builder);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.element.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.element
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.element.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use gpui::{div, prelude::*};

    use super::*;

    #[test]
    fn states_are_reported_with_the_name() {
        let button = accessible(
            div().id("save").role(Role::Button).aria_label("Save"),
            |node| {
                node.set_disabled();
                node.set_busy();
            },
        );
        assert_eq!(button.a11y_role(), Some(Role::Button));
        let mut node = Node::new(Role::Button);
        button.write_a11y_info(&mut node);
        assert_eq!(node.label(), Some("Save"));
        assert!(node.is_disabled() && node.is_busy());
    }
}
