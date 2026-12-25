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
