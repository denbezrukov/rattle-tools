use crate::{FileId, FileInput, PairInput, TargetId, Unavailable, disk};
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
    pub(crate) fn index(self) -> usize {
        match self {
            Self::Caller => 0,
            Self::Provider => 1,
        }
    }

    fn disk_input(self, source: Result<String, Unavailable>) -> FileInput {
        match source {
            Ok(text) => FileInput::available(self.id(), text),
            Err(reason) => FileInput::unavailable(self.id(), reason),
        }
    }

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

/// An invalid workspace or edit. File availability is recorded separately
/// on each input so that errors in the partner file remain visible.
#[derive(Debug)]
pub enum InputError {
    Root(io::Error),
    AlreadyOpen(PairFile),
    Closed(PairFile),
    OutOfOrder {
        file: PairFile,
        current: i32,
        incoming: i32,
    },
    RevisionOverflow,
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root(err) => write!(f, "Cannot open the selected pair folder ({err})"),
            Self::AlreadyOpen(file) => write!(f, "{} is already open", file.path()),
            Self::Closed(file) => write!(f, "{} is closed", file.path()),
            Self::OutOfOrder {
                file,
                current,
                incoming,
            } => write!(
                f,
                "{} needs a version newer than {current}, received {incoming}",
                file.path()
            ),
            Self::RevisionOverflow => {
                f.write_str("The editing session has exhausted its revisions")
            }
        }
    }
}

impl std::error::Error for InputError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Root(err) => Some(err),
            _ => None,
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

    pub(crate) fn read_file(&self, file: PairFile) -> FileInput {
        file.disk_input(disk::read_one(&self.directory, file))
    }

    /// Reopen both inputs. External writers may change one file while the
    /// other is being read. The resulting in-memory pair is immutable.
    pub fn read(&self) -> PairInput {
        let [caller, provider] = disk::read(&self.directory);
        PairInput::new(
            TargetId(1),
            PairFile::Caller.disk_input(caller),
            PairFile::Provider.disk_input(provider),
        )
        .expect("the two fixed roles have distinct IDs")
    }
}
