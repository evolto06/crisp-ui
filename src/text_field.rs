use std::{ops::Range, rc::Rc};

use gpui::{
    AccessibleAction, AnyElement, App, AvailableSpace, Bounds, ClipboardItem, Context, Div,
    ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    FontWeight, GlobalElementId, InspectorElementId, KeyBinding, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, PaintQuad, Pixels, Point, Role, SharedString, Style,
    Subscription, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window, accesskit, actions,
    div, fill, point, prelude::*, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    Icon, ScrollArea, Space, Theme,
    accessible::accessible,
    focus::{focus_ring, reveal_when_focused},
    nested::control_radius,
    scroll_area,
    text_layout::TextLayout,
};

type StepHandler = Rc<dyn Fn(f64, &mut App)>;

const KEY_CONTEXT: &str = "TextField";
/// The key context of a field with several lines, for keys that would do
/// nothing in a single one.
const AREA_KEY_CONTEXT: &str = "TextArea";
const UNDO_LIMIT: usize = 100;

actions!(
    text_field,
    [
        Backspace,
        Delete,
        DeleteWordBefore,
        DeleteWordAfter,
        Left,
        Right,
        WordLeft,
        WordRight,
        Start,
        End,
        SelectLeft,
        SelectRight,
        SelectWordLeft,
        SelectWordRight,
        SelectToStart,
        SelectToEnd,
        SelectAll,
        Cut,
        Copy,
        Paste,
        Undo,
        Redo,
        Up,
        Down,
        SelectUp,
        SelectDown,
        NewLine,
        TextStart,
        TextEnd,
        SelectToTextStart,
        SelectToTextEnd,
    ]
);

pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("shift-backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("home", Start, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-home", SelectToStart, context),
        KeyBinding::new("shift-end", SelectToEnd, context),
    ]);

    let area = Some(AREA_KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", Up, area),
        KeyBinding::new("down", Down, area),
        KeyBinding::new("shift-up", SelectUp, area),
        KeyBinding::new("shift-down", SelectDown, area),
        KeyBinding::new("enter", NewLine, area),
        KeyBinding::new("shift-enter", NewLine, area),
    ]);

    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-up", TextStart, area),
        KeyBinding::new("cmd-down", TextEnd, area),
        KeyBinding::new("cmd-shift-up", SelectToTextStart, area),
        KeyBinding::new("cmd-shift-down", SelectToTextEnd, area),
        KeyBinding::new("cmd-a", SelectAll, context),
        KeyBinding::new("cmd-x", Cut, context),
        KeyBinding::new("cmd-c", Copy, context),
        KeyBinding::new("cmd-v", Paste, context),
        KeyBinding::new("cmd-z", Undo, context),
        KeyBinding::new("cmd-shift-z", Redo, context),
        KeyBinding::new("alt-left", WordLeft, context),
        KeyBinding::new("alt-right", WordRight, context),
        KeyBinding::new("alt-shift-left", SelectWordLeft, context),
        KeyBinding::new("alt-shift-right", SelectWordRight, context),
        KeyBinding::new("alt-backspace", DeleteWordBefore, context),
        KeyBinding::new("alt-delete", DeleteWordAfter, context),
        KeyBinding::new("cmd-left", Start, context),
        KeyBinding::new("cmd-right", End, context),
        KeyBinding::new("cmd-shift-left", SelectToStart, context),
        KeyBinding::new("cmd-shift-right", SelectToEnd, context),
    ]);

    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-home", TextStart, area),
        KeyBinding::new("ctrl-end", TextEnd, area),
        KeyBinding::new("ctrl-shift-home", SelectToTextStart, area),
        KeyBinding::new("ctrl-shift-end", SelectToTextEnd, area),
        KeyBinding::new("ctrl-a", SelectAll, context),
        KeyBinding::new("ctrl-x", Cut, context),
        KeyBinding::new("ctrl-c", Copy, context),
        KeyBinding::new("ctrl-v", Paste, context),
        KeyBinding::new("ctrl-z", Undo, context),
        KeyBinding::new("ctrl-shift-z", Redo, context),
        KeyBinding::new("ctrl-left", WordLeft, context),
        KeyBinding::new("ctrl-right", WordRight, context),
        KeyBinding::new("ctrl-shift-left", SelectWordLeft, context),
        KeyBinding::new("ctrl-shift-right", SelectWordRight, context),
        KeyBinding::new("ctrl-backspace", DeleteWordBefore, context),
        KeyBinding::new("ctrl-delete", DeleteWordAfter, context),
        KeyBinding::new("ctrl-y", Redo, context),
    ]);
}

