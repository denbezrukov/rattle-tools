use crate::{FileId, FileInput, PairInput, TargetId, disk};
use std::fs::File;
use std::path::Path;
use std::{fmt, io};

/// Per selected source. This includes the largest surface source at the M1 pin.
pub const MAX_INPUT_BYTES: usize = 4 * 1024 * 1024;

/// Logical roles within the selected pair. No project files can add paths.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PairFile {
    Caller,
    Provider,
}

impl PairFile {
    pub fn path(self) -> &'static str {
        match self {
            Self::Caller => "src/lib.rt",
            Self::Provider => "specs/Lib.antt",
        }
    }

    pub fn id(self) -> FileId {
        match self {
            Self::Caller => FileId(1),
            Self::Provider => FileId(2),
        }
    }
}

/// Failure to establish the workspace. An unavailable source is recorded
/// separately on its own input, so it cannot hide errors in the other file.
#[derive(Debug)]
pub enum InputError {
    Root(io::Error),
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root(err) => write!(f, "Cannot open the selected pair folder ({err})"),
        }
    }
}

impl std::error::Error for InputError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Root(err) => Some(err),
        }
    }
}

/// Holds the directory explicitly selected by the user for the session.
/// Renaming or replacing its old pathname does not redirect an open root.
#[derive(Debug)]
pub struct PairRoot {
    directory: File,
}

impl PairRoot {
    pub fn open(root: &Path) -> Result<Self, InputError> {
        let directory = disk::open(root).map_err(InputError::Root)?;
        Ok(Self { directory })
    }

    /// Reopen both inputs. External writers may change one file while the
    /// other is being read. The resulting in-memory pair is immutable.
    pub fn read(&self) -> PairInput {
        let [caller, provider] = disk::read(&self.directory);
        let input = |file: PairFile, result| match result {
            Ok(text) => FileInput::available(file.id(), text),
            Err(reason) => FileInput::unavailable(file.id(), reason),
        };
        PairInput::new(
            TargetId(1),
            input(PairFile::Caller, caller),
            input(PairFile::Provider, provider),
        )
        .expect("the two fixed roles have distinct IDs")
    }
}
