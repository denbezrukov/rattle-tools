//! All project reads go through fixed, descriptor-relative names.

use crate::{PairFile, Unavailable};
use std::{fs::File, io, path::Path};

type Source = Result<String, Unavailable>;

#[cfg(not(unix))]
pub(super) fn open(_: &Path) -> io::Result<File> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Pair loading requires Unix",
    ))
}

#[cfg(not(unix))]
pub(super) fn read(_: &File) -> [Source; 2] {
    [Err(Unavailable::Io), Err(Unavailable::Io)]
}

#[cfg(unix)]
pub(super) use unix::{open, read, read_one};

#[cfg(not(unix))]
pub(super) fn read_one(_: &File, _: PairFile) -> Source {
    Err(Unavailable::Io)
}

#[cfg(unix)]
mod unix {
    use super::*;
    use crate::MAX_INPUT_BYTES;
    use rustix::fs::{self, AtFlags, FileType, Mode, OFlags, Stat};
    use std::{io::Read, path::PathBuf};

    fn flags() -> OFlags {
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY
    }

    pub(crate) fn open(path: &Path) -> io::Result<File> {
        // Strip a trailing slash or dot so NOFOLLOW applies to the selected
        // directory itself. Its ancestors are chosen by the user.
        let root: PathBuf = path.components().collect();
        Ok(fs::open(root, flags() | OFlags::DIRECTORY, Mode::empty())?.into())
    }

    fn reason(err: impl Into<io::Error>) -> Unavailable {
        match err.into().kind() {
            io::ErrorKind::NotFound => Unavailable::Missing,
            io::ErrorKind::PermissionDenied => Unavailable::Denied,
            io::ErrorKind::NotADirectory | io::ErrorKind::IsADirectory => Unavailable::NotRegular,
            _ => Unavailable::Io,
        }
    }

    fn same_object(a: &Stat, b: &Stat) -> bool {
        a.st_dev == b.st_dev && a.st_ino == b.st_ino
    }

    fn check(stat: &Stat, kind: FileType) -> Result<(), Unavailable> {
        let actual = FileType::from_raw_mode(stat.st_mode);
        if actual == FileType::Symlink {
            return Err(Unavailable::Aliased);
        }
        if actual != kind {
            return Err(Unavailable::NotRegular);
        }
        if kind == FileType::RegularFile {
            if stat.st_nlink != 1 {
                return Err(Unavailable::Aliased);
            }
            if !(0..=MAX_INPUT_BYTES as i64).contains(&stat.st_size) {
                return Err(Unavailable::TooLarge);
            }
        }
        Ok(())
    }

    // Reject known special files before opening them. NOFOLLOW and the
    // descriptor check are still required if the entry changes during open.
    fn child(dir: &File, name: &str, kind: FileType) -> Result<(File, Stat), Unavailable> {
        let entry = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).map_err(reason)?;
        check(&entry, kind)?;
        let mut options = flags();
        if kind == FileType::Directory {
            options |= OFlags::DIRECTORY;
        }
        let file = File::from(fs::openat(dir, name, options, Mode::empty()).map_err(reason)?);
        let actual = fs::fstat(&file).map_err(reason)?;
        check(&actual, kind)?;
        if !same_object(&actual, &entry) {
            return Err(Unavailable::Io);
        }
        Ok((file, actual))
    }

    struct Selected<'a> {
        root: &'a File,
        folder: &'static str,
        parent: File,
        name: &'static str,
        file: File,
        initial: Stat,
    }

    impl<'a> Selected<'a> {
        fn select(root: &'a File, role: PairFile) -> Result<Self, Unavailable> {
            let (folder, name) = role
                .path()
                .split_once('/')
                .expect("fixed two-component path");
            let (parent, _) = child(root, folder, FileType::Directory)?;
            let (file, initial) = child(&parent, name, FileType::RegularFile)?;
            Ok(Self {
                root,
                folder,
                parent,
                name,
                file,
                initial,
            })
        }

        fn validate(&self) -> Result<(), Unavailable> {
            let parent =
                fs::statat(self.root, self.folder, AtFlags::SYMLINK_NOFOLLOW).map_err(reason)?;
            let entry =
                fs::statat(&self.parent, self.name, AtFlags::SYMLINK_NOFOLLOW).map_err(reason)?;
            let now = fs::fstat(&self.file).map_err(reason)?;
            check(&now, FileType::RegularFile)?;
            if !same_object(&parent, &fs::fstat(&self.parent).map_err(reason)?)
                || !same_object(&entry, &now)
                || now.st_size != self.initial.st_size
                || now.st_mtime != self.initial.st_mtime
                || now.st_mtime_nsec != self.initial.st_mtime_nsec
                || now.st_ctime != self.initial.st_ctime
                || now.st_ctime_nsec != self.initial.st_ctime_nsec
            {
                return Err(Unavailable::Io);
            }
            Ok(())
        }

        fn load(mut self) -> Source {
            self.validate()?;
            let len = self.initial.st_size as usize;
            // Keep the actual read bounded even if another writer grows the file.
            let mut bytes = vec![0; len + 1];
            let mut used = 0;
            loop {
                match self.file.read(&mut bytes[used..]) {
                    Ok(0) if used < len => return Err(Unavailable::Io),
                    Ok(n) => used += n,
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                    Err(err) => return Err(reason(err)),
                }
                if used >= len {
                    break;
                }
            }
            self.validate()?;
            if used != len {
                return Err(Unavailable::Io);
            }
            bytes.truncate(used);
            String::from_utf8(bytes).map_err(|_| Unavailable::InvalidUtf8)
        }
    }

    pub(crate) fn read_one(root: &File, file: PairFile) -> Source {
        Selected::select(root, file)?.load()
    }

    pub(crate) fn read(root: &File) -> [Source; 2] {
        let a = Selected::select(root, PairFile::Caller);
        let b = Selected::select(root, PairFile::Provider);
        if let (Ok(caller), Ok(provider)) = (&a, &b)
            && same_object(&caller.initial, &provider.initial)
        {
            return [Err(Unavailable::Aliased), Err(Unavailable::Aliased)];
        }
        [a.and_then(Selected::load), b.and_then(Selected::load)]
    }
}
