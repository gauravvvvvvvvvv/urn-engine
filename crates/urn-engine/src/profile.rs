// SPDX-License-Identifier: MPL-2.0
//! Single-writer opt-in profile directory for the Windows preview.
//! The caller must select a trusted local directory, not a shared or hostile path.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

const LOCK: &str = ".urn-profile-lock";
const MARKER: &str = ".urn-profile-format";
const FORMAT: &[u8] = b"URN-SERVO-PROFILE-1\n";

pub(crate) struct ProfileDirectory {
    path: PathBuf,
    _lock: File,
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

impl ProfileDirectory {
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        // Do not create directories on behalf of the caller or adopt a
        // nonempty, unmarked directory belonging to another application.
        let path = fs::canonicalize(path)?;
        if !path.is_dir() {
            return Err(invalid("profile must be an existing directory"));
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(path.join(LOCK))?;
        let marker = path.join(MARKER);
        match File::open(&marker) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take((FORMAT.len() + 1) as u64)
                    .read_to_end(&mut bytes)?;
                if bytes != FORMAT {
                    return Err(invalid("unknown URN profile format"));
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                for entry in fs::read_dir(&path)? {
                    if entry?.file_name() != LOCK {
                        return Err(invalid("refusing to adopt a nonempty directory"));
                    }
                }
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(marker)?;
                file.write_all(FORMAT)?;
                file.sync_all()?;
            }
            Err(error) => return Err(error),
        }
        Ok(Self { path, _lock: lock })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn directory() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("urn-profile-{}-{nonce}", std::process::id()));
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn dedicated_directory_has_exclusive_writer_and_reopens() {
        let path = directory();
        let profile = ProfileDirectory::open(&path).unwrap();
        assert_eq!(profile.path(), fs::canonicalize(&path).unwrap());
        assert!(ProfileDirectory::open(&path).is_err());
        drop(profile);
        let reopened = ProfileDirectory::open(&path).unwrap();
        drop(reopened);
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rejects_unrelated_files_and_unknown_format() {
        let path = directory();
        fs::write(path.join("unrelated.txt"), b"preserve").unwrap();
        assert!(ProfileDirectory::open(&path).is_err());
        assert_eq!(fs::read(path.join("unrelated.txt")).unwrap(), b"preserve");
        fs::remove_file(path.join("unrelated.txt")).unwrap();
        fs::write(path.join(MARKER), b"future-format").unwrap();
        assert!(ProfileDirectory::open(&path).is_err());
        assert_eq!(fs::read(path.join(MARKER)).unwrap(), b"future-format");
        fs::remove_dir_all(path).unwrap();
    }
}
