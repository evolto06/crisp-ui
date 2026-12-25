//! Custom GPUI element that lays out and paints text, selection, and cursor.

use gpui::{
    App, AvailableSpace, Bounds, ElementInputHandler, Entity, GlobalElementId, InspectorElementId,
    LayoutId, PaintQuad, Pixels, SharedString, Style, TextAlign, TextRun, UnderlineStyle, Window,
    fill, point, prelude::*, px, relative, size,
};

use super::TextField;
use crate::{Theme, internal::text_layout::TextLayout};

const CURSOR_WIDTH: Pixels = px(2.);

/// Draws the text, selection and cursor of a [`TextField`].
pub(super) struct EditableText {
    pub(super) field: Entity<TextField>,
}

pub(super) struct TextPaint {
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
