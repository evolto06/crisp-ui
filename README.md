# Crisp UI

A desktop UI library in pure Rust, built on [GPUI](https://gpui.rs) 0.3. No web view, HTML, CSS or JavaScript. It has the parts that most desktop applications need: inputs, navigation, data, charts, feedback and layouts, all drawn from one theme.

![The charts page of the gallery](docs/images/gallery.png)

| | |
| --- | --- |
| ![A shop dashboard with numbers and charts](docs/images/dashboard.png) | ![A mail application with two panels](docs/images/mail.png) |
| ![A settings window with a form](docs/images/settings.png) | ![The theme editor with teal colors](docs/images/theme-editor.png) |

The same components in the dark mode with sharp corners:

![The data page of the gallery, dark and with sharp corners](docs/images/gallery-sharp-dark.png)

## State of the project

This is an early version, and names can still change. Most of the testing was on Linux. On Windows, the gallery and the mail example build and draw correctly, but not every control has been used there yet. macOS and screen readers haven't been tried.

## Start

Add these to the `Cargo.toml` of your application:

```toml
[dependencies]
crisp-ui = { git = "https://github.com/evolto06/crisp-ui" }
gpui = { version = "0.3.0", default-features = false }
gpui_platform = { version = "0.3.0", features = ["font-kit", "wayland", "x11"] }
```

This is a whole application, which is also in `examples/hello.rs`:

```rust
use crisp_ui::{Button, ButtonVariant, Card, Notification, Page, TextField, Tone};
use gpui::{App, Context, Entity, Window, WindowOptions, div, prelude::*};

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
        crisp_ui::init(cx);
        cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| Hello {
                name: cx.new(|cx| TextField::new("Your name", window, cx).with_text("Mara")),
            })
        })
        .detach_and_log_err(cx);
    });
}
```

## Run the examples

```sh
git clone https://github.com/evolto06/crisp-ui
cd crisp-ui
cargo run --example gallery     # every component, and the theme editor
cargo run --example hello       # the application above
cargo run --example settings    # a settings window with forms
cargo run --example dashboard   # numbers, charts and a table
cargo run --example mail        # its own title bar, and panels that resize
cargo run --example calculator  # a small calculator
cargo run --example buttons     # every state of a button
```

On Windows this needs:

- the latest stable Rust with the MSVC toolchain (`rustup update stable`)
- Visual Studio Build Tools with the "Desktop development with C++" workload and a Windows 10 or 11 SDK
- a graphics card and driver that support Direct3D 11

## Code examples

These go in the `render` of a view, or in functions that it calls. `this` is the view.

### A form

Fields with text keep it themselves. Create them once, and store the entity in the view:

```rust
let email =
    cx.new(|cx| TextField::new("Email", window, cx).with_hint("Only used to sign in"));
cx.subscribe(&email, |_, email, event, cx| {
    if matches!(event, TextFieldEvent::Changed) {
        email.update(cx, |email, cx| email.set_error(None, cx));
    }
})
.detach();
```

The other controls are drawn from your state and tell you about a change:

```rust
Columns::new(px(256.))
    .gap(Space::S24)
    .child(self.email.clone())
    .child(
        Select::new("plan", "Plan", ["Free", "Team", "Business"], self.plan).on_change(
            cx.processor(|this: &mut Self, plan, _, cx| {
                this.plan = plan;
                cx.notify();
            }),
        ),
    )
    .child(
        DatePicker::new("start", "First day", self.date).on_change(cx.processor(
            |this: &mut Self, date, _, cx| {
                this.date = Some(date);
                cx.notify();
            },
        )),
    )
```

### A table

```rust
let rows = [("Aster Books", "$120"), ("Birch Studio", "$8,039")];
let columns = [
    TableColumn::new("Customer"),
    TableColumn::new("Amount").width(px(104.)).numeric(),
];
Table::new(
    "invoices",
    "Invoices",
    columns,
    rows.len(),
    move |row, column, _, _| {
        if column == 0 {
            rows[row].0
        } else {
            rows[row].1
        }
    },
)
.selected(self.row)
.on_select(cx.processor(|this: &mut Self, row, _, cx| {
    this.row = Some(row);
    cx.notify();
}))
```

### A chart

```rust
Card::new().title("Income").child(
    BarChart::new("income", "Income by quarter", ["Q1", "Q2", "Q3", "Q4"])
        .series("Products", [42., 51., 48., 66.])
        .series("Services", [18., 22., 27., 31.])
        .format(|value| format!("${value}K")),
)
```

### A dialog

It is open for as long as you draw it, for example with `page.when(self.confirming, |page| page.child(self.dialog(cx)))`:

```rust
let this = cx.entity();
let close = move |_: &mut Window, cx: &mut App| {
    this.update(cx, |this, cx| {
        this.confirming = false;
        cx.notify();
    })
};
Dialog::new("confirm", "Delete this file?", close.clone())
    .child("You can't undo this.")
    .action(Button::new("keep", "Keep file").on_click({
        let close = close.clone();
        move |_, window, cx| close(window, cx)
    }))
    .action(
        Button::new("delete", "Delete file")
            .variant(ButtonVariant::Danger)
            .on_click(move |_, window, cx| close(window, cx)),
    )
```

### A message in the corner

```rust
Notification::new(Tone::Success, "File saved")
    .description("Garden plan, version 4")
    .show(window, cx);
```

## Change the colors

Components have no colors of their own. A designer sets a few base colors in a `Palette`, and the theme works out every shade from them: hover and pressed states, borders, shadows, text, and the light and dark versions.

```rust
let palette = Palette {
    accent: rgb(0x0b7a75).into(),  // main buttons, selections, focus ring
    neutral: rgb(0x55717a).into(), // tint of backgrounds, borders and text
    danger: rgb(0xc8322b).into(),  // destructive actions and errors
    ..Palette::default()           // success and warning
};
Theme::new(palette, Mode::Light).apply(cx);
```

`apply` can be called at any time and redraws every window. Text, the outlines of controls and the focus ring keep a contrast of at least 4.5 to 1 for any palette, also on disabled controls. To do that, the theme may draw a base color slightly lighter or darker than you set it. The thin lines around toolbars and lists are decoration, and lighter.

`ThemeEditor` changes the running application while you look at it: base colors, light or dark, and the corners. Its button copies the result as Rust code. The gallery has it on the Theme page. It makes the theme anew, so values that you set as below go back to their defaults.

To change one value everywhere, set it on the theme before applying it:

```rust
let mut theme = Theme::new(palette, Mode::Light);
theme.radius.control = px(6.);
theme.button.font_size = px(16.);
theme.apply(cx);
```

## Spacing

All spacing is a `Space`: 4 pixels, or a multiple of 8. It can't hold anything else, and it goes wherever GPUI takes a length.

```rust
div().p(Space::S24).gap(Space::S8)
```

| Step | Use |
| --- | --- |
| `S4` | inside small things, such as a tooltip |
| `S8` | between a label and its field, and between buttons |
| `S16` | between neighbors, such as two fields side by side |
| `S24` | around the content of a card, and between the groups in it |
| `S32` | between sections |
| `Space::eights(n)` | larger steps |

Line heights are on the grid too, so everything below a text stays on it. Spacing next to a border is measured from the border's outer edge. Border widths, the focus ring, font sizes and shadows aren't spacing and don't snap.

## Corners

One setting picks the family of corners for the whole application. Soft is the default.

```rust
Theme::new(palette, mode).with_corners(Corners::Sharp).apply(cx);
```

| | Tooltip | Field, button | Card, toolbar, list | Dialog |
| --- | --- | --- | --- | --- |
| `Soft` | 6 | 8 | 16 | 24 |
| `Round` | 10 | 12 | 24 | 32 |
| `Sharp` | 0 | 0 | 0 | 0 |

For soft and round corners:

- The radius grows with the size of the surface.
- Inside a container, the inner radius is the outer radius minus the distance between the two edges, but at least 4 (`Soft`) or 8 (`Round`). A 24 card with 8 of padding holds a 16 button.
- Only buttons, tags, switches and thin bars such as a scrollbar can be pills.
- Corners that touch the edge of the window are square: `Card::new().touching(Edge::Left)`. In a narrow window, a `Dialog` becomes a sheet along the bottom, with only its top corners rounded.

For sharp corners:

- Every corner is square, also on pills, switches and focus rings. Only what is a circle by nature stays round: a radio button, an avatar and the loading spinner.
- Size shows in the padding: 8 in a field, 16 in a card, 24 in a dialog.
- Thin borders and short shadows show the depth.
- A bar of 4 pixels in the accent color marks what is selected, and nothing else.

## Buttons

Every measure comes from the theme: `theme.button`, `theme.radius`, `theme.focus_ring_size` and `theme.min_target`.

- The padding is 0.75 of the font size above and below the label, snapped to the spacing grid, and twice that beside it. At 14 pixels that makes 8 and 16.
- A button is never smaller than 40 by 40 pixels.
- `ButtonShape::Pill` has fully round ends.
- In a `Card`, `Dialog` or `Toolbar`, the corners run parallel to the container's: `max(theme.radius.min, container radius - padding - border width)`. This also applies to pills. For a container that you draw yourself, wrap its content in `nested(Container { .. }, content)`.
- States: default, hover, pressed, keyboard focus, `disabled(true)` and `loading(true)`. A loading button keeps its size and the focus, and ignores clicks.
- Screen readers get the role, the label, the description, and whether the button is disabled or busy.

## Use the components

Call `crisp_ui::init(cx)` once at startup, then use the components in any GPUI view:

```rust
Button::new("save", "Save")
    .variant(ButtonVariant::Primary)
    .on_click(|_event, _window, _cx| println!("saved"))
```

Inputs:

- `Button`: primary, secondary, danger and ghost, with an optional `Icon`. `icon_only()` shows the label as a tooltip.
- `TextField`: text with a visible label, a hint and an error message. `with_rows(3)` makes it a text area. Supports selection, the clipboard, undo, and input methods such as a Japanese keyboard.
- `NumberInput`: a number with a minimum, a maximum and a step. The arrow keys and the buttons change it.
- `Slider`: a number that doesn't have to be exact.
- `Select`: a dropdown. `Combobox`: a dropdown with a search field, for long lists.
- `Checkbox`: an option in a form. `Switch`: a setting that takes effect at once.
- `DatePicker`: a date from a calendar, with an earliest and a latest day. `Calendar` is the same without the field. `TimePicker`: a time from a list, or typed, such as `930` or `9:30 pm`. Both use the types of [jiff](https://docs.rs/jiff), which is at `crisp_ui::jiff`.
- `ColorPicker`: a color from an area, a code such as `#0B7A75`, or your own set.
- `FileDrop`: an area to drop files on, with a button that opens the file dialog.
- `RadioGroup`: one choice, with room for a description of each. `SegmentedControl`: one choice from a few short words.

Navigation:

- `Sidebar`: the pages of an application. In a narrow window it moves behind a menu button.
- `TitleBar`: a title bar in the colors of the theme, in place of the system's. Open the window with `TitleBar::window_options`.
- `Tabs`: the parts of a page. `Accordion`: parts that open and close below each other.
- `Tree`: folders and files, or anything else with levels.
- `Stepper`: the steps of a longer task. `Pagination`: the pages of a long list.
- `CommandPalette`: a search field for every action of the application. Open it with a shortcut such as Ctrl+K.
- `Breadcrumbs`: where a page is, with links to the pages above it.
- `Menu`: a button with a list of actions. `ContextMenu`: the same list on a right-click. People can't see that it is there, so offer the same actions elsewhere too.

Data:

- `Table`: sorts and selects rows, and draws only the rows in view, so thousands are fine. `TableColumn::optional()` leaves a column out in a narrow window.
- `List`: items with a title, a description, and something before and after them.
- `Tag`: a short status. `Avatar`: the initials of a name, or a picture.
- `Progress`: how far something is, or only that it is busy. `Skeleton`: the outline of content that is still loading.

Charts:

- `BarChart`: side by side, or `stacked()`. `LineChart`: lines, or `area()`. `DonutChart`: the parts of a whole.
- `Stat`: one number, how it changed, and a small line of what came before. `Sparkline` is only that line.

Series get the colors of `theme.series`, which follow the accent color and stay apart from each other, also for most people who are color-blind. The first eight series get different colors, so put the rest together as "Other". The mouse or the arrow keys show the exact values.

Feedback:

- `Notification`: a message in the corner, shown with `Notification::new(Tone::Success, "File saved").show(window, cx)`. It needs a `Page` in the window.
- `Alert`: a message that stays in the page.
- `Dialog`: a panel above the window for something the user has to deal with first. `first_focus` puts the keyboard in one of its fields. `Popover`: a small panel below a button.
- `EmptyState`: what to do when there is nothing to show yet.

Surfaces: `Card`, with an optional `title`, `Toolbar`, and `ScrollArea`, which scrolls to controls that are reached with Tab.

`TextField`, `NumberInput`, `Combobox`, `TimePicker` and `ColorPicker` keep their own text, so create them with `cx.new` and subscribe to their events. `CommandPalette` and `ThemeEditor` are made with `cx.new` too. The others are drawn from your state, and tell you about a change with `on_change` or `on_click`. All of them work with the keyboard.

When no control has the focus, GPUI sends a shortcut only to handlers of the whole application. Register those with `App::on_action`, as the gallery does for Ctrl+K.

## Layouts that adapt

- `Page`: the root of a window, with a margin that suits its width and a `ScrollArea` around the content. `edge_to_edge()` leaves both out, for a window made of a title bar and panels.
- `Columns`: equal columns, as many as fit. `Columns::new(px(200.))` never makes a column narrower than 200 pixels while there is room for it.
- `Split`: a main area with a narrower one beside it, which moves below when there isn't room.
- `SplitPanels`: two areas with a line between them that the user can drag, or move with the arrow keys.
- `Breakpoint::of(window)`: compact, medium or expanded, for bigger changes to a screen.

`Columns` and `Split` respond to the space they are given, not to the window, so they also work inside a card or a side panel.

## Files

- `src/lib.rs`: public exports and `init`, which sets the default theme, loads the font and makes Tab move the keyboard focus.
- `src/style/`: palette, theme, color math, spacing scale, corner families, icons, nested corners and the theme editor.
- `src/layout/`: `Page`, `Columns`, `Split`, `Card`, `ScrollArea`, `SplitPanels` and `Toolbar`.
- `src/inputs/`, `src/navigation/`, `src/data/`, `src/charts/`, `src/feedback/`: components grouped by category.
- `src/internal/`: private primitives shared by components (focus, popups, modals, drag, accessibility, text layout and tooltips).
- `examples/gallery/`: every component, split into one module per page.
- `examples/hello.rs`: the smallest useful application.
- `examples/settings.rs`, `examples/dashboard.rs`, `examples/mail.rs`: small applications of different kinds, with made-up data.
- `examples/calculator.rs`: a small calculator that can be recolored while it runs.
- `examples/buttons.rs`: every kind and state of a button.
- `assets/fonts`: IBM Plex Sans, under the SIL Open Font License in the same folder.

Run the tests with `cargo test`.

## License

No license has been chosen yet, so all rights are reserved for now. The bundled font, IBM Plex Sans, is under the SIL Open Font License.