/// What another component changes about the text field inside it.
#[derive(Default)]
pub(crate) struct Embedding {
    pub role: Option<Role>,
    /// Whether the list that belongs to the field is open.
    pub is_expanded: Option<bool>,
    /// The value, minimum, maximum and step of a number.
    pub number: Option<[f64; 4]>,
    /// Changes the number by some steps, when a screen reader asks for it.
    pub on_step: Option<StepHandler>,
    pub icon: Option<Icon>,
    /// Leaves out the label and message, which the other component draws.
    pub is_bare: bool,
}

pub enum TextFieldEvent {
    /// The user edited the text. Read it with [`TextField::text`].
    Changed,
}

#[derive(Clone)]
struct Snapshot {
    text: SharedString,
    selection: Range<usize>,
}

/// Editable text with a visible label, and an optional hint or error message
/// below it. It has a single line, unless you call [`TextField::with_rows`].
///
/// It keeps its own text, so create it once and store the entity:
///
/// ```ignore
/// let attack = cx.new(|cx| TextField::new("Attack", window, cx).with_text("11221"));
/// cx.subscribe(&attack, |this, field, _: &TextFieldEvent, cx| { /* ... */ });
/// ```
pub struct TextField {
    focus_handle: FocusHandle,
    label: SharedString,
    placeholder: SharedString,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    text: SharedString,
    /// In bytes, like every offset here unless its name says UTF-16.
    selection: Range<usize>,
    /// Whether the cursor is at the start of the selection.
    selection_reversed: bool,
    /// Text that an input method, such as a Japanese keyboard, is still composing.
    composing: Option<Range<usize>>,
    is_selecting: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Where the last typed character ended, so that typing in a row is one undo step.
    typing_end: Option<usize>,
    /// The visible rows, if the field holds several lines.
    rows: Option<usize>,
    /// Where Up and Down try to stay, from the left edge.
    column: Option<Pixels>,
    /// Whether the cursor still has to be scrolled into view.
    reveal_cursor: bool,
    /// How far a single line is scrolled to the left.
    scroll: Pixels,
    layout: Option<TextLayout>,
    last_bounds: Option<Bounds<Pixels>>,
    embedding: Embedding,
    _select_all_on_focus: Subscription,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextField {
    pub fn new(
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle().tab_stop(true);
        let select_all_on_focus = cx.on_focus(&focus_handle, window, |this, window, cx| {
            if window.last_input_was_keyboard() {
                this.select_all(&SelectAll, window, cx);
            }
        });
        Self {
            focus_handle,
            label: label.into(),
            placeholder: SharedString::default(),
            hint: None,
            error: None,
            text: SharedString::default(),
            selection: 0..0,
            selection_reversed: false,
            composing: None,
            is_selecting: false,
            undo: Vec::new(),
            redo: Vec::new(),
            typing_end: None,
            rows: None,
            column: None,
            reveal_cursor: false,
            scroll: px(0.),
            layout: None,
            last_bounds: None,
            embedding: Embedding::default(),
            _select_all_on_focus: select_all_on_focus,
        }
    }

    pub fn with_text(mut self, text: impl Into<SharedString>) -> Self {
        self.replace_all(text.into());
        self
    }

    /// Makes room for several lines. Enter starts a new one, and the text
    /// scrolls when it has more than `rows`.
    pub fn with_rows(mut self, rows: usize) -> Self {
        self.rows = Some(rows.max(1));
        self
    }

    pub(crate) fn embedded(mut self, embedding: Embedding) -> Self {
        self.embedding = embedding;
        self
    }

    pub(crate) fn set_hint(&mut self, hint: SharedString) {
        self.hint = Some(hint);
    }

    pub(crate) fn set_placeholder(&mut self, placeholder: SharedString) {
        self.placeholder = placeholder;
    }

    pub(crate) fn select_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all(&SelectAll, window, cx);
    }

    pub(crate) fn embedding_mut(&mut self) -> &mut Embedding {
        &mut self.embedding
    }

