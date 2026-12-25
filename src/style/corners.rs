//! The corner families, and surfaces that touch the edge of the window.

use gpui::{Hsla, Pixels, div, prelude::*, px};

use crate::{Space, Theme};

/// The shape of all corners in the application. Pick one with
/// [`Theme::with_corners`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corners {
    /// No rounding at all, not even on pills. Borders and short shadows show
    /// the depth, and an accent bar marks what is selected.
    Sharp,
    /// Moderately rounded corners; the default family.
    #[default]
    Soft,
    /// Generously rounded corners.
    Round,
}

/// Every corner radius in the library comes from this scale, or follows from
/// it when a control is inside a [`Container`](crate::Container).
///
/// The radius grows with the size of the surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadiusScale {
    /// The least radius of a control inside a container.
    pub min: Pixels,
    /// Small labels such as a tooltip.
    pub chip: Pixels,
    /// Buttons, fields and other controls that stand on their own.
    pub control: Pixels,
    /// Cards, toolbars and lists.
    pub card: Pixels,
    /// Dialogs.
    pub sheet: Pixels,
    /// Pills and switches. Cards and other surfaces never use it.
    pub full: Pixels,
}

impl From<Corners> for RadiusScale {
    fn from(corners: Corners) -> Self {
        let [min, chip, control, card, sheet, full] = match corners {
            Corners::Sharp => [0.; 6],
            Corners::Soft => [4., 6., 8., 16., 24., 9999.],
            Corners::Round => [8., 10., 12., 24., 32., 9999.],
        }
        .map(px);
        Self {
            min,
            chip,
            control,
            card,
            sheet,
            full,
        }
    }
}

/// An edge of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// The top edge of the window.
    Top,
    /// The right edge of the window.
    Right,
    /// The bottom edge of the window.
    Bottom,
    /// The left edge of the window.
    Left,
}

/// Rounds the corners of `element`, except on the `touching` edges.
pub(crate) fn rounded_except<E: Styled>(element: E, radius: Pixels, touching: &[Edge]) -> E {
    let corner = |first, second| {
        if touching.contains(&first) || touching.contains(&second) {
            px(0.)
        } else {
            radius
        }
    };
    element
        .rounded_tl(corner(Edge::Top, Edge::Left))
        .rounded_tr(corner(Edge::Top, Edge::Right))
        .rounded_bl(corner(Edge::Bottom, Edge::Left))
        .rounded_br(corner(Edge::Bottom, Edge::Right))
}

/// The width of a line around cards and dialogs. Only sharp ones have it.
pub(crate) fn surface_border(theme: &Theme) -> Pixels {
    match theme.corners {
        Corners::Sharp => theme.border_width,
        Corners::Soft | Corners::Round => px(0.),
    }
}

/// Marks the selected item along one of its edges, if the theme is sharp.
pub(crate) fn accent_bar(edge: Edge, color: Hsla, theme: &Theme) -> Option<impl IntoElement> {
    (theme.corners == Corners::Sharp).then(|| {
        let bar = div().absolute().bg(color);
        match edge {
            Edge::Top => bar.top_0().left_0().w_full().h(Space::S4),
            Edge::Right => bar.top_0().right_0().h_full().w(Space::S4),
            Edge::Bottom => bar.bottom_0().left_0().w_full().h(Space::S4),
            Edge::Left => bar.top_0().left_0().h_full().w(Space::S4),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Container, Mode, Palette};

    #[test]
    fn radius_grows_with_size() {
        for corners in [Corners::Soft, Corners::Round] {
            let radius = RadiusScale::from(corners);
            let sizes = [
                radius.min,
                radius.chip,
                radius.control,
                radius.card,
                radius.sheet,
            ];
            assert!(sizes.is_sorted_by(|a, b| a < b), "{corners:?}");
        }
    }

    #[test]
    fn a_24_card_with_8_of_padding_holds_a_16_button() {
        for border_width in [px(0.), px(1.)] {
            let card = Container {
                radius: px(24.),
                padding: Space::S8.inside(border_width),
                border_width,
            };
            assert_eq!(card.inner_radius(px(4.)), px(16.));
        }
    }

    #[test]
    fn sharp_corners_are_never_rounded() {
        let theme = Theme::new(Palette::default(), Mode::Light).with_corners(Corners::Sharp);
        assert_eq!(theme.radius.full, px(0.));
        let card = Container {
            radius: theme.radius.card,
            padding: Space::S16.px(),
            border_width: theme.border_width,
        };
        assert_eq!(card.inner_radius(theme.radius.min), px(0.));
    }

    #[test]
    fn only_corners_away_from_the_edge_are_rounded() {
        for (edges, top, bottom) in [
            (&[Edge::Left, Edge::Right, Edge::Bottom][..], 0., 0.),
            (&[Edge::Bottom], 24., 0.),
        ] {
            let mut sheet = rounded_except(div(), px(24.), edges);
            let corners = &sheet.style().corner_radii;
            let [top, bottom] = [top, bottom].map(|radius| Some(px(radius).into()));
            assert_eq!((corners.top_left, corners.top_right), (top, top));
            assert_eq!(
                (corners.bottom_left, corners.bottom_right),
                (bottom, bottom)
            );
        }
    }
}
