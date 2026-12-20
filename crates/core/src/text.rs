use core::fmt;

/// Identifies a source file within a snapshot.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct FileId(pub u32);

/// Identifies a build target within a snapshot.
///
/// ```compile_fail,E0308
/// use rattle_tools_core::{FileId, TargetId};
/// let target: TargetId = FileId(0);
/// ```
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TargetId(pub u32);

/// A half-open UTF-8 byte range, valid for the source revision it was checked against.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Span {
    start: u32,
    end: u32,
}

impl Span {
    /// Checks that `start..end` can be stored and safely sliced from `text`.
    /// Empty spans are valid at any character boundary, including the end of the file.
    pub fn checked(text: &str, start: usize, end: usize) -> Result<Self, RangeError> {
        if start > end {
            return Err(RangeError::Reversed);
        }
        let span = Self {
            start: u32::try_from(start).map_err(|_| RangeError::OffsetOverflow)?,
            end: u32::try_from(end).map_err(|_| RangeError::OffsetOverflow)?,
        };
        if end > text.len() {
            return Err(RangeError::OutOfBounds);
        }
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(RangeError::NotCharBoundary);
        }
        Ok(span)
    }

    /// Inclusive byte offset.
    pub const fn start(self) -> u32 {
        self.start
    }

    /// Exclusive byte offset.
    pub const fn end(self) -> u32 {
        self.end
    }
}

/// Why a source range could not be represented.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RangeError {
    Reversed,
    OffsetOverflow,
    OutOfBounds,
    NotCharBoundary,
}

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Reversed => "range starts after its end",
            Self::OffsetOverflow => "byte offset exceeds u32::MAX",
            Self::OutOfBounds => "byte offset exceeds the length of the source",
            Self::NotCharBoundary => "byte offset splits a UTF-8 character",
        })
    }
}

impl core::error::Error for RangeError {}
