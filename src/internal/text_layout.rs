//! Where every character of a text is, once it is broken into rows.

use std::ops::Range;

use gpui::{Bounds, Pixels, Point, WrappedLine, point, px, size};

/// Text laid out in rows. A paragraph has one row, or more if it wraps.
pub(crate) struct TextLayout {
    paragraphs: Vec<Paragraph>,
    line_height: Pixels,
}

struct Paragraph {
    /// Where it starts in the whole text, in bytes.
    start: usize,
    line: WrappedLine,
    /// Where each row starts in the paragraph, in bytes.
    rows: Vec<usize>,
}

impl TextLayout {
    pub(crate) fn new(lines: impl IntoIterator<Item = WrappedLine>, line_height: Pixels) -> Self {
        let mut start = 0;
        let paragraphs = lines
            .into_iter()
            .map(|line| {
                let wraps = line
                    .wrap_boundaries()
                    .iter()
                    .map(|boundary| line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index);
                let rows = std::iter::once(0).chain(wraps).collect();
                let paragraph = Paragraph { start, line, rows };
                // The line break is one byte.
                start += paragraph.line.len() + 1;
                paragraph
            })
            .collect();
        Self {
            paragraphs,
            line_height,
        }
    }

    pub(crate) fn line_height(&self) -> Pixels {
        self.line_height
    }

    pub(crate) fn row_count(&self) -> usize {
        self.paragraphs
            .iter()
            .map(|paragraph| paragraph.rows.len())
            .sum()
    }

    pub(crate) fn width(&self) -> Pixels {
        self.paragraphs
            .iter()
            .map(|paragraph| paragraph.line.width())
            .fold(px(0.), Pixels::max)
    }

    /// Each paragraph and its distance from the top.
    pub(crate) fn paragraphs(&self) -> impl Iterator<Item = (Pixels, &WrappedLine)> {
        let mut row = 0;
        self.paragraphs.iter().map(move |paragraph| {
            let top = self.line_height * row as f32;
            row += paragraph.rows.len();
            (top, &paragraph.line)
        })
    }

    /// The paragraph that `offset` is in, its row in there, and the number of
    /// rows above the paragraph.
    fn locate(&self, offset: usize) -> Option<(&Paragraph, usize, usize)> {
        let index = self
            .paragraphs
            .iter()
            .rposition(|paragraph| paragraph.start <= offset)?;
        let above = self.paragraphs[..index]
            .iter()
            .map(|paragraph| paragraph.rows.len())
            .sum();
        let paragraph = &self.paragraphs[index];
        let row = paragraph
            .rows
            .iter()
            .rposition(|start| paragraph.start + start <= offset)?;
        Some((paragraph, row, above))
    }

    /// The top left corner of the character at `offset`.
    pub(crate) fn position(&self, offset: usize) -> Point<Pixels> {
        let Some((paragraph, row, above)) = self.locate(offset) else {
            return Point::default();
        };
        let x_for = |index| paragraph.line.unwrapped_layout.x_for_index(index);
        point(
            x_for(offset - paragraph.start) - x_for(paragraph.rows[row]),
            self.line_height * (above + row) as f32,
        )
    }

    /// The offset closest to `position`, which may be outside the text.
    pub(crate) fn offset_at(&self, position: Point<Pixels>) -> usize {
        let last_row = self.row_count().saturating_sub(1);
        let mut row = ((position.y / self.line_height).max(0.) as usize).min(last_row);
        for paragraph in &self.paragraphs {
            if row >= paragraph.rows.len() {
                row -= paragraph.rows.len();
                continue;
            }
            let layout = &paragraph.line.unwrapped_layout;
            let start = paragraph.rows[row];
            let x = position.x.max(px(0.)) + layout.x_for_index(start);
            let index = layout.closest_index_for_x(x);
            let end = Self::row_end(paragraph, row);
            return paragraph.start + index.clamp(start, end);
        }
        0
    }

    /// The last cursor position in a row.
    fn row_end(paragraph: &Paragraph, row: usize) -> usize {
        match paragraph.rows.get(row + 1) {
            // The start of the next row is drawn there, so stop before it.
            Some(next) => paragraph.line.text[..*next]
                .char_indices()
                .next_back()
                .map_or(0, |(index, _)| index),
            None => paragraph.line.len(),
        }
    }

    /// The first and last cursor position of the row that `offset` is in.
    pub(crate) fn row_around(&self, offset: usize) -> Range<usize> {
        self.locate(offset)
            .map_or(offset..offset, |(paragraph, row, _)| {
                paragraph.start + paragraph.rows[row]
                    ..paragraph.start + Self::row_end(paragraph, row)
            })
    }

    /// The areas behind a selection, for text that starts at `origin`.
    pub(crate) fn selection(
        &self,
        range: Range<usize>,
        origin: Point<Pixels>,
        width: Pixels,
    ) -> Vec<Bounds<Pixels>> {
        let start = self.position(range.start);
        let end = self.position(range.end);
        let area = |left: Pixels, right: Pixels, top: Pixels, height: Pixels| {
            Bounds::new(origin + point(left, top), size(right - left, height))
        };
        if start.y == end.y {
            return vec![area(start.x, end.x, start.y, self.line_height)];
        }
        let below_start = start.y + self.line_height;
        vec![
            area(start.x, width, start.y, self.line_height),
            area(px(0.), width, below_start, end.y - below_start),
            area(px(0.), end.x, end.y, self.line_height),
        ]
    }
}