    /// An example of what to type, shown while the field is empty.
    pub fn with_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Help that stays visible below the field.
    pub fn with_hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Replaces the text and clears the undo history. Doesn't emit an event.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.replace_all(text.into());
        cx.notify();
    }

    /// Shows an error in place of the hint, or removes it.
    pub fn set_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        if self.error != error {
            self.error = error;
            cx.notify();
        }
    }

    /// The label above `input`, and the hint or error below it.
    pub(crate) fn frame(&self, input: impl IntoElement, theme: &Theme) -> Div {
        field_frame(self.label.clone(), self.message(), input, theme)
    }

    fn message(&self) -> Option<Message> {
        let error = self.error.clone().map(Message::Error);
        error.or_else(|| self.hint.clone().map(Message::Hint))
    }

    /// `text` with only the line breaks that the field can hold.
    fn clean(&self, text: &str) -> String {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if self.rows.is_some() {
            text
        } else {
            text.replace('\n', " ")
        }
    }

    fn replace_all(&mut self, text: SharedString) {
        self.text = self.clean(&text).into();
        self.selection = self.text.len()..self.text.len();
        self.selection_reversed = false;
        self.composing = None;
        self.undo.clear();
        self.redo.clear();
        self.typing_end = None;
    }

    fn cursor(&self) -> usize {
        if self.selection_reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    fn move_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selection = offset..offset;
        self.selection_reversed = false;
        self.selection_changed(window, cx);
    }

    fn select_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let anchor = if self.selection_reversed {
            self.selection.end
        } else {
            self.selection.start
        };
        self.selection = anchor.min(offset)..anchor.max(offset);
        self.selection_reversed = offset < anchor;
        self.selection_changed(window, cx);
    }

    fn selection_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.typing_end = None;
        self.column = None;
        self.reveal_cursor = true;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    /// Changes the text as one undo step, or as part of the step before it when
    /// the user is typing characters in a row.
    fn edit(
        &mut self,
        range: Range<usize>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if range.is_empty() && new_text.is_empty() {
            return;
        }
        let new_text = self.clean(new_text);
        let is_typing = new_text.graphemes(true).count() == 1;
        let continues_typing =
            is_typing && range.is_empty() && self.typing_end == Some(range.start);
        // An input method replaces its text many times before it is final.
        if !continues_typing && self.composing.is_none() {
            if self.undo.len() == UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.undo.push(self.snapshot());
        }
        self.redo.clear();

        let end = range.start + new_text.len();
        self.text = [
            &self.text[..range.start],
            &new_text,
            &self.text[range.end..],
        ]
        .concat()
        .into();
        self.selection = end..end;
        self.selection_reversed = false;
        self.typing_end = is_typing.then_some(end);
        self.text_changed(window, cx);
    }

    fn text_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.column = None;
        self.reveal_cursor = true;
        window.notify_text_input_changed(&self.focus_handle);
        cx.emit(TextFieldEvent::Changed);
        cx.notify();
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            selection: self.selection.clone(),
        }
    }

    fn restore(&mut self, snapshot: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        self.text = snapshot.text;
        self.selection = snapshot.selection;
        self.selection_reversed = false;
        self.composing = None;
        self.typing_end = None;
        self.text_changed(window, cx);
    }

    /// Deletes the selection, or up to `offset` when nothing is selected.
    fn delete_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let range = if self.selection.is_empty() {
            let cursor = self.cursor();
            cursor.min(offset)..cursor.max(offset)
        } else {
            self.selection.clone()
        };
        self.edit(range, "", window, cx);
    }

    fn previous_character(&self) -> usize {
        self.text[..self.cursor()]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(start, _)| start)
    }

    fn next_character(&self) -> usize {
        let cursor = self.cursor();
        self.text[cursor..]
            .graphemes(true)
            .next()
            .map_or(cursor, |character| cursor + character.len())
    }

    fn previous_word(&self) -> usize {
        self.text[..self.cursor()]
            .unicode_word_indices()
            .next_back()
            .map_or(0, |(start, _)| start)
    }

    fn next_word(&self) -> usize {
        let cursor = self.cursor();
        self.text[cursor..]
            .unicode_word_indices()
            .next()
            .map_or(self.text.len(), |(start, word)| cursor + start + word.len())
    }

    fn word_at(&self, offset: usize) -> Range<usize> {
        self.text
            .split_word_bound_indices()
            .map(|(start, word)| start..start + word.len())
            .find(|range| offset < range.end)
            .unwrap_or(self.text.len()..self.text.len())
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_to(self.previous_character(), window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        self.delete_to(self.next_character(), window, cx);
    }

    fn delete_word_before(
        &mut self,
        _: &DeleteWordBefore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_to(self.previous_word(), window, cx);
    }

    fn delete_word_after(
        &mut self,
        _: &DeleteWordAfter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_to(self.next_word(), window, cx);
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selection.is_empty() {
            self.previous_character()
        } else {
            self.selection.start
        };
        self.move_to(to, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selection.is_empty() {
            self.next_character()
        } else {
            self.selection.end
        };
        self.move_to(to, window, cx);
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.previous_word(), window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.next_word(), window, cx);
    }

    fn start(&mut self, _: &Start, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.row().start, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.row().end, window, cx);
    }

    /// The row with the cursor, from its first to its last cursor position.
    fn row(&self) -> Range<usize> {
        match (&self.layout, self.rows) {
            (Some(layout), Some(_)) => {
                let row = layout.row_around(self.cursor());
                row.start.min(self.text.len())..row.end.min(self.text.len())
            }
            _ => 0..self.text.len(),
        }
    }

    /// The offset `rows` below the cursor, and the column to stay in.
    fn vertical(&self, rows: f32) -> (usize, Option<Pixels>) {
        let Some(layout) = self.layout.as_ref().filter(|_| !self.text.is_empty()) else {
            return (0, None);
        };
        let position = layout.position(self.cursor());
        let column = self.column.unwrap_or(position.x);
        let y = position.y + layout.line_height() * rows;
        let offset = if y < px(0.) {
            0
        } else if y >= layout.line_height() * layout.row_count() as f32 {
            self.text.len()
        } else {
            layout.offset_at(point(column, y))
        };
        (offset, Some(column))
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        let (offset, column) = self.vertical(-1.);
        self.move_to(offset, window, cx);
        self.column = column;
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        let (offset, column) = self.vertical(1.);
        self.move_to(offset, window, cx);
        self.column = column;
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        let (offset, column) = self.vertical(-1.);
        self.select_to(offset, window, cx);
        self.column = column;
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        let (offset, column) = self.vertical(1.);
        self.select_to(offset, window, cx);
        self.column = column;
    }

    fn new_line(&mut self, _: &NewLine, window: &mut Window, cx: &mut Context<Self>) {
        self.edit(self.selection.clone(), "\n", window, cx);
    }

    fn text_start(&mut self, _: &TextStart, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn text_end(&mut self, _: &TextEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.text.len(), window, cx);
    }

    fn select_to_text_start(
        &mut self,
        _: &SelectToTextStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(0, window, cx);
    }

    fn select_to_text_end(
        &mut self,
        _: &SelectToTextEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.text.len(), window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_character(), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_character(), window, cx);
    }

    fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.previous_word(), window, cx);
    }

    fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.next_word(), window, cx);
    }

    fn select_to_start(&mut self, _: &SelectToStart, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.row().start, window, cx);
    }

    fn select_to_end(&mut self, _: &SelectToEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.row().end, window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.selection = 0..self.text.len();
        self.selection_reversed = false;
        self.selection_changed(window, cx);
    }

    fn copy(&mut self, _: &Copy, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.selection.is_empty() {
            let selected = self.text[self.selection.clone()].to_string();
            cx.write_to_clipboard(ClipboardItem::new_string(selected));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        self.copy(&Copy, window, cx);
        self.edit(self.selection.clone(), "", window, cx);
    }

    fn paste_clipboard(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.edit(self.selection.clone(), &text, window, cx);
        }
    }

    fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(snapshot) = self.undo.pop() {
            self.redo.push(self.snapshot());
            self.restore(snapshot, window, cx);
        }
    }

    fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(snapshot) = self.redo.pop() {
            self.undo.push(self.snapshot());
            self.restore(snapshot, window, cx);
        }
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
        let offset = self.offset_at(event.position);
        match event.click_count {
            1 if event.modifiers.shift => self.select_to(offset, window, cx),
            1 => self.move_to(offset, window, cx),
            2 => {
                self.selection = self.word_at(offset);
                self.selection_reversed = false;
                self.selection_changed(window, cx);
            }
            _ => self.select_all(&SelectAll, window, cx),
        }
        self.is_selecting = event.click_count == 1;
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            self.select_to(self.offset_at(event.position), window, cx);
        }
    }

    fn offset_at(&self, position: Point<Pixels>) -> usize {
        match (&self.last_bounds, &self.layout) {
            (Some(bounds), Some(layout)) if !self.text.is_empty() => {
                layout.offset_at(position - bounds.origin + point(self.scroll, px(0.)))
            }
            _ => 0,
        }
    }

    fn bytes_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let to_bytes = |offset: usize| {
            let mut utf16 = 0;
            self.text
                .char_indices()
                .find(|(_, character)| {
                    let found = utf16 >= offset;
                    utf16 += character.len_utf16();
                    found
                })
                .map_or(self.text.len(), |(index, _)| index)
        };
        to_bytes(range.start)..to_bytes(range.end)
    }

    fn to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let to_utf16 = |offset: usize| self.text[..offset].encode_utf16().count();
        to_utf16(range.start)..to_utf16(range.end)
    }

    /// The text that an input method wants to replace.
    fn input_range(&self, range_utf16: Option<Range<usize>>) -> Range<usize> {
        range_utf16
            .map(|range| self.bytes_from_utf16(&range))
            .or_else(|| self.composing.clone())
            .unwrap_or_else(|| self.selection.clone())
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.bytes_from_utf16(&range);
        *adjusted_range = Some(self.to_utf16(&range));
        Some(self.text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.to_utf16(&self.selection),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.composing.as_ref().map(|range| self.to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composing = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(self.input_range(range), text, window, cx);
        self.composing = None;
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.input_range(range);
        let start = range.start;
        self.edit(range, new_text, window, cx);
        self.composing = (!new_text.is_empty()).then_some(start..self.selection.end);
        if let Some(selected) = new_selected_range {
            let start_utf16 = self.to_utf16(&(0..start)).end;
            self.selection =
                self.bytes_from_utf16(&(start_utf16 + selected.start..start_utf16 + selected.end));
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let range = self.bytes_from_utf16(&range);
        let origin = bounds.origin - point(self.scroll, px(0.));
        let start = origin + layout.position(range.start);
        let end = origin + layout.position(range.end);
        // Of several rows, only the first matters for placing a window.
        let right = if end.y == start.y { end.x } else { start.x };
        Some(Bounds::from_corners(
            start,
            point(right, start.y + layout.line_height()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let offset = self.offset_at(position);
        Some(self.to_utf16(&(0..offset)).end)
    }
}

/// The text below a field.
pub(crate) enum Message {
    Hint(SharedString),
    Error(SharedString),
}

/// The label above `input`, and the message below it.
pub(crate) fn field_frame(
    label: SharedString,
    message: Option<Message>,
    input: impl IntoElement,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(Space::S8)
        .w_full()
        .text_size(theme.body.size)
        .line_height(theme.body.line_height)
        .text_color(theme.text)
        .child(div().font_weight(FontWeight::MEDIUM).child(label))
        .child(input)
        .when_some(message, |field, message| {
            let (text, color) = match message {
                Message::Hint(text) => (text, theme.text_muted),
                Message::Error(text) => (text, theme.text_danger),
            };
            field.child(
                div()
                    .text_size(theme.small.size)
                    .line_height(theme.small.line_height)
                    .text_color(color)
                    .child(text),
            )
        })
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let has_error = self.error.is_some();
        let border = if has_error {
            theme.text_danger
        } else {
            theme.control_border
        };
        let is_focused = self.focus_handle.is_focused(window);
        let radius = control_radius(cx);
        let description = self.error.as_ref().or(self.hint.as_ref()).cloned();
        let padding = theme.padding.field.inside(theme.border_width);
        let line_height = theme.body.line_height.px();
        let text = EditableText { field: cx.entity() };
        let content: AnyElement = match self.rows {
            None => div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(text)
                .into_any_element(),
            Some(rows) => div()
                .flex()
                .flex_col()
                .size_full()
                .child(
                    ScrollArea::new(("text", cx.entity_id()))
                        .reveal_margin(px(0.))
                        .child(
                            div()
                                .pl(padding)
                                // The scrollbar needs its own space.
                                .pr(padding.max(scroll_area::TRACK_WIDTH))
                                .min_h(line_height * rows as f32)
                                .child(text),
                        ),
                )
                .into_any_element(),
        };

        let role = self.embedding.role.unwrap_or(match self.rows {
            None => Role::TextInput,
            Some(_) => Role::MultilineTextInput,
        });
        let element = div()
            .id("input")
            .role(role)
            .aria_label(self.label.clone())
            .aria_value(self.text.clone())
            .aria_placeholder(self.placeholder.clone())
            .when_some(description, |input, description| {
                input.aria_description(description)
            })
            .when_some(self.embedding.is_expanded, |input, is_expanded| {
                input.aria_expanded(is_expanded)
            })
            .when_some(self.embedding.number, |input, [value, min, max, step]| {
                input
                    .aria_numeric_value(value)
                    .aria_min_numeric_value(min)
                    .aria_max_numeric_value(max)
                    .aria_numeric_value_step(step)
            })
            .when_some(self.embedding.on_step.clone(), |input, on_step| {
                let decrease = on_step.clone();
                input
                    .on_a11y_action(AccessibleAction::Increment, move |_, _, cx| on_step(1., cx))
                    .on_a11y_action(AccessibleAction::Decrement, move |_, _, cx| {
                        decrease(-1., cx)
                    })
            })
            .key_context(match self.rows {
                None => KEY_CONTEXT,
                Some(_) => "TextField TextArea",
            })
            .track_focus(&self.focus_handle)
            .relative()
            .flex()
            .w_full()
            .map(|input| match self.rows {
                None => input
                    .items_center()
                    .gap(Space::S8)
                    .h(theme.min_target)
                    .px(padding),
                Some(rows) => {
                    let padding = Space::S8.px();
                    input
                        .h(line_height * rows as f32 + padding * 2.)
                        .py(Space::S8.inside(theme.border_width))
                }
            })
            .rounded(radius)
            .border(theme.border_width)
            .border_color(border)
            .bg(theme.field)
            .text_color(theme.text)
            .text_size(theme.body.size)
            .line_height(theme.body.line_height)
            .cursor_text()
            // A text field shows its focus after a click as well, because the
            // user needs to see where typing goes.
            .when(is_focused, |input| {
                input.child(focus_ring(radius, theme.border_width, theme))
            })
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::delete_word_before))
            .on_action(cx.listener(Self::delete_word_after))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::start))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::select_to_start))
            .on_action(cx.listener(Self::select_to_end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::paste_clipboard))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::new_line))
            .on_action(cx.listener(Self::text_start))
            .on_action(cx.listener(Self::text_end))
            .on_action(cx.listener(Self::select_to_text_start))
            .on_action(cx.listener(Self::select_to_text_end))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.is_selecting = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.is_selecting = false),
            )
            .child(reveal_when_focused(&self.focus_handle))
            .child(content)
            .when_some(self.embedding.icon.clone(), |input, icon| {
                input.child(div().text_color(theme.text_muted).child(icon))
            });
        let input = accessible(element, move |node| {
            if has_error {
                node.set_invalid(accesskit::Invalid::True);
            }
        });
        if self.embedding.is_bare {
            input.into_any_element()
        } else {
            self.frame(input, theme).into_any_element()
        }
    }
}

