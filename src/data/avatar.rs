use gpui::{
    App, FontWeight, ImageSource, Pixels, Role, SharedString, Window, div, img, prelude::*, px,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{Space, Theme, Tone};

/// A picture of a person or character, or their initials without one.
#[derive(IntoElement)]
pub struct Avatar {
    name: SharedString,
    image: Option<ImageSource>,
    size: Space,
}

impl Avatar {
    /// `name` is where the initials come from, and what a screen reader reads.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            image: None,
            size: Space::eights(5),
        }
    }

    /// The initials show until the image has loaded, and if it can't be.
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// The width and height. Without it, that is 40.
    pub fn size(mut self, size: Space) -> Self {
        self.size = size;
        self
    }
}

/// The first letters of the first and last word.
fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next();
    [first, words.next_back()]
        .into_iter()
        .flatten()
        .filter_map(|word| word.graphemes(true).next())
        .collect::<String>()
        .to_uppercase()
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let colors = theme.tone(Tone::Accent);
        let size: Pixels = self.size.px();
        div()
            .id(self.name.clone())
            .role(Role::Image)
            .aria_label(self.name.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(size)
            // An avatar is a circle with any family of corners.
            .rounded_full()
            .border(theme.border_width)
            .border_color(colors.border)
            .bg(colors.background)
            .text_color(colors.text)
            .text_size((size * 0.375).max(px(10.)))
            .line_height(size)
            .font_weight(FontWeight::SEMIBOLD)
            .child(initials(&self.name))
            .when_some(self.image, |avatar, image| {
                // This covers the initials once it is there.
                avatar.child(
                    img(image)
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .rounded_full(),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_are_from_the_first_and_last_word() {
        assert_eq!(initials("Andrea Pendleton"), "AP");
        assert_eq!(initials("Jeanne d'Arc (Alter)"), "J(");
        assert_eq!(initials("gilbert"), "G");
        assert_eq!(initials(""), "");
    }
}
