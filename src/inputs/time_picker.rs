use std::rc::Rc;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton, Role,
    SharedString, Subscription, Window, div, prelude::*,
};
use jiff::civil::Time;

use crate::{
    Icon, TextField, TextFieldEvent, Theme,
    inputs::text_field::Embedding,
    internal::focus::Dismiss,
    internal::popup::{self, Popup, PopupItem, PopupState, Width},
};

/// Events emitted by [`TimePicker`].
pub enum TimePickerEvent {
    /// The user changed the time. Read it with [`TimePicker::value`].
    Changed,
}

/// A field for a time of the day, with a list of common times.
///
/// People can choose a time from the list or type any other. It understands
/// "9", "930", "9:30 pm" and "21:30".
///
/// It keeps its own text, so create it once and store the entity:
///
/// ```ignore
/// let start = cx.new(|cx| TimePicker::new("Start", Some(time(9, 30, 0, 0)), window, cx));
/// cx.subscribe(&start, |this, start, _: &TimePickerEvent, cx| { /* ... */ });
/// ```
pub struct TimePicker {
    field: Entity<TextField>,
    value: Option<Time>,
    /// Between the times in the list, in minutes.
    step: u16,
    has_24_hours: bool,
    popup: Entity<PopupState>,
    _subscriptions: [Subscription; 4],
}

impl EventEmitter<TimePickerEvent> for TimePicker {}

impl Focusable for TimePicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

fn parse(text: &str) -> Option<Time> {
    let text = text.trim().to_lowercase().replace('.', "");
    let is_letter = |c: char| c.is_alphabetic();
    let (numbers, half) = text.split_at(text.find(is_letter).unwrap_or(text.len()));
    let numbers = numbers.trim();
    let (hour, minute) = match numbers.split_once(':') {
        Some(parts) => parts,
        None if numbers.len() > 2 => numbers.split_at_checked(numbers.len() - 2)?,
        None => (numbers, "0"),
    };
    let hour: i8 = hour.trim().parse().ok()?;
    let minute: i8 = minute.trim().parse().ok()?;
    let hour = match half {
        "" => hour,
        "a" | "am" if (1..=12).contains(&hour) => hour % 12,
        "p" | "pm" if (1..=12).contains(&hour) => hour % 12 + 12,
        _ => return None,
    };
    Time::new(hour, minute, 0, 0).ok()
}

fn format(time: Time, has_24_hours: bool) -> String {
    let format = if has_24_hours { "%H:%M" } else { "%-I:%M %p" };
    time.strftime(format).to_string()
}

fn minutes(time: Time) -> u16 {
    time.hour() as u16 * 60 + time.minute() as u16
}

impl TimePicker {
    /// Creates a time picker labeled `label` with an optional initial `value`.
    pub fn new(
        label: impl Into<SharedString>,
        value: Option<Time>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            TextField::new(label, window, cx).embedded(Embedding {
                role: Some(Role::EditableComboBox),
                icon: Some(Icon::Clock),
                is_expanded: Some(false),
                is_bare: true,
                ..Embedding::default()
            })
        });
        let popup = cx.new(|_| PopupState::default());
        let focus = field.focus_handle(cx);
        let subscriptions = [
            cx.subscribe(&field, |this, _, _: &TextFieldEvent, cx| this.typed(cx)),
            cx.observe(&popup, |this, popup, cx| {
                let is_open = popup.read(cx).is_open;
                this.field.update(cx, |field, cx| {
                    field.embedding_mut().is_expanded = Some(is_open);
                    cx.notify();
                });
                cx.notify();
            }),
            cx.on_focus(&focus, window, |_, _, cx| cx.notify()),
            cx.on_blur(&focus, window, |this, _, cx| this.finish(cx)),
        ];
        let mut this = Self {
            field,
            value: None,
            step: 30,
            has_24_hours: false,
            popup,
            _subscriptions: subscriptions,
        };
        this.set_value(value, cx);
        this
    }

    /// The minutes between the times in the list. Without it, that is 30.
    ///
    /// # Panics
    ///
    /// Panics if `minutes` is zero.
    pub fn with_step(mut self, minutes: u16) -> Self {
        assert!(minutes > 0, "the step has to be more than zero");
        self.step = minutes;
        self
    }

    /// Writes 21:30 instead of 9:30 PM.
    pub fn with_24_hours(mut self, cx: &mut Context<Self>) -> Self {
        self.has_24_hours = true;
        self.set_value(self.value, cx);
        self
    }

    /// `None` while the field is empty, or its text isn't a time. The field
    /// shows an error for the latter.
    pub fn value(&self) -> Option<Time> {
        self.value
    }

    /// Doesn't emit an event.
    pub fn set_value(&mut self, value: Option<Time>, cx: &mut Context<Self>) {
        self.value = value;
        let has_24_hours = self.has_24_hours;
        let text = value.map_or(String::new(), |time| format(time, has_24_hours));
        let example = Time::constant(9, 30, 0, 0);
        self.field.update(cx, |field, cx| {
            field.set_placeholder(format(example, has_24_hours).into());
            field.set_text(text, cx);
            field.set_error(None, cx);
        });
        cx.notify();
    }

    fn times(&self) -> impl Iterator<Item = Time> + use<> {
        (0..24 * 60)
            .step_by(self.step.into())
            .map(|minutes| Time::constant((minutes / 60) as i8, (minutes % 60) as i8, 0, 0))
    }

    /// Lists the times, starting at the one closest to the current one.
    fn open(&mut self, cx: &mut Context<Self>) {
        let current = minutes(self.value.unwrap_or(Time::constant(9, 0, 0, 0)));
        let closest = (0u16..)
            .zip(self.times())
            .min_by_key(|(_, time)| minutes(*time).abs_diff(current))
            .map_or(0, |(index, _)| index);
        self.popup.update(cx, |popup, cx| {
            popup.open(closest.into());
            cx.notify();
        });
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        let text = self.field.read(cx).text().clone();
        self.value = parse(&text);
        self.field.update(cx, |field, cx| field.set_error(None, cx));
        if self.value.is_some() {
            self.open(cx);
        }
        cx.emit(TimePickerEvent::Changed);
        cx.notify();
    }

    /// Writes what was typed in the usual way, or says that it isn't a time.
    fn finish(&mut self, cx: &mut Context<Self>) {
        popup::close(&self.popup, cx);
        let is_empty = self.field.read(cx).text().trim().is_empty();
        if self.value.is_some() || is_empty {
            self.set_value(self.value, cx);
            return;
        }
        let example = format(Time::constant(9, 30, 0, 0), self.has_24_hours);
        self.field.update(cx, |field, cx| {
            field.set_error(Some(format!("Enter a time, such as {example}").into()), cx);
        });
        cx.notify();
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        popup::close(&self.popup, cx);
        let time = self.times().nth(index);
        if time == self.value {
            self.finish(cx);
        } else {
            self.set_value(time, cx);
            cx.emit(TimePickerEvent::Changed);
        }
    }

    fn items(&self) -> Vec<PopupItem> {
        self.times()
            .map(|time| SharedString::from(format(time, self.has_24_hours)).into())
            .collect()
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if event.keystroke.modifiers.modified() || !matches!(key, "up" | "down" | "enter") {
            return;
        }
        let PopupState {
            is_open,
            highlighted,
            ..
        } = *self.popup.read(cx);
        cx.stop_propagation();
        match (is_open, key) {
            (false, "enter") => self.finish(cx),
            (false, _) => self.open(cx),
            (true, "enter") => {
                // What was typed counts more than the closest time in the list.
                let time = self.times().nth(highlighted);
                let is_typed = self.value.is_some_and(|value| {
                    Some(value) != time
                        && self.field.read(cx).text() != &format(value, self.has_24_hours)
                });
                if is_typed {
                    self.finish(cx);
                } else {
                    self.choose(highlighted, cx);
                }
                self.field
                    .update(cx, |field, cx| field.select_text(window, cx));
            }
            (true, _) => {
                if let Some(next) = popup::item_for_key(key, highlighted, &self.items()) {
                    let time = self.times().nth(next);
                    self.set_value(time, cx);
                    self.popup.update(cx, |popup, cx| {
                        popup.highlight(next);
                        cx.notify();
                    });
                    cx.emit(TimePickerEvent::Changed);
                }
            }
        }
    }
}