/// Draws the text, selection and cursor of a [`TextField`].
struct EditableText {
    field: Entity<TextField>,
}

struct TextPaint {
    layout: TextLayout,
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
    scroll: Pixels,
}

impl EditableText {
    /// The text or the placeholder, and how to draw it.
    fn content(&self, window: &Window, cx: &App) -> (SharedString, Vec<TextRun>) {
        let field = self.field.read(cx);
        let style = window.text_style();
        let (text, color) = if field.text.is_empty() {
            (field.placeholder.clone(), Theme::get(cx).text_muted)
        } else {
            (field.text.clone(), style.color)
        };
        let run = |len: usize, is_composing: bool| TextRun {
            len,
            font: style.font(),
            color,
            background_color: None,
            underline: is_composing.then(|| UnderlineStyle {
                color: Some(color),
                thickness: px(1.),
                wavy: false,
            }),
            strikethrough: None,
        };
        let composing = field.composing.clone().unwrap_or(0..0);
        let runs = [
            run(composing.start, false),
            run(composing.len(), true),
            run(text.len() - composing.end, false),
        ]
        .into_iter()
        .filter(|run| run.len > 0)
        .collect();
        (text, runs)
    }
}

/// Breaks the text into rows. Without a width, every paragraph is one row.
fn lay_out(
    (text, runs): (SharedString, Vec<TextRun>),
    font_size: Pixels,
    line_height: Pixels,
    wrap_width: Option<Pixels>,
    window: &Window,
) -> TextLayout {
    let lines = window
        .text_system()
        .shape_text(text, font_size, &runs, wrap_width, None)
        .expect("shaping only fails without any font, and one is bundled");
    TextLayout::new(lines, line_height)
}

