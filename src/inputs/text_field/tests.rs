use gpui::{
    ClipboardItem, Entity, EntityInputHandler, SharedString, TestAppContext, VisualTestContext, px,
};

use super::TextField;
use crate::testing::{self, focus, resize};

fn open(
    cx: &mut TestAppContext,
    new: impl FnOnce(TextField) -> TextField,
) -> (Entity<TextField>, &mut VisualTestContext) {
    let (field, cx) = testing::open(cx, |window, cx| new(TextField::new("Notes", window, cx)));
    focus(&field, cx);
    (field, cx)
}

fn text(field: &Entity<TextField>, cx: &VisualTestContext) -> SharedString {
    field.read_with(cx, |field, _| field.text.clone())
}

/// Presses keys, types a text, and compares the text of the field.
fn check(cx: &mut TestAppContext, initial: &'static str, steps: &[(&str, &str, &str)]) {
    let (field, cx) = open(cx, |field| field.with_text(initial));
    for (keys, input, expected) in steps {
        cx.simulate_keystrokes(keys);
        cx.simulate_input(input);
        assert_eq!(text(&field, cx), *expected, "{keys} {input}");
    }
}

#[gpui::test]
fn typing_is_one_undo_step(cx: &mut TestAppContext) {
    let steps = [
        ("end", "abc", "abc"),
        ("backspace", "", "ab"),
        ("ctrl-z", "", "abc"),
        ("ctrl-z", "", ""),
        ("ctrl-shift-z ctrl-y", "", "ab"),
        ("ctrl-a", "xyz", "xyz"),
        ("ctrl-z", "", "ab"),
    ];
    check(cx, "", &steps);
}

#[gpui::test]
fn deletes_whole_characters_and_words(cx: &mut TestAppContext) {
    let steps = [
        ("end backspace", "", "one two é"),
        ("backspace", "", "one two "),
        ("ctrl-backspace", "", "one "),
        ("home delete", "", "ne "),
    ];
    // The family emoji is one character made of several code points.
    check(cx, "one two é👨‍👩‍👧", &steps);
}

#[gpui::test]
fn cut_copy_and_paste(cx: &mut TestAppContext) {
    let steps = [
        ("home ctrl-shift-right ctrl-x", "", " two"),
        ("end ctrl-v", "", " twoone"),
    ];
    check(cx, "one two", &steps);
    cx.write_to_clipboard(ClipboardItem::new_string("a\r\nb".into()));
    check(cx, "one two", &[("ctrl-a ctrl-v", "", "a b")]);
}

#[gpui::test]
fn composed_text_is_replaced_until_it_is_final(cx: &mut TestAppContext) {
    let (field, cx) = open(cx, |field| field.with_text("攻"));
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "に", Some(1..1), window, cx);
            field.replace_and_mark_text_in_range(None, "にほん", Some(3..3), window, cx);
            assert_eq!(field.marked_text_range(window, cx), Some(1..4));
            field.replace_text_in_range(None, "日本", window, cx);
            assert_eq!(field.marked_text_range(window, cx), None);
        });
    });
    assert_eq!(text(&field, cx), "攻日本");
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(text(&field, cx), "攻");
}

#[gpui::test]
fn an_area_has_several_lines(cx: &mut TestAppContext) {
    let (field, cx) = open(cx, |field| field.with_rows(3));
    cx.simulate_input("first");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("second line");
    assert_eq!(text(&field, cx), "first\nsecond line");

    // Up from the end of the longer line goes to the end of the shorter
    // one, and Down goes back to the same column.
    for (key, expected) in [("up", 5), ("down", 17), ("home", 6)] {
        cx.simulate_keystrokes(key);
        assert_eq!(field.read_with(cx, |field, _| field.cursor()), expected);
    }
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
    let (field, cx) = open(cx, |field| field.with_rows(3));
    resize(cx, 200., 400.);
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
