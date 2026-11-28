//! Byte offsets → LSP positions (zero-based line, UTF-16 column).
//!
//! Both IDE shells index documents in UTF-16 code units, so every IR range is converted
//! here, once.

use oxidoscope_ir::{Position, Range};

pub struct LineIndex<'a> {
    text: &'a str,
    /// Byte offset of the first character of each line.
    line_starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut line_starts = vec![0];
        line_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Self { text, line_starts }
    }

    /// `offset` must lie on a char boundary; offsets past the end clamp to the end.
    pub fn position(&self, offset: usize) -> Position {
        let offset = offset.min(self.text.len());
        let line = self.line_starts.partition_point(|&start| start <= offset) - 1;
        let start = self.line_starts[line];
        let character = self.text[start..offset].encode_utf16().count();
        Position {
            line: line as u32,
            character: character as u32,
        }
    }

    pub fn range(&self, start: usize, end: usize) -> Range {
        Range {
            start: self.position(start),
            end: self.position(end),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(line: u32, character: u32) -> Position {
        Position { line, character }
    }

    #[test]
    fn ascii() {
        let index = LineIndex::new("fn a() {}\nfn b() {}\n");
        assert_eq!(index.position(0), pos(0, 0));
        assert_eq!(index.position(3), pos(0, 3));
        assert_eq!(index.position(10), pos(1, 0));
        assert_eq!(index.position(13), pos(1, 3));
    }

    #[test]
    fn end_of_text_and_past_it() {
        let text = "ab\ncd";
        let index = LineIndex::new(text);
        assert_eq!(index.position(text.len()), pos(1, 2));
        assert_eq!(index.position(999), pos(1, 2));
    }

    #[test]
    fn multibyte_utf8_counts_one_utf16_unit() {
        // 'é' is 2 bytes in UTF-8, 1 unit in UTF-16.
        let text = "let café = 1;";
        let index = LineIndex::new(text);
        assert_eq!(index.position(text.find(" =").unwrap()), pos(0, 8));
    }

    #[test]
    fn emoji_counts_two_utf16_units() {
        // '🦀' is 4 bytes in UTF-8, a surrogate pair (2 units) in UTF-16.
        let text = "let s = \"🦀\"; fn x() {}";
        let index = LineIndex::new(text);
        // `let s = "🦀"; ` is 13 chars but 14 UTF-16 units.
        assert_eq!(index.position(text.find("fn").unwrap()), pos(0, 14));
    }

    #[test]
    fn crlf_keeps_carriage_return_on_previous_line() {
        let text = "fn a() {}\r\nfn b() {}";
        let index = LineIndex::new(text);
        assert_eq!(index.position(text.find("fn b").unwrap()), pos(1, 0));
        assert_eq!(index.position(text.find('\r').unwrap()), pos(0, 9));
    }

    #[test]
    fn tab_is_one_unit() {
        let text = "\tfn a() {}";
        let index = LineIndex::new(text);
        assert_eq!(index.position(1), pos(0, 1));
    }
}
