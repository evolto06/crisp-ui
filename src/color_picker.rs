use std::rc::Rc;

use gpui::{
    Context, ElementId, Entity, EventEmitter, Hsla, KeyDownEvent, MouseButton, MouseDownEvent,
    Pixels, Point, Rgba, Role, SharedString, Subscription, Window, black, div, hsla,
    linear_color_stop, linear_gradient, prelude::*, px, relative, rgb, white,
};

use crate::{
    Icon, Popover, Space, TextField, TextFieldEvent, Theme,
    drag::{DragState, MoveHandler, drag_area},
    focus::{control_focus, focus_ring, reveal_when_focused, shows_focus},
    nested::control_radius,
    popover::FieldTrigger,
};

const AREA_HEIGHT: Pixels = Space::eights(18).px();
const THUMB: Pixels = Space::S16.px();

pub enum ColorPickerEvent {
    /// The user changed the color. Read it with [`ColorPicker::color`].
    Changed,
}

/// Hue, saturation and value, which is how the panel is laid out. All of them
/// go from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hsv {
    hue: f32,
    saturation: f32,
    value: f32,
}

impl From<Hsv> for Hsla {
    fn from(color: Hsv) -> Self {
        let lightness = color.value * (1. - color.saturation / 2.);
        let room = lightness.min(1. - lightness);
        let saturation = if room > 0. {
            (color.value - lightness) / room
        } else {
            0.
        };
        hsla(color.hue, saturation, lightness, 1.)
    }
}

impl From<Hsla> for Hsv {
    fn from(color: Hsla) -> Self {
        let value = color.l + color.s * color.l.min(1. - color.l);
        Self {
            hue: color.h,
            saturation: if value > 0. {
                2. * (1. - color.l / value)
            } else {
                0.
            },
            value,
        }
    }
}

