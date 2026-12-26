use crate::{FileInput, InputError, PairFile, PairInput, TargetId};
use std::sync::Arc;

/// One identity allocation per session, shared only by its snapshots. A stamp
/// can outlive the session without keeping the root or any source bytes alive.
#[derive(Clone, Debug)]
struct SessionId(Arc<()>);

impl PartialEq for SessionId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for SessionId {}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Document {
    content_revision: u64,
    open_generation: u64,
    version: Option<i32>,
}

/// Covers both files, including the provider when only the caller is queried.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stamp {
    session: SessionId,
    target: TargetId,
    generation: u64,
    files: [Document; 2],
}

/// Immutable view of a single pair. Clones share their source text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    input: PairInput,
    stamp: Stamp,
}

impl Snapshot {
    pub(crate) fn new(input: PairInput) -> Self {
        let stamp = Stamp {
            session: SessionId(Arc::new(())),
            target: input.target(),
            generation: 0,
            files: [Document::default(); 2],
        };
        Self { input, stamp }
    }

    pub fn input(&self) -> &PairInput {
        &self.input
    }

    pub fn stamp(&self) -> &Stamp {
        &self.stamp
    }

    /// The editor version, or None while the saved file owns this slot.
    pub fn version(&self, file: PairFile) -> Option<i32> {
        self.stamp.files[file.index()].version
    }

    /// Increases on each open, even when both the text and version repeat.
    pub fn open_generation(&self, file: PairFile) -> u64 {
        self.stamp.files[file.index()].open_generation
    }

    pub(crate) fn replace(
        &mut self,
        file: PairFile,
        input: FileInput,
        version: Option<i32>,
    ) -> Result<(), InputError> {
        let previous = match file {
            PairFile::Caller => self.input.caller(),
            PairFile::Provider => self.input.provider(),
        };
        let changed = *previous != input;
        let doc = &mut self.stamp.files[file.index()];
        if !changed && doc.version == version {
            return Ok(());
        }
        let generation = self
            .stamp
            .generation
            .checked_add(1)
            .ok_or(InputError::RevisionOverflow)?;
        self.stamp.generation = generation;
        if doc.version.is_none() && version.is_some() {
            // Clients can count opens for each URI independently, even when
            // the two files are opened in opposite orders. This count cannot
            // exceed the checked session generation.
            doc.open_generation += 1;
        }
        doc.version = version;
        if changed {
            doc.content_revision = generation;
            let (caller, provider) = match file {
                PairFile::Caller => (input, self.input.provider().clone()),
                PairFile::Provider => (self.input.caller().clone(), input),
            };
            self.input = PairInput::new(self.input.target(), caller, provider)
                .expect("each selected slot retains its file identity");
        }
        Ok(())
    }
}
