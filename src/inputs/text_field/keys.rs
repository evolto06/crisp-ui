//! Key bindings and actions for [`TextField`](super::TextField).

use gpui::{App, KeyBinding, actions};

pub(super) const KEY_CONTEXT: &str = "TextField";
/// The key context of a field with several lines, for keys that would do
/// nothing in a single one.
pub(super) const AREA_KEY_CONTEXT: &str = "TextArea";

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