fn font_size(window: &Window) -> Pixels {
    window.text_style().font_size.to_pixels(window.rem_size())
}

const CURSOR_WIDTH: Pixels = px(2.);

impl Element for EditableText {
    type RequestLayoutState = ();
    type PrepaintState = Option<TextPaint>;

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        if self.field.read(cx).rows.is_none() {
            style.size.height = window.line_height().into();
            return (window.request_layout(style, [], cx), ());
        }
        let content = self.content(window, cx);
        let font_size = font_size(window);
        let line_height = window.line_height();
        let layout_id =
            window.request_measured_layout(style, move |known, available, window, _| {
                let width = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
                });

                let wrap_width = width.map(|width| width - CURSOR_WIDTH);
                let layout = lay_out(content.clone(), font_size, line_height, wrap_width, window);
                size(
                    width.unwrap_or(layout.width()),
                    line_height * layout.row_count() as f32,
                )
            });
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<TextPaint> {
        let content = self.content(window, cx);
        let field = self.field.read(cx);
        let theme = Theme::get(cx);
        let visible_width = bounds.size.width - CURSOR_WIDTH;
        let wrap_width = field.rows.map(|_| visible_width);
        let layout = lay_out(
            content,
            font_size(window),
            window.line_height(),
            wrap_width,
            window,
        );

        let cursor = layout.position(field.cursor());
        let scroll = if field.rows.is_some() {
            px(0.)
        } else {
            // Scroll only as far as needed to keep the cursor in view.
            field
                .scroll
                .min(cursor.x)
                .max(cursor.x - visible_width)
                .min(layout.width() - visible_width)
                .max(px(0.))
        };
        let origin = bounds.origin - point(scroll, px(0.));
        let cursor = Bounds::new(origin + cursor, size(CURSOR_WIDTH, window.line_height()));

        let is_focused = field.focus_handle.is_focused(window);
        let selection = if is_focused && !field.selection.is_empty() {
            layout
                .selection(field.selection.clone(), origin, visible_width)
                .into_iter()
                .map(|area| fill(area, theme.text_selection))
                .collect()
        } else {
            Vec::new()
        };
        let shows_cursor = is_focused && field.selection.is_empty();
        if field.rows.is_some() && field.reveal_cursor {
            window.request_autoscroll(cursor);
        }
        Some(TextPaint {
            layout,
            selection,
            cursor: shows_cursor.then(|| fill(cursor, theme.text_accent)),
            scroll,
        })
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        prepaint: &mut Option<TextPaint>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(paint) = prepaint.take() else {
            return;
        };
        let focus_handle = self.field.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.field.clone()),
            cx,
        );

        for selection in paint.selection {
            window.paint_quad(selection);
        }
        let line_height = window.line_height();
        for (top, line) in paint.layout.paragraphs() {
            line.paint(
                bounds.origin + point(-paint.scroll, top),
                line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            )
            .expect("the line was shaped with the fonts it is painted with");
        }
        if let Some(cursor) = paint.cursor {
            window.paint_quad(cursor);
        }

        self.field.update(cx, |field, _| {
            field.scroll = paint.scroll;
            field.reveal_cursor = false;
            field.layout = Some(paint.layout);
            field.last_bounds = Some(bounds);
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};

    use super::*;

    fn open<'a>(
        cx: &'a mut TestAppContext,
        text: &'static str,
    ) -> (Entity<TextField>, &'a mut VisualTestContext) {
        cx.update(crate::init);
        let (field, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            TextField::new("Attack", window, cx).with_text(text)
        });
        cx.update(|window, cx| field.focus_handle(cx).focus(window, cx));
        cx.run_until_parked();
        (field, cx)
    }

    #[track_caller]
    fn assert_text(field: &Entity<TextField>, cx: &mut VisualTestContext, expected: &str) {
        let text = field.read_with(cx, |field, _| field.text().clone());
        assert_eq!(text, expected);
    }

    #[gpui::test]
    fn typing_is_one_undo_step(cx: &mut TestAppContext) {
        let (field, cx) = open(cx, "");
        cx.simulate_input("abc");
        assert_text(&field, cx, "abc");
        cx.simulate_keystrokes("backspace");
        assert_text(&field, cx, "ab");
        cx.simulate_keystrokes("ctrl-z");
        assert_text(&field, cx, "abc");
        cx.simulate_keystrokes("ctrl-z");
        assert_text(&field, cx, "");
        cx.simulate_keystrokes("ctrl-shift-z ctrl-y");
        assert_text(&field, cx, "ab");
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("xyz");
        cx.simulate_keystrokes("ctrl-z");
        assert_text(&field, cx, "ab");
    }

    #[gpui::test]
    fn deletes_whole_characters_and_words(cx: &mut TestAppContext) {
        // The family emoji is one character made of several code points.
        let (field, cx) = open(cx, "one two é👨‍👩‍👧");
        cx.simulate_keystrokes("end backspace");
        assert_text(&field, cx, "one two é");
        cx.simulate_keystrokes("backspace");
        assert_text(&field, cx, "one two ");
        cx.simulate_keystrokes("ctrl-backspace");
        assert_text(&field, cx, "one ");
        cx.simulate_keystrokes("home delete");
        assert_text(&field, cx, "ne ");
    }

    #[gpui::test]
    fn cut_copy_and_paste(cx: &mut TestAppContext) {
        let (field, cx) = open(cx, "one two");
        cx.simulate_keystrokes("home ctrl-shift-right ctrl-x");
        assert_text(&field, cx, " two");
        cx.simulate_keystrokes("end ctrl-v");
        assert_text(&field, cx, " twoone");
        cx.write_to_clipboard(ClipboardItem::new_string("a\r\nb".into()));
        cx.simulate_keystrokes("ctrl-a ctrl-v");
        assert_text(&field, cx, "a b");
    }

    #[gpui::test]
    fn composed_text_is_replaced_until_it_is_final(cx: &mut TestAppContext) {
        let (field, cx) = open(cx, "攻");
        cx.update(|window, cx| {
            field.update(cx, |field, cx| {
                field.replace_and_mark_text_in_range(None, "に", Some(1..1), window, cx);
                field.replace_and_mark_text_in_range(None, "にほん", Some(3..3), window, cx);
                assert_eq!(field.marked_text_range(window, cx), Some(1..4));
                field.replace_text_in_range(None, "日本", window, cx);
                assert_eq!(field.marked_text_range(window, cx), None);
            })
        });
        assert_text(&field, cx, "攻日本");
        cx.simulate_keystrokes("ctrl-z");
        assert_text(&field, cx, "攻");
    }

    fn text(field: &Entity<TextField>, cx: &VisualTestContext) -> SharedString {
        field.read_with(cx, |field, _| field.text.clone())
    }

    fn open_area(cx: &mut TestAppContext) -> (Entity<TextField>, &mut VisualTestContext) {
        cx.update(crate::init);
        let (field, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            TextField::new("Notes", window, cx).with_rows(3)
        });
        cx.update(|window, cx| field.focus_handle(cx).focus(window, cx));
        cx.run_until_parked();
        (field, cx)
    }

    #[gpui::test]
    fn an_area_has_several_lines(cx: &mut TestAppContext) {
        let (field, cx) = open_area(cx);
        cx.simulate_input("first");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("second line");
        assert_eq!(text(&field, cx), "first\nsecond line");

        // Up from the end of the longer line goes to the end of the shorter
        // one, and Down goes back to the same column.
        cx.simulate_keystrokes("up");
        assert_eq!(field.read_with(cx, |field, _| field.cursor()), 5);
        cx.simulate_keystrokes("down");
        assert_eq!(field.read_with(cx, |field, _| field.cursor()), 17);
        cx.simulate_keystrokes("home");
        assert_eq!(field.read_with(cx, |field, _| field.cursor()), 6);
        cx.simulate_keystrokes("shift-up");
        assert_eq!(
            field.read_with(cx, |field, _| field.selection.clone()),
            0..6
        );
        cx.simulate_keystrokes("delete ctrl-end enter enter");
        assert_eq!(text(&field, cx), "second line\n\n");
        assert_eq!(field.read_with(cx, |field, _| field.row()), 13..13);
    }

    #[gpui::test]
    fn an_area_wraps_and_scrolls_to_the_cursor(cx: &mut TestAppContext) {
        let (field, cx) = open_area(cx);
        cx.simulate_resize(size(px(200.), px(400.)));
        for _ in 0..12 {
            cx.simulate_input("some words ");
        }
        cx.run_until_parked();
        let row = field.read_with(cx, |field, _| {
            assert!(field.layout.as_ref().unwrap().row_count() > 3);
            field.row()
        });
        assert!(row.start > 0);
        // The last row is inside the visible part of the field.
        let cursor_y = |cx: &mut VisualTestContext| {
            field.read_with(cx, |field, _| {
                let layout = field.layout.as_ref().unwrap();
                field.last_bounds.unwrap().top() + layout.position(field.cursor()).y
            })
        };
        let label_and_gap = px(24. + 8. + 8.);
        assert_eq!(cursor_y(cx), label_and_gap + px(24. * 2.));
        cx.simulate_keystrokes("ctrl-home");
        cx.run_until_parked();
        assert_eq!(cursor_y(cx), label_and_gap);
        // Down reaches every row, and each one starts after the one before it.
        let rows = field.read_with(cx, |field, _| field.layout.as_ref().unwrap().row_count());
        let mut starts = vec![0];
        for _ in 1..rows {
            cx.simulate_keystrokes("end down home");
            starts.push(field.read_with(cx, |field, _| field.cursor()));
        }
        assert!(starts.is_sorted_by(|a, b| a < b), "{starts:?}");
        assert_eq!(starts.last(), Some(&row.start));
    }
}
