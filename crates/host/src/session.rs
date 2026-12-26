use crate::{
    FileInput, InputError, MAX_INPUT_BYTES, PairFile, PairRoot, Snapshot, Stamp, Unavailable, Work,
};
use std::sync::Arc;

/// Ordered, full-text notifications for one editor window.
#[derive(Clone, Debug)]
pub enum Event {
    Open {
        file: PairFile,
        version: i32,
        text: Arc<str>,
    },
    Change {
        file: PairFile,
        version: i32,
        text: Arc<str>,
    },
    Close(PairFile),
    Refresh,
}

/// The sole owner of the saved and unsaved state for one editor window.
pub struct Session {
    root: PairRoot,
    current: Snapshot,
    pending: bool,
}

impl Session {
    pub fn new(root: PairRoot) -> Self {
        let current = Snapshot::new(root.read());
        Self {
            root,
            current,
            pending: true,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.current.clone()
    }

    /// Compare the whole pair, even for requests about just one file.
    pub fn is_current(&self, stamp: &Stamp) -> bool {
        self.current.stamp() == stamp
    }

    /// The initial pair and each accepted revision need analysis. Take only the
    /// latest snapshot when a background worker is available. Foreground
    /// requests keep their own coordinates and never consume this flag.
    pub fn take_background(&mut self) -> Option<Work> {
        std::mem::take(&mut self.pending).then(|| self.work())
    }

    /// Apply a complete event or leave the session untouched on rejection.
    pub fn apply(&mut self, event: Event) -> Result<Snapshot, InputError> {
        let mut next = self.snapshot();
        match event {
            Event::Open {
                file,
                version,
                text,
            } => {
                if next.version(file).is_some() {
                    return Err(InputError::AlreadyOpen(file));
                }
                next.replace(file, overlay(file, text), Some(version))?;
            }
            Event::Change {
                file,
                version,
                text,
            } => {
                let current = next.version(file).ok_or(InputError::Closed(file))?;
                if version <= current {
                    return Err(InputError::OutOfOrder {
                        file,
                        current,
                        incoming: version,
                    });
                }
                next.replace(file, overlay(file, text), Some(version))?;
            }
            Event::Close(file) => {
                if next.version(file).is_none() {
                    return Err(InputError::Closed(file));
                }
                next.replace(file, self.root.read_file(file), None)?;
            }
            Event::Refresh => self.refresh(&mut next)?,
        }
        self.pending |= !self.is_current(next.stamp());
        self.current = next;
        Ok(self.snapshot())
    }

    fn refresh(&self, next: &mut Snapshot) -> Result<(), InputError> {
        use PairFile::{Caller, Provider};
        match (next.version(Caller), next.version(Provider)) {
            (Some(_), Some(_)) => Ok(()),
            (Some(_), None) => next.replace(Provider, self.root.read_file(Provider), None),
            (None, Some(_)) => next.replace(Caller, self.root.read_file(Caller), None),
            (None, None) => {
                let saved = self.root.read();
                next.replace(Caller, saved.caller().clone(), None)?;
                next.replace(Provider, saved.provider().clone(), None)
            }
        }
    }
}

fn overlay(file: PairFile, text: Arc<str>) -> FileInput {
    // Even unavailable open text owns the slot until a newer change or close.
    if text.len() > MAX_INPUT_BYTES {
        FileInput::unavailable(file.id(), Unavailable::TooLarge)
    } else {
        FileInput::available(file.id(), text)
    }
}
