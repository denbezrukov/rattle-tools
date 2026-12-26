use crate::{InputError, PairFile, TargetId};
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

impl Stamp {
    pub(crate) fn new(target: TargetId) -> Self {
        Self {
            session: SessionId(Arc::new(())),
            target,
            generation: 0,
            files: [Document::default(); 2],
        }
    }

    pub(crate) fn version(&self, file: PairFile) -> Option<i32> {
        self.files[file.index()].version
    }

    pub(crate) fn open_generation(&self, file: PairFile) -> u64 {
        self.files[file.index()].open_generation
    }

    pub(crate) fn advance(
        &mut self,
        file: PairFile,
        version: Option<i32>,
        changed: bool,
    ) -> Result<(), InputError> {
        let doc = &mut self.files[file.index()];
        if !changed && doc.version == version {
            return Ok(());
        }
        let generation = self
            .generation
            .checked_add(1)
            .ok_or(InputError::RevisionOverflow)?;
        self.generation = generation;
        if doc.version.is_none() && version.is_some() {
            // Clients can count opens for each URI independently, even when
            // the two files are opened in opposite orders. This count cannot
            // exceed the checked session generation.
            doc.open_generation += 1;
        }
        doc.version = version;
        if changed {
            doc.content_revision = generation;
        }
        Ok(())
    }
}
