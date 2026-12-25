//! Single-line and multi-line text input with undo, IME, selection, and clipboard support.

mod element;
mod keys;
#[cfg(test)]
mod tests;

use std::{ops::Range, rc::Rc};

use gpui::{
    AccessibleAction, AnyElement, App, Bounds, ClipboardItem, Context, Div, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, Role, SharedString, Subscription, UTF16Selection, Window, accesskit, div, point,
    prelude::*, px,
};
use unicode_segmentation::UnicodeSegmentation;

use element::EditableText;
pub(crate) use keys::bind_keys;
use keys::{
    Backspace, Copy, Cut, Delete, DeleteWordAfter, DeleteWordBefore, Down, End, KEY_CONTEXT, Left,
    NewLine, Paste, Redo, Right, SelectAll, SelectDown, SelectLeft, SelectRight, SelectToEnd,
    SelectToStart, SelectToTextEnd, SelectToTextStart, SelectUp, SelectWordLeft, SelectWordRight,
    Start, TextEnd, TextStart, Undo, Up, WordLeft, WordRight,
};

use crate::{
    Icon, ScrollArea, Space, Theme,
    internal::{
        accessible::accessible,
        focus::{focus_ring, reveal_when_focused},
        text_layout::TextLayout,
    },
    layout::scroll_area,
    style::nested::control_radius,
};

type StepHandler = Rc<dyn Fn(f64, &mut App)>;

const UNDO_LIMIT: usize = 100;

/// What another component changes about the text field inside it.
#[derive(Default)]
pub(crate) struct Embedding {
    pub(crate) role: Option<Role>,
    /// Whether the list that belongs to the field is open.
    pub(crate) is_expanded: Option<bool>,
    /// The value, minimum, maximum and step of a number.
    pub(crate) number: Option<[f64; 4]>,
    /// Changes the number by some steps, when a screen reader asks for it.
    pub(crate) on_step: Option<StepHandler>,
    pub(crate) icon: Option<Icon>,
    /// Leaves out the label and message, which the other component draws.
    pub(crate) is_bare: bool,
}

/// Events emitted by [`TextField`].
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
    /// Creates an empty single-line text field with the given `label`.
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

    /// Sets the initial text of the field before returning it.
    pub fn with_text(mut self, text: impl Into<SharedString>) -> Self {
        self.replace_all(&text.into());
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

    /// Returns the current text in the field.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Replaces the text and clears the undo history. Doesn't emit an event.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.replace_all(&text.into());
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

    fn replace_all(&mut self, text: &str) {
        self.text = self.clean(text).into();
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
                        decrease(-1., cx);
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