impl Render for TimePicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = self.popup.read(cx).is_open;
        let list = is_open.then(|| {
            let this = cx.entity();
            Popup {
                state: self.popup.clone(),
                items: self.items(),
                selected: self.times().position(|time| Some(time) == self.value),
                width: Width::Anchor,
                role: Role::ListBox,
                item_role: Role::ListBoxOption,
                empty: SharedString::default(),
                choose: Rc::new(move |index, _, cx| {
                    this.update(cx, |this, cx| this.choose(index, cx));
                }),
            }
            .render(window, cx)
        });
        let input = div()
            .relative()
            .when(is_open, |input| input.key_context(popup::KEY_CONTEXT))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.finish(cx)))
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if !this.popup.read(cx).is_open {
                        this.open(cx);
                        this.field
                            .update(cx, |field, cx| field.select_text(window, cx));
                    }
                }),
            )
            .child(self.field.clone())
            .child(popup::track_anchor(&self.popup))
            .children(list);
        self.field.read(cx).frame(input, Theme::get(cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use jiff::civil::time;

    use super::*;
    use crate::testing::open;

    #[test]
    fn understands_the_usual_ways_to_write_a_time() {
        for (text, hour, minute) in [
            ("9", 9, 0),
            ("930", 9, 30),
            ("0930", 9, 30),
            ("9:30 PM", 21, 30),
            ("9:30p.m.", 21, 30),
            ("21:05", 21, 5),
            ("12am", 0, 0),
            ("12 pm", 12, 0),
        ] {
            assert_eq!(parse(text), Some(time(hour, minute, 0, 0)), "{text}");
        }
        for text in ["", "25", "9:75", "13 pm", "0 am", "noon", "9 o'clock"] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert_eq!(format(time(21, 5, 0, 0), false), "9:05 PM");
        assert_eq!(format(time(9, 5, 0, 0), true), "09:05");
    }

    #[gpui::test]
    fn takes_typed_times_and_times_from_the_list(cx: &mut TestAppContext) {
        let (picker, cx) = open(cx, |window, cx| {
            TimePicker::new("Start", Some(time(9, 30, 0, 0)), window, cx)
        });
        cx.simulate_keystrokes("tab");
        for (input, keys, value, text) in [
            ("2:10p", "enter", Some(time(14, 10, 0, 0)), "2:10 PM"),
            // The list opens at 2:00, the closest one.
            ("", "down down enter", Some(time(14, 30, 0, 0)), "2:30 PM"),
            ("soon", "enter", None, "soon"),
        ] {
            cx.simulate_input(input);
            cx.simulate_keystrokes(keys);
            picker.read_with(cx, |picker, cx| {
                assert_eq!(picker.value, value);
                assert_eq!(picker.field.read(cx).text(), text);
            });
        }
    }
}