/// Such as "#2F4FE0".
pub(crate) fn to_hex(color: Hsla) -> String {
    let Rgba { r, g, b, .. } = color.into();
    let [r, g, b] = [r, g, b].map(|part| (part.clamp(0., 1.) * 255.).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Reads "#2f4fe0", "2f4fe0" and "#24e".
fn from_hex(text: &str) -> Option<Hsla> {
    let digits = text.trim().trim_start_matches('#');
    let digits = match digits.len() {
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 => digits.to_string(),
        _ => return None,
    };
    if !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    Some(rgb(u32::from_str_radix(&digits, 16).ok()?).into())
}

/// A field that opens a panel to mix a color in, or to type its code.
///
/// It keeps its own state, so create it once and store the entity:
///
/// ```ignore
/// let accent = cx.new(|cx| ColorPicker::new("Accent", rgb(0x2f4fe0), window, cx));
/// cx.subscribe(&accent, |this, accent, _: &ColorPickerEvent, cx| { /* ... */ });
/// ```
pub struct ColorPicker {
    label: SharedString,
    /// Not the color itself, because black and gray would forget their hue.
    color: Hsv,
    field: Entity<TextField>,
    presets: Vec<Hsla>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<ColorPickerEvent> for ColorPicker {}

impl ColorPicker {
    pub fn new(
        label: impl Into<SharedString>,
        color: impl Into<Hsla>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let color = color.into();
        let field = cx.new(|cx| TextField::new("Code", window, cx).with_text(to_hex(color)));
        let focus = gpui::Focusable::focus_handle(field.read(cx), cx);
        let subscriptions = [
            cx.subscribe(&field, |this, field, _: &TextFieldEvent, cx| {
                let color = from_hex(field.read(cx).text());
                let error = color
                    .is_none()
                    .then(|| "Enter a code such as #2F4FE0".into());
                field.update(cx, |field, cx| field.set_error(error, cx));
                if let Some(color) = color {
                    this.color = color.into();
                    cx.emit(ColorPickerEvent::Changed);
                    cx.notify();
                }
            }),
            // Goes back to the last color if the code isn't complete.
            cx.on_blur(&focus, window, |this, _, cx| this.show_code(cx)),
        ];
        Self {
            label: label.into(),
            color: color.into(),
            field,
            presets: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Colors to choose with one click, such as those of a brand.
    pub fn with_presets(mut self, colors: impl IntoIterator<Item = impl Into<Hsla>>) -> Self {
        self.presets = colors.into_iter().map(Into::into).collect();
        self
    }

    pub fn color(&self) -> Hsla {
        self.color.into()
    }

    /// Doesn't emit an event.
    pub fn set_color(&mut self, color: impl Into<Hsla>, cx: &mut Context<Self>) {
        self.color = color.into().into();
        self.show_code(cx);
    }

    fn show_code(&mut self, cx: &mut Context<Self>) {
        let code = to_hex(self.color());
        self.field.update(cx, |field, cx| {
            field.set_text(code, cx);
            field.set_error(None, cx);
        });
        cx.notify();
    }

    fn change(&mut self, color: Hsv, cx: &mut Context<Self>) {
        let clamp = |part: f32| part.clamp(0., 1.);
        self.color = Hsv {
            hue: clamp(color.hue),
            saturation: clamp(color.saturation),
            value: clamp(color.value),
        };
        self.show_code(cx);
        cx.emit(ColorPickerEvent::Changed);
    }

    /// The square in which the saturation goes to the right, and the value up.
    fn shades(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let color = self.color;
        let hue = Hsla::from(Hsv {
            hue: color.hue,
            saturation: 1.,
            value: 1.,
        });
        let percent = |part: f32| (part * 100.).round();
        let description = format!(
            "Saturation {}%, brightness {}%",
            percent(color.saturation),
            percent(color.value)
        );
        let position = Point::new(color.saturation, 1. - color.value);
        // Stays put while the area draws its own edge.
        let shade = |angle: f32, from: Hsla, to: Hsla| {
            div().absolute().inset_0().bg(linear_gradient(
                angle,
                linear_color_stop(from, 0.),
                linear_color_stop(to, 1.),
            ))
        };
        let radius = control_radius(cx);
        let layers = [
            shade(90., white(), white().opacity(0.)).rounded(radius),
            shade(180., black().opacity(0.), black()).rounded(radius),
        ];
        let area = div()
            .size_full()
            .relative()
            .bg(hue)
            .rounded(radius)
            .children(layers);
        self.surface(
            Surface {
                id: "shades",
                label: "Shade",
                description,
                position,
                sample: color.into(),
                radius,
            },
            area.h(AREA_HEIGHT),
            |color, position| Hsv {
                saturation: position.x,
                value: 1. - position.y,
                ..color
            },
            window,
            cx,
        )
    }

    fn hues(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let color = self.color;
        let pure = |hue: f32| hsla(hue, 1., 0.5, 1.);
        // A gradient has two colors, so this takes one for each sixth.
        let parts = (0..6).map(|index| {
            let hue = |index: i32| pure(index as f32 / 6.);
            div().flex_1().h_full().bg(linear_gradient(
                90.,
                linear_color_stop(hue(index), 0.),
                linear_color_stop(hue(index + 1), 1.),
            ))
        });
        let strip = div().flex().w_full().h(Space::S16).children(parts);
        self.surface(
            Surface {
                id: "hues",
                label: "Hue",
                description: format!("{} degrees", (color.hue * 360.).round()),
                position: Point::new(color.hue, 0.5),
                sample: pure(color.hue),
                radius: px(0.),
            },
            strip,
            |color, position| Hsv {
                hue: position.x,
                ..color
            },
            window,
            cx,
        )
    }

    /// Something with a thumb that moves in it.
    fn surface(
        &self,
        surface: Surface,
        content: gpui::Div,
        color_at: fn(Hsv, Point<f32>) -> Hsv,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = ElementId::from(surface.id);
        let focus = control_focus(&id, window, cx);
        let shows_focus = shows_focus(&focus, window);
        let state = window.use_keyed_state(id.clone(), cx, |_, _| DragState::default());
        let theme = Theme::get(cx);
        let move_to: MoveHandler = {
            let this = cx.entity();
            Rc::new(move |position, _, cx| {
                this.update(cx, |this, cx| {
                    this.change(color_at(this.color, position), cx);
                })
            })
        };
        let Point { x, y } = surface.position;
        let thumb = div()
            .absolute()
            .left(relative(x))
            .top(relative(y))
            .ml(-THUMB / 2.)
            .mt(-THUMB / 2.)
            .size(THUMB)
            .rounded(theme.radius.full)
            .border(px(2.))
            .border_color(white())
            .bg(surface.sample)
            // Shows the thumb on white too.
            .child(
                div()
                    .absolute()
                    .inset(px(-3.))
                    .rounded(theme.radius.full)
                    .border_1()
                    .border_color(black().opacity(0.6)),
            );
        div()
            .id(id)
            .role(Role::Slider)
            .aria_label(surface.label)
            .aria_value(surface.description)
            .relative()
            .flex()
            .flex_col()
            .justify_center()
            .min_h(theme.min_target)
            .track_focus(&focus)
            .child(reveal_when_focused(&focus))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, {
                let state = state.clone();
                let move_to = move_to.clone();
                move |event: &MouseDownEvent, window, cx| {
                    state.update(cx, |state, _| state.is_dragging = true);
                    let position = state.read(cx).fraction(event.position);
                    move_to(position, window, cx);
                    window.refresh();
                }
            })
            .on_key_down({
                let move_to = move_to.clone();
                move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let step = 0.01;
                    let (dx, dy) = match event.keystroke.key.as_str() {
                        "left" => (-step, 0.),
                        "right" => (step, 0.),
                        "up" => (0., -step),
                        "down" => (0., step),
                        "pageup" => (step * 10., 0.),
                        "pagedown" => (-step * 10., 0.),
                        _ => return,
                    };
                    cx.stop_propagation();
                    move_to(Point::new(x + dx, y + dy), window, cx);
                }
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(content)
                    .child(drag_area(state, move_to))
                    .child(thumb)
                    .when(shows_focus, |area| {
                        area.child(focus_ring(surface.radius, px(0.), theme))
                    }),
            )
    }
}

struct Surface {
    id: &'static str,
    label: &'static str,
    description: String,
    position: Point<f32>,
    /// The color of the thumb.
    sample: Hsla,
    radius: Pixels,
}

impl Render for ColorPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shades = self.shades(window, cx).into_any_element();
        let hues = self.hues(window, cx).into_any_element();
        let color = self.color();
        let presets: Vec<_> = self
            .presets
            .iter()
            .enumerate()
            .map(|(index, preset)| {
                let preset = *preset;
                let id = ElementId::from(("preset", index));
                let focus = control_focus(&id, window, cx);
                let shows_focus = shows_focus(&focus, window);
                let radius = control_radius(cx);
                let theme = Theme::get(cx);
                let hover = theme.hover;
                div()
                    .id(id)
                    .role(Role::Button)
                    .aria_label(to_hex(preset))
                    .aria_selected(to_hex(preset) == to_hex(color))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(theme.min_target)
                    .rounded(radius)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .track_focus(&focus)
                    .child(reveal_when_focused(&focus))
                    .on_click(cx.listener(move |this, _, _, cx| this.change(preset.into(), cx)))
                    .child(
                        div()
                            .size(Space::S24)
                            .rounded(theme.radius.min)
                            .border(theme.border_width)
                            .border_color(theme.control_border)
                            .bg(preset),
                    )
                    .when(shows_focus, |preset| {
                        preset.child(focus_ring(radius, px(0.), theme))
                    })
            })
            .collect();
        Popover::new(("color", cx.entity_id()), self.label.clone())
            .field(FieldTrigger {
                value: to_hex(color).into(),
                is_placeholder: false,
                swatch: Some(color),
                icon: Icon::ChevronDown,
            })
            .child(shades)
            // The thumb reaches the ends of the strip.
            .child(div().px(THUMB / 2.).child(hues))
            .child(self.field.clone())
            .when(!presets.is_empty(), |panel| {
                panel.child(div().flex().flex_wrap().children(presets))
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    #[test]
    fn colors_survive_the_round_trip() {
        for code in [
            "#2F4FE0", "#000000", "#FFFFFF", "#808080", "#FF0000", "#0B7A75",
        ] {
            let color = from_hex(code).unwrap();
            assert_eq!(to_hex(Hsv::from(color).into()), code);
        }
        assert_eq!(from_hex("24e"), from_hex("#2244EE"));
        for text in ["", "#12", "#12345g", "1234567", "éé"] {
            assert_eq!(from_hex(text), None, "{text}");
        }
    }

    #[gpui::test]
    fn gray_keeps_its_hue_and_wrong_codes_are_ignored(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (picker, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            ColorPicker::new("Accent", rgb(0x0000ff), window, cx)
        });
        picker.update(cx, |picker, cx| {
            let blue = picker.color;
            picker.change(Hsv { value: 0., ..blue }, cx);
            assert_eq!(to_hex(picker.color()), "#000000");
            picker.change(
                Hsv {
                    value: 1.,
                    ..picker.color
                },
                cx,
            );
            assert_eq!(to_hex(picker.color()), "#0000FF");
        });
        // The shades, the hues, and then the code.
        cx.simulate_keystrokes("tab");
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("tab left left tab tab");
        cx.simulate_input("#zz");
        let code =
            |cx: &mut gpui::VisualTestContext| picker.read_with(cx, |p, _| to_hex(p.color()));
        assert_eq!(code(cx), "#0505FF");
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("0b7a75");
        assert_eq!(code(cx), "#0B7A75");
    }
}
