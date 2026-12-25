//! The smallest useful application: a field, a button and a message. Run it
//! with `cargo run --example hello`.

use gpui::{App, Context, Entity, Window, WindowOptions, div, prelude::*};
use rust_ui_library::{Button, ButtonVariant, Card, Notification, Page, TextField, Tone};

struct Hello {
    name: Entity<TextField>,
}

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Page::new().child(
            Card::new().title("Hello").child(self.name.clone()).child(
                div().flex().child(
                    Button::new("greet", "Say hello")
                        .variant(ButtonVariant::Primary)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let name = this.name.read(cx).text().clone();
                            Notification::new(Tone::Success, format!("Hello, {name}"))
                                .show(window, cx);
                        })),
                ),
            ),
        )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        rust_ui_library::init(cx);
        cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| Hello {
                name: cx.new(|cx| TextField::new("Your name", window, cx).with_text("Mara")),
            })
        })
        .detach_and_log_err(cx);
    });
}
