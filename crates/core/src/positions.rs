use crate::RangeError;

/// A zero-based editor location. Columns count UTF-16 code units, not screen cells.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Position {
    pub line: u32,
    pub character: u32,
}

/// Line starts in a single immutable source revision. Only CR, LF and CRLF end lines.
#[derive(Debug)]
pub struct LineIndex<'a> {
    text: &'a str,
    starts: Vec<u32>,
}

impl<'a> LineIndex<'a> {
    /// Index the source once, preserving any empty line after a final line break.
    pub fn new(text: &'a str) -> Result<Self, RangeError> {
        u32::try_from(text.len()).map_err(|_| RangeError::OffsetOverflow)?;
        let mut starts = vec![0];
        let bytes = text.as_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\n' || (b == b'\r' && bytes.get(i + 1) != Some(&b'\n')) {
                // All offsets fit after the length check above.
                starts.push((i + 1) as u32);
            }
        }
        Ok(Self { text, starts })
    }

    /// Convert a byte boundary. A cut through a scalar or CRLF returns
    /// [`RangeError::NotCharBoundary`]. The position at EOF is valid.
    pub fn position(&self, byte: u32) -> Result<Position, RangeError> {
        let end = byte as usize;
        if end > self.text.len() {
            return Err(RangeError::OutOfBounds);
        }
        let line = self.starts.partition_point(|&start| start <= byte) - 1;
        let start = self.starts[line] as usize;
        let prefix = self
            .text
            .get(start..end)
            .ok_or(RangeError::NotCharBoundary)?;
        if prefix.ends_with('\r') {
            // A standalone CR would already have started a new line.
            return Err(RangeError::NotCharBoundary);
        }
        Ok(Position {
            line: line as u32,
            character: prefix.encode_utf16().count() as u32,
        })
    }

    /// Resolve a UTF-16 position, clamping columns beyond the line to its content end.
    /// Missing lines return [`RangeError::OutOfBounds`]. Half of a surrogate pair
    /// returns [`RangeError::NotCharBoundary`].
    pub fn offset(&self, pos: Position) -> Result<u32, RangeError> {
        let lines = self
            .starts
            .get(pos.line as usize..)
            .ok_or(RangeError::OutOfBounds)?;
        let (&start, rest) = lines.split_first().ok_or(RangeError::OutOfBounds)?;
        let end = rest.first().map_or(self.text.len(), |&next| next as usize);
        let content = self.text[start as usize..end].trim_end_matches(['\r', '\n']);
        let mut remaining = pos.character;
        for (i, ch) in content.char_indices() {
            if remaining == 0 {
                return Ok(start + i as u32);
            }
            remaining = remaining
                .checked_sub(ch.len_utf16() as u32)
                .ok_or(RangeError::NotCharBoundary)?;
        }
        Ok(start + content.len() as u32)
    }
}
