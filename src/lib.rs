//! A desktop UI library built on [GPUI](https://gpui.rs).
//!
//! Call [`init`] once when the application starts, then use the components in
//! any GPUI view. `examples/gallery/` shows every component, and
//! `examples/settings.rs`, `examples/dashboard.rs` and `examples/mail.rs` are
//! small applications.

#![warn(missing_docs)]

mod charts;
mod data;
mod feedback;
mod inputs;
mod internal;
mod layout;
mod navigation;
mod style;

#[cfg(test)]
use internal::testing;

pub use charts::{BarChart, DonutChart, LineChart, Sparkline, Stat};
pub use data::{Avatar, List, ListItem, Progress, Skeleton, SortOrder, Table, TableColumn, Tag};
pub use feedback::{Alert, Dialog, EmptyState, Notification, Popover};
pub use inputs::{
    Button, ButtonShape, ButtonVariant, Calendar, Checkbox, ColorPicker, ColorPickerEvent,
    Combobox, ComboboxEvent, DatePicker, FileDrop, NumberInput, NumberInputEvent, RadioGroup,
    SegmentedControl, Select, Slider, Switch, TextField, TextFieldEvent, TimePicker,
    TimePickerEvent,
};
pub use layout::{Breakpoint, Card, Columns, Page, ScrollArea, Split, SplitPanels, Toolbar};
pub use navigation::{
    Accordion, AccordionItem, Breadcrumbs, Command, CommandPalette, ContextMenu, Menu, MenuItem,
    Pagination, Sidebar, Stepper, Tabs, TitleBar, Tree, TreeItem,
};
pub use style::{
    ButtonTokens, Container, Corners, Edge, Fill, FocusRing, Icon, Mode, Nested, Palette,
    RadiusScale, Space, SurfacePadding, TextStyle, Theme, ThemeEditor, Tone, ToneColors, nested,
};

/// Dates and times, as [`DatePicker`] and [`TimePicker`] use them.
pub use jiff;

use std::borrow::Cow;

use gpui::App;

/// Sets the default theme in the system's light or dark mode, loads its font,
/// and makes Tab and Shift+Tab move the keyboard focus.
///
/// # Panics
///
/// Panics if the bundled IBM Plex Sans font files fail to register with GPUI's
/// text system.
pub fn init(cx: &mut App) {
    let fonts = [
        include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf").as_slice(),
        include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf").as_slice(),
        include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf").as_slice(),
    ];
    cx.text_system()
        .add_fonts(fonts.map(Cow::Borrowed).into())
        .expect("the bundled fonts are valid");

    let mode = Mode::from(cx.window_appearance());
    Theme::new(Palette::default(), mode).apply(cx);

    internal::focus::init(cx);
    inputs::text_field::bind_keys(cx);
    internal::popup::bind_keys(cx);
    internal::modal::bind_keys(cx);
}
