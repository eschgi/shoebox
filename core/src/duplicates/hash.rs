//! Files that are the same byte for byte: only a file whose size another file in the library shares can be one, so
//! only those are read, whole, and their SHA-256 kept with the stamp it was taken at.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// What a file is, to be hashed: an item (`item`) or another file (`file`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToHash {
    pub item: bool,
    pub id: i64,
    pub stamp: i64,
    pub path: PathBuf,
    pub size_bytes: u64,
}

/// What hashing a file came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Hashed {
    Done([u8; 32]),
    /// Not there (moved or deleted since the scan): its folder is scanned again.
    Gone,
    /// There, but it cannot be read (locked, refused): tried again once it changes.
    Unreadable,
    /// Stopped before the end: nothing is kept.
    Stopped,
}

/// The SHA-256 of a file's bytes, read a mebibyte at a time while `keep_going` says so.
pub(crate) fn sha256(path: &Path, keep_going: &dyn Fn() -> bool) -> Hashed {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Hashed::Gone,
        Err(error) => {
            log::warn!("could not read {} to compare it: {error}", path.display());
            return Hashed::Unreadable;
        }
    };
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        if !keep_going() {
            return Hashed::Stopped;
        }
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => hasher.update(&buffer[..read]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => {
                log::warn!("could not read {} to compare it: {error}", path.display());
                return Hashed::Unreadable;
            }
        }
    }
    Hashed::Done(hasher.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_bytes_have_the_same_hash() {
        let dir = tempfile::tempdir().unwrap();
        let bytes: Vec<u8> = (0..3_000_000u32).map(|index| (index % 251) as u8).collect();
        std::fs::write(dir.path().join("a.bin"), &bytes).unwrap();
        std::fs::write(dir.path().join("b.bin"), &bytes).unwrap();
        let mut other = bytes.clone();
        other[2_500_000] ^= 1;
        std::fs::write(dir.path().join("c.bin"), &other).unwrap();
        let hash = |name: &str| sha256(&dir.path().join(name), &|| true);
        assert_eq!(hash("a.bin"), hash("b.bin"));
        assert_ne!(hash("a.bin"), hash("c.bin"));
        let Hashed::Done(digest) = hash("a.bin") else {
            panic!("not hashed");
        };
        assert_eq!(digest.to_vec(), Sha256::digest(&bytes).to_vec());
        assert_eq!(hash("gone.bin"), Hashed::Gone);
        assert_eq!(sha256(&dir.path().join("a.bin"), &|| false), Hashed::Stopped);
    }
}
