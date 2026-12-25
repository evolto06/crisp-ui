//! A desktop UI library built on [GPUI](https://gpui.rs).
//!
//! Call [`init`] once when the application starts, then use the components in
//! any GPUI view. `examples/gallery.rs` shows every component, and
//! `examples/settings.rs`, `examples/dashboard.rs` and `examples/mail.rs` are
//! small applications.

mod accessible;
mod accordion;
mod alert;
mod avatar;
mod breadcrumbs;
mod button;
mod calendar;
mod card;
mod chart;
mod checkbox;
mod color;
mod color_picker;
mod combobox;
mod command_palette;
mod corners;
mod date_picker;
mod dialog;
mod donut_chart;
mod drag;
mod empty_state;
mod file_drop;
mod focus;
mod icon;
mod layout;
mod list;
mod menu;
mod modal;
mod nested;
mod notification;
mod number;
mod number_input;
mod pagination;
mod popover;
mod popup;
mod progress;
mod radio_group;
mod scroll_area;
mod search;
mod segmented_control;
mod select;
mod sidebar;
mod skeleton;
mod slider;
mod space;
mod split_panels;
mod stat;
mod stepper;
mod switch;
mod table;
mod tabs;
mod tag;
#[cfg(test)]
mod testing;
mod text_field;
mod text_layout;
mod theme;
mod theme_editor;
mod time_picker;
mod title_bar;
mod toolbar;
mod tooltip;
mod tree;

pub use accordion::{Accordion, AccordionItem};
pub use alert::Alert;
pub use avatar::Avatar;
pub use breadcrumbs::Breadcrumbs;
pub use button::{Button, ButtonShape, ButtonVariant};
pub use calendar::Calendar;
pub use card::Card;
pub use chart::{BarChart, LineChart};
pub use checkbox::Checkbox;
pub use color_picker::{ColorPicker, ColorPickerEvent};
pub use combobox::{Combobox, ComboboxEvent};
pub use command_palette::{Command, CommandPalette};
pub use corners::{Corners, Edge, RadiusScale};
pub use date_picker::DatePicker;
pub use dialog::Dialog;
pub use donut_chart::DonutChart;
pub use empty_state::EmptyState;
pub use file_drop::FileDrop;
pub use icon::Icon;
pub use layout::{Breakpoint, Columns, Page, Split};
pub use list::{List, ListItem};
pub use menu::{ContextMenu, Menu, MenuItem};
pub use nested::{Container, Nested, nested};
pub use notification::Notification;
pub use number_input::{NumberInput, NumberInputEvent};
pub use pagination::Pagination;
pub use popover::Popover;
pub use progress::Progress;
pub use radio_group::RadioGroup;
pub use scroll_area::ScrollArea;
pub use segmented_control::SegmentedControl;
pub use select::Select;
pub use sidebar::Sidebar;
pub use skeleton::Skeleton;
pub use slider::Slider;
pub use space::Space;
pub use split_panels::SplitPanels;
pub use stat::{Sparkline, Stat};
pub use stepper::Stepper;
pub use switch::Switch;
pub use table::{SortOrder, Table, TableColumn};
pub use tabs::Tabs;
pub use tag::Tag;
pub use text_field::{TextField, TextFieldEvent};
pub use theme::{
    ButtonTokens, Fill, FocusRing, Mode, Palette, SurfacePadding, TextStyle, Theme, Tone,
    ToneColors,
};
pub use theme_editor::ThemeEditor;
pub use time_picker::{TimePicker, TimePickerEvent};
pub use title_bar::TitleBar;
pub use toolbar::Toolbar;
pub use tree::{Tree, TreeItem};

/// Dates and times, as [`DatePicker`] and [`TimePicker`] use them.
pub use jiff;

use std::borrow::Cow;

use gpui::App;

/// Sets the default theme in the system's light or dark mode, loads its font,
/// and makes Tab and Shift+Tab move the keyboard focus.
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

    focus::init(cx);
    text_field::bind_keys(cx);
    popup::bind_keys(cx);
    modal::bind_keys(cx);
}
