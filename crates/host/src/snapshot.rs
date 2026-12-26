use crate::{FileInput, InputError, PairFile, PairInput, Stamp};

/// Immutable view of a single pair. Clones share their source text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    input: PairInput,
    stamp: Stamp,
}

impl Snapshot {
    pub(crate) fn new(input: PairInput) -> Self {
        let stamp = Stamp::new(input.target());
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
        self.stamp.version(file)
    }

    /// Increases on each open, even when both the text and version repeat.
    pub fn open_generation(&self, file: PairFile) -> u64 {
        self.stamp.open_generation(file)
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
        self.stamp.advance(file, version, changed)?;
        if changed {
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
