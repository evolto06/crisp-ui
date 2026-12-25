//! The spacing scale. All spacing in the library comes from it.

use gpui::{AbsoluteLength, DefiniteLength, Length, Pixels, px};

/// A distance on the spacing grid: 4 pixels, or a multiple of 8.
///
/// GPUI's own methods take it too, as in `div().p(Space::S16)`.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Space(Pixels);

impl Space {
    /// Inside small things, such as a tooltip or the track of a switch.
    pub const S4: Self = Self(px(4.));
    /// Between things that belong together, such as a label and its field.
    pub const S8: Self = Self(px(8.));
    /// Between neighbors, such as two fields side by side.
    pub const S16: Self = Self(px(16.));
    /// Around the content of a card, and between the groups in it.
    pub const S24: Self = Self(px(24.));
    /// Between sections.
    pub const S32: Self = Self(px(32.));

    /// `steps` times 8 pixels.
    pub const fn eights(steps: u16) -> Self {
        Self(px(steps as f32 * 8.))
    }

    /// The step closest to `distance`. Halfway between two, it's the smaller.
    pub fn nearest(distance: Pixels) -> Self {
        if distance <= px(6.) {
            return Self::S4;
        }
        let steps = (distance / px(8.) - 0.5).ceil().max(1.);
        Self(px(8.) * steps)
    }

    /// The smallest step that `length` fits in.
    pub fn fitting(length: Pixels) -> Self {
        if length <= px(4.) {
            return Self::S4;
        }
        Self(px(8.) * (length / px(8.)).ceil())
    }

    pub const fn px(self) -> Pixels {
        self.0
    }

    /// Padding that puts the content this far from the outer edge of a border.
    /// GPUI adds padding inside the border, which would be one pixel too far.
    pub(crate) fn inside(self, border_width: Pixels) -> Pixels {
        (self.0 - border_width).max(px(0.))
    }
}

impl From<Space> for Pixels {
    fn from(space: Space) -> Self {
        space.0
    }
}

impl From<Space> for AbsoluteLength {
    fn from(space: Space) -> Self {
        space.0.into()
    }
}

impl From<Space> for DefiniteLength {
    fn from(space: Space) -> Self {
        space.0.into()
    }
}

impl From<Space> for Length {
    fn from(space: Space) -> Self {
        space.0.into()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Entity, Render, TestAppContext, Window, div, prelude::*, size};

    use super::*;
    use crate::{
        Button, Card, Checkbox, Corners, Mode, Palette, SegmentedControl, Select, Switch,
        TextField, Theme, Toolbar,
    };

    #[test]
    fn every_length_snaps_to_the_grid() {
        for (length, nearest, fitting) in [
            (0., 4., 4.),
            (5., 4., 8.),
            (7., 8., 8.),
            (12., 8., 16.),
            (12.5, 16., 16.),
            (21., 24., 24.),
        ] {
            assert_eq!(Space::nearest(px(length)).px(), px(nearest), "{length}");
            assert_eq!(Space::fitting(px(length)).px(), px(fitting), "{length}");
        }
    }

    struct TestView(Entity<TextField>);

    impl Render for TestView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let theme = Theme::get(cx);
            let item = |name: &'static str, child: gpui::AnyElement| {
                div()
                    .flex()
                    .debug_selector(move || name.into())
                    .child(child)
            };
            let button = |id: &'static str| Button::new(id, "Save");
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_start()
                .text_size(theme.body.size)
                .line_height(theme.body.line_height)
                .child(item("button", button("a").into_any_element()))
                .child(item("field", self.0.clone().into_any_element()))
                .child(item(
                    "select",
                    Select::new("select", "Color", ["Silver"], 0).into_any_element(),
                ))
                .child(item(
                    "checkbox",
                    Checkbox::new("checkbox", "Critical", true).into_any_element(),
                ))
                .child(item(
                    "switch",
                    Switch::new("switch", "Advantage", true).into_any_element(),
                ))
                .child(item(
                    "segments",
                    SegmentedControl::new("segments", "Mode", ["Light", "Dark"], 0)
                        .into_any_element(),
                ))
                .child(item(
                    "card",
                    Card::new().child(button("b")).into_any_element(),
                ))
                .child(item(
                    "toolbar",
                    Toolbar::new("toolbar", "Tools")
                        .child(button("c"))
                        .into_any_element(),
                ))
        }
    }

    #[gpui::test]
    fn components_are_as_high_as_the_grid_says(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            TestView(cx.new(|cx| TextField::new("Attack", window, cx).with_hint("Percent")))
        });
        cx.simulate_resize(size(px(1000.), px(1000.)));
        for corners in [Corners::Soft, Corners::Round, Corners::Sharp] {
            let theme = Theme::new(Palette::default(), Mode::Light).with_corners(corners);
            let card_padding: f32 = theme.padding.card.px().into();
            cx.update(|_, cx| theme.apply(cx));
            cx.run_until_parked();
            for (name, height) in [
                ("button", 40.),
                // Label, gap, field, gap, hint.
                ("field", 24. + 8. + 40. + 8. + 16.),
                ("select", 24. + 8. + 40.),
                ("checkbox", 40.),
                ("switch", 40.),
                ("segments", 4. + 40. + 4.),
                ("card", card_padding + 40. + card_padding),
                ("toolbar", 8. + 40. + 8.),
            ] {
                let bounds = cx.debug_bounds(name).unwrap();
                assert_eq!(bounds.size.height, px(height), "{name}, {corners:?}");
            }
        }
    }
}
