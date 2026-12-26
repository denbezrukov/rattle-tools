//! Public locations and suggestions are owned. Only this module sees
//! handles into a particular build's declaration table.

use crate::{
    Analysis, Coverage, DiagnosticCause as Cause, FileDiagnostic, FileId, PairInput, Pass, Site,
    Span, SpecIndex, TargetId,
};
use std::{borrow::Cow, collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FilePosition {
    pub target: TargetId,
    pub file: FileId,
    pub byte: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Location {
    pub file: FileId,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lookup {
    Exact(Location),
    /// A complete inventory contains no public declaration of this name.
    Absent,
    Ambiguous,
    /// Coverage records the reason this lookup could not be decided.
    Unknown,
    /// The position does not select a member in this caller.
    NoSite,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Suggestion {
    /// The declaration's written name, including any required escapes.
    pub name: String,
    /// Replace this caller span. Empty for an unfinished dot.
    pub replacement: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Answer<T> {
    pub value: T,
    pub coverage: Coverage,
}

struct Handle {
    table: Arc<[Span]>,
    slot: usize,
}

#[derive(Default)]
pub(crate) struct Queries {
    signatures: Arc<[Span]>,
    // A competing signature makes an entry ambiguous. Equations never
    // enter this map, so they cannot duplicate or move a destination.
    names: BTreeMap<String, Option<Handle>>,
    complete: bool,
    sites: Vec<(Site, Lookup)>,
}

fn written(text: &str, span: Span) -> &str {
    &text[span.start() as usize..span.end() as usize]
}

fn canonical(name: &str) -> Cow<'_, str> {
    if name.contains('«') {
        Cow::Owned(name.replace(['«', '»'], ""))
    } else {
        Cow::Borrowed(name)
    }
}

impl Queries {
    pub(crate) fn from_headers(text: &str, index: &SpecIndex) -> Self {
        let signatures: Arc<[Span]> = index.exports().iter().map(|e| e.name).collect();
        let mut names = BTreeMap::new();
        for (slot, &span) in signatures.iter().enumerate() {
            names
                .entry(canonical(written(text, span)).into_owned())
                .and_modify(|entry| *entry = None)
                .or_insert_with(|| {
                    Some(Handle {
                        table: Arc::clone(&signatures),
                        slot,
                    })
                });
        }
        Self {
            signatures,
            names,
            complete: index.is_complete(),
            sites: Vec::new(),
        }
    }

    fn signature(&self, handle: &Handle) -> Option<Span> {
        // Sharing the underlying allocation keeps its identity alive,
        // even across a rebuild from byte-for-byte identical source.
        if !Arc::ptr_eq(&self.signatures, &handle.table) {
            return None;
        }
        self.signatures.get(handle.slot).copied()
    }

    fn lookup(&self, name: &str, file: FileId) -> Lookup {
        match self.names.get(canonical(name).as_ref()) {
            Some(Some(handle)) => self.signature(handle).map_or(Lookup::Unknown, |span| {
                Lookup::Exact(Location { file, span })
            }),
            Some(None) => Lookup::Ambiguous,
            None if self.complete => Lookup::Absent,
            None => Lookup::Unknown,
        }
    }

    pub(crate) fn link(
        &mut self,
        input: &PairInput,
        sites: Vec<Site>,
        diagnostics: &mut Vec<FileDiagnostic>,
    ) {
        let Ok(text) = input.caller().text() else {
            return;
        };
        self.sites.reserve(sites.len());
        for site in sites {
            let lookup = if let Some(span) = site.member {
                let found = self.lookup(written(text, span), input.provider().id());
                let cause = match found {
                    Lookup::Absent => Some(Cause::MissingMember),
                    Lookup::Ambiguous => Some(Cause::AmbiguousMember),
                    _ => None,
                };
                if let Some(cause) = cause {
                    diagnostics.push(FileDiagnostic {
                        file: input.caller().id(),
                        origin: Pass::References,
                        diagnostic: cause.at(span),
                    });
                }
                found
            } else {
                Lookup::NoSite
            };
            self.sites.push((site, lookup));
        }
    }
}

impl Analysis {
    fn site(&self, at: FilePosition) -> Option<(Site, Lookup)> {
        let caller = self.input().caller();
        if self.input().target() != at.target
            || caller.id() != at.file
            || !caller.text().ok()?.is_char_boundary(at.byte as usize)
        {
            return None;
        }
        let sites = &self.queries.sites;
        let end = sites.partition_point(|(s, _)| s.insertion.start() <= at.byte);
        let &(site, result) = sites[..end].last()?;
        let limit = site.member.unwrap_or(site.insertion).end();
        (at.byte <= limit).then_some((site, result))
    }

    /// A definition selects only bytes inside the written member.
    pub fn definition(&self, at: FilePosition) -> Answer<Lookup> {
        let value = match self.site(at) {
            Some((site, result)) if site.member.is_some_and(|s| at.byte < s.end()) => result,
            _ => Lookup::NoSite,
        };
        Answer {
            value,
            coverage: *self.coverage(),
        }
    }

    /// Complete a prefix up to and including the end of the member.
    /// The replacement covers the whole old name, never a following brace.
    pub fn complete(&self, at: FilePosition) -> Answer<Vec<Suggestion>> {
        let mut value = Vec::new();
        if let Some((site, _)) = self.site(at)
            && let Ok(caller) = self.input().caller().text()
            && let Ok(provider) = self.input().provider().text()
        {
            let replacement = site.member.unwrap_or(site.insertion);
            let prefix = canonical(&caller[replacement.start() as usize..at.byte as usize]);
            let start = std::ops::Bound::Included(prefix.as_ref());
            for (name, handle) in self
                .queries
                .names
                .range::<str, _>((start, std::ops::Bound::Unbounded))
            {
                if !name.starts_with(prefix.as_ref()) {
                    break;
                }
                if let Some(span) = handle.as_ref().and_then(|h| self.queries.signature(h)) {
                    value.push(Suggestion {
                        name: written(provider, span).to_owned(),
                        replacement,
                    });
                }
            }
        }
        Answer {
            value,
            coverage: *self.coverage(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{FileId, FileInput, Limits, PairInput, TargetId, analyze};

    #[test]
    fn stale_handle() {
        let input = PairInput::new(
            TargetId(2),
            FileInput::available(FileId(1), ""),
            FileInput::available(FileId(2), "pub x : T\n"),
        )
        .unwrap();
        let first = analyze(&input, Limits::default());
        let next = analyze(&input, Limits::default());
        let handle = first.queries.names["x"].as_ref().unwrap();
        assert!(first.queries.signature(handle).is_some());
        assert_eq!(next.queries.signature(handle), None);
    }
}
