use std::{ops::RangeInclusive, rc::Rc};

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, Role, SharedString,
    Subscription, Window, div, prelude::*,
};

use crate::{Button, Icon, Space, TextField, TextFieldEvent, Theme, number, text_field::Embedding};

pub enum NumberInputEvent {
    /// The user changed the number. Read it with [`NumberInput::value`].
    Changed,
}

/// A field for a number, with buttons that make it smaller or larger.
///
/// The Up and Down keys change it by one step, and Page Up and Page Down by
/// ten. Commas are ignored, so people can paste "11,221".
///
/// It keeps its own text, so create it once and store the entity:
///
/// ```ignore
/// let attack = cx.new(|cx| NumberInput::new("Attack", 11221., 0.0..=100_000., window, cx));
/// cx.subscribe(&attack, |this, input, _: &NumberInputEvent, cx| { /* ... */ });
/// ```
pub struct NumberInput {
    field: Entity<TextField>,
    label: SharedString,
    value: Option<f64>,
    range: RangeInclusive<f64>,
    step: f64,
    _subscription: Subscription,
}

impl EventEmitter<NumberInputEvent> for NumberInput {}

impl Focusable for NumberInput {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl NumberInput {
    pub fn new(
        label: impl Into<SharedString>,
        value: f64,
        range: RangeInclusive<f64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let label = label.into();
        let this = cx.weak_entity();
        let on_step = Rc::new(move |steps, cx: &mut App| {
            // An error means the input no longer exists.
            this.update(cx, |this, cx| this.change_by(steps, cx)).ok();
        });
        let field = cx.new(|cx| {
            TextField::new(label.clone(), window, cx).embedded(Embedding {
                role: Some(Role::SpinButton),
                on_step: Some(on_step),
                is_bare: true,
                ..Embedding::default()
            })
        });
        let subscription = cx.subscribe(&field, |this, field, _: &TextFieldEvent, cx| {
            this.value = this.parse(field.read(cx).text());
            this.value_changed(cx);
            cx.emit(NumberInputEvent::Changed);
        });
        let mut this = Self {
            field,
            label,
            value: None,
            range,
            step: 1.,
            _subscription: subscription,
        };
        this.set_value(value, cx);
        this
    }

    /// How much the buttons and arrow keys change the number. Without it, that
    /// is 1. It also sets how many decimals they write.
    pub fn with_step(mut self, step: f64, cx: &mut Context<Self>) -> Self {
        assert!(step > 0., "the step has to be more than zero");
        self.step = step;
        if let Some(value) = self.value {
            self.set_value(value, cx);
        }
        self
    }

    /// Help that stays visible below the field, such as the unit.
    pub fn with_hint(self, hint: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        self.field
            .update(cx, |field, _| field.set_hint(hint.into()));
        self
    }

    /// `None` while the text isn't a number in the range. The field shows an
    /// error then.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Doesn't emit an event.
    pub fn set_value(&mut self, value: f64, cx: &mut Context<Self>) {
        let value = value.max(*self.range.start()).min(*self.range.end());
        self.value = Some(value);
        let text = number::format(value, self.step);
        self.field.update(cx, |field, cx| field.set_text(text, cx));
        self.value_changed(cx);
    }

    fn parse(&self, text: &str) -> Option<f64> {
        let number: f64 = text.trim().replace(',', "").parse().ok()?;
        self.range.contains(&number).then_some(number)
    }

    fn value_changed(&mut self, cx: &mut Context<Self>) {
        let [min, max] = [self.range.start(), self.range.end()];
        let error = self.value.is_none().then(|| {
            let [min, max] = [min, max].map(|limit| number::format(*limit, self.step));
            format!("Enter a number from {min} to {max}").into()
        });
        let number = self.value.map(|value| [value, *min, *max, self.step]);
        self.field.update(cx, |field, cx| {
            field.embedding_mut().number = number;
            field.set_error(error, cx);
        });
        cx.notify();
    }

    fn change_by(&mut self, steps: f64, cx: &mut Context<Self>) {
        let limits = [*self.range.start(), *self.range.end()];
        // Without a valid number, start at zero, or as close to it as possible.
        let value = self.value.unwrap_or(0.).max(limits[0]).min(limits[1]);
        let next = (value + steps * self.step).max(limits[0]).min(limits[1]);
        if self.value != Some(next) {
            self.set_value(next, cx);
            cx.emit(NumberInputEvent::Changed);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let steps = match event.keystroke.key.as_str() {
            "up" => 1.,
            "down" => -1.,
            "pageup" => 10.,
            "pagedown" => -10.,
            _ => return,
        };
        cx.stop_propagation();
        self.change_by(steps, cx);
    }
}

impl Render for NumberInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, icon, steps: f64, limit: f64| {
            let verb = if steps < 0. { "Decrease" } else { "Increase" };
            Button::new(id, format!("{verb} {}", self.label))
                .icon(icon)
                .icon_only()
                // The arrow keys do the same.
                .skip_tab()
                .disabled(self.value == Some(limit))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.field.focus_handle(cx).focus(window, cx);
                    this.change_by(steps, cx);
                }))
        };
        let input = div()
            .id("number")
            .flex()
            .gap(Space::S4)
            .on_key_down(cx.listener(Self::key_down))
            .child(div().flex_1().min_w_0().child(self.field.clone()))
            .child(button("less", Icon::Minus, -1., *self.range.start()))
            .child(button("more", Icon::Plus, 1., *self.range.end()));
        self.field.read(cx).frame(input, Theme::get(cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    #[gpui::test]
    fn keys_and_typing_change_the_number(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (input, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            NumberInput::new("Buff", 0.5, 0.0..=2., window, cx).with_step(0.1, cx)
        });
        cx.update(|window, cx| input.focus_handle(cx).focus(window, cx));
        let value = |cx: &mut gpui::VisualTestContext| input.read_with(cx, |input, _| input.value);

        cx.simulate_keystrokes("up up");
        assert_eq!(value(cx), Some(0.7));
        cx.simulate_keystrokes("pageup pageup");
        assert_eq!(value(cx), Some(2.));
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("1.25");
        assert_eq!(value(cx), Some(1.25));
        cx.simulate_input("x");
        assert_eq!(value(cx), None);
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("3");
        assert_eq!(value(cx), None);
        cx.simulate_keystrokes("down");
        assert_eq!(value(cx), Some(0.));
    }
}
