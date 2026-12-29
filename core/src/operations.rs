//! The operations that touch the disk, each only when the user asks: copying files and folders into a folder, moving
//! them into one, renaming them, making a folder, and moving them to the Recycle Bin. None of them ever replaces a file
//! but `rewrite`, which changes a file's own metadata: its date taken (`taken/write.rs`) or its rotation (`rotation/`).
//! A copy, and a move to another drive, go through a `Transfer`: they tell it how far they are and stop when it says
//! so, leaving no file half copied and no folder in part.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::folders;
use crate::platform;
use crate::transfer::{self, Transfer};

/// Copies a file into a folder under the first of its names that is free (` (2)`, ` (3)` before its extension),
/// keeping its modified time: nothing there is overwritten. Returns the copy.
pub(crate) fn copy_file(source: &Path, destination: &Path, transfer: &Transfer) -> io::Result<PathBuf> {
    copy_into(source, destination, false, transfer)
}

/// Rewrites a file: copies it beside itself under a hidden name (the scan leaves names with a dot out), the system's
/// own copy on Windows bringing its streams and attributes along; lets `write` change the copy; flushes it; and puts it
/// in the file's place. On failure the copy goes and the file stays as it was.
pub(crate) fn rewrite(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let temporary = beside(path)?;
    let result = platform::copy_file_watched(path, &temporary, &mut |_| true)
        .and_then(|()| {
            let mut copy = OpenOptions::new().write(true).open(&temporary)?;
            write(&mut copy)?;
            copy.sync_all()
        })
        .and_then(|()| platform::replace_file(path, &temporary));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// `.IMG_0931.jpg.shoebox-3f9a….tmp`, in the file's folder.
fn beside(path: &Path) -> io::Result<PathBuf> {
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let random = getrandom::u64().map_err(io::Error::other)?;
    Ok(folder.join(format!(".{name}.shoebox-{random:016x}.tmp")))
}

/// Copies a file to a path that must be free, keeping its modified time; `flush` writes it to the disk first.
fn copy_to_path(source: &Path, target: &Path, flush: bool, transfer: &Transfer) -> io::Result<()> {
    let modified = fs::metadata(source)?.modified()?;
    let reserved = OpenOptions::new().write(true).create_new(true).open(target)?;
    drop(reserved);
    fill(source, target, modified, flush, transfer)
}

/// Copies a file's bytes into the path reserved for them, then its modified time, and flushes them to the disk when
/// asked: a copy that fails, or is stopped, leaves nothing behind.
fn fill(source: &Path, target: &Path, modified: SystemTime, flush: bool, transfer: &Transfer) -> io::Result<()> {
    let copied = transfer.copy(source, target).and_then(|()| {
        let copy = File::options().write(true).open(target)?;
        copy.set_modified(modified)?;
        if flush { copy.sync_all() } else { Ok(()) }
    });
    if let Err(error) = copied {
        let _ = fs::remove_file(target);
        return Err(error);
    }
    transfer.file_done();
    Ok(())
}

/// The names a folder may take in a folder, in order: its own, then ` (2)`, ` (3)`.
fn folder_names(name: &str) -> impl Iterator<Item = String> + '_ {
    (1..10_000).map(move |number| match number {
        1 => name.to_string(),
        _ => format!("{name} ({number})"),
    })
}

/// Refuses to put a folder into itself or into a folder below it.
fn not_into_itself(source: &Path, destination: &Path) -> io::Result<()> {
    if folders::contains(source, destination) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a folder cannot go into itself",
        ));
    }
    Ok(())
}

/// Copies a folder with everything in it into a folder, under its name or ` (2)`, ` (3)` where that is taken: nothing
/// is overwritten, links are not followed, and each copy keeps its file's modified time. Returns the copy. A copy that
/// fails or is stopped goes again: a folder is copied whole or not at all.
pub(crate) fn copy_folder(source: &Path, destination: &Path, transfer: &Transfer) -> io::Result<PathBuf> {
    copy_folder_into(source, destination, false, transfer)
}

fn copy_folder_into(source: &Path, destination: &Path, flush: bool, transfer: &Transfer) -> io::Result<PathBuf> {
    not_into_itself(source, destination)?;
    let name = file_name(source)?;
    for candidate in folder_names(&name) {
        let target = destination.join(candidate);
        match fs::create_dir(&target) {
            Ok(()) => {
                if let Err(error) = copy_tree(source, &target, flush, transfer) {
                    let _ = fs::remove_dir_all(&target);
                    return Err(error);
                }
                return Ok(target);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name"))
}

fn copy_tree(source: &Path, target: &Path, flush: bool, transfer: &Transfer) -> io::Result<()> {
    for entry in fs::read_dir(source)? {
        if transfer.stopped() {
            return Err(transfer::stopped());
        }
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let to = target.join(entry.file_name());
        if file_type.is_dir() {
            fs::create_dir(&to)?;
            copy_tree(&entry.path(), &to, flush, transfer)?;
        } else if file_type.is_file() {
            copy_to_path(&entry.path(), &to, flush, transfer)?;
        }
    }
    Ok(())
}

/// Moves a folder into a folder under its name or a numbered one, and returns where it is now. On the same drive it is
/// renamed, at once; across drives all of it is copied and flushed to the disk first, and only then does the original
/// go, so that a failure or a stop leaves it whole where it was. What of the original could not go stays there.
pub(crate) fn move_folder(source: &Path, destination: &Path, transfer: &Transfer) -> io::Result<PathBuf> {
    not_into_itself(source, destination)?;
    let name = file_name(source)?;
    for candidate in folder_names(&name) {
        let target = destination.join(candidate);
        match platform::rename_no_replace(source, &target) {
            Ok(()) => return Ok(target),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
                let copy = copy_folder_into(source, destination, true, transfer)?;
                if let Err(error) = fs::remove_dir_all(source) {
                    log::warn!("{} was copied, but not all of it could go: {error}", source.display());
                }
                return Ok(copy);
            }
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name"))
}

/// Whether a file or a folder may be called this: not empty, no path in it and nothing Windows refuses in a name (`<
/// > : " / \ | ? *`, a control character, a trailing dot or space, `CON`, `NUL`, `COM1` and their kin).
pub(crate) fn valid_name(name: &str) -> bool {
    const RESERVED: &[&str] = &[
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1",
        "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_lowercase();
    !name.trim().is_empty()
        && name.len() <= 255
        && name != "."
        && name != ".."
        && !name.ends_with('.')
        && !name.ends_with(' ')
        && !name.starts_with(' ')
        && !name.chars().any(|character| {
            character.is_control() || matches!(character, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        && !RESERVED.contains(&stem.as_str())
}

/// Renames a file or a folder in its folder, and returns its path now. A name taken fails with `AlreadyExists`: nothing
/// is replaced. Only the case changing renames the same file.
pub(crate) fn rename(path: &Path, name: &str) -> io::Result<PathBuf> {
    if !valid_name(name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a name a file can have",
        ));
    }
    let target = path.with_file_name(name);
    if case_only(path, &target) {
        fs::rename(path, &target)?;
    } else {
        platform::rename_no_replace(path, &target)?;
    }
    Ok(target)
}

/// Whether a new name changes only the case of the old one, for the same file: Windows' names ignore their case.
#[cfg(windows)]
fn case_only(path: &Path, target: &Path) -> bool {
    path != target && folders::key(path) == folders::key(target)
}

/// Whether a new name changes only the case of the old one, for the same file, as on a disk that ignores the case.
#[cfg(not(windows))]
fn case_only(path: &Path, target: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::metadata(path), fs::metadata(target)) {
        (Ok(a), Ok(b)) => path != target && a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

/// Copies a file into a folder under the first of its names that is free, keeping its modified time; `flush` writes
/// the copy to the disk before it returns. Taking the name first makes sure that no file there is overwritten, not even
/// one made meanwhile.
fn copy_into(source: &Path, destination: &Path, flush: bool, transfer: &Transfer) -> io::Result<PathBuf> {
    let name = file_name(source)?;
    let modified = fs::metadata(source)?.modified()?;
    for candidate in names(&name) {
        let candidate = destination.join(candidate);
        match OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(reserved) => {
                drop(reserved);
                fill(source, &candidate, modified, flush, transfer)?;
                return Ok(candidate);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name"))
}

/// Moves a file into a folder under the first of its names that is free, and returns where it is now. On the same
/// drive it is renamed, which never replaces a file and keeps everything about it. Across drives it is copied with its
/// modified time and flushed to the disk before the original goes: a failure or a stop leaves the original as it was,
/// and a crash at worst both.
pub(crate) fn move_file(source: &Path, destination: &Path, transfer: &Transfer) -> io::Result<PathBuf> {
    let name = file_name(source)?;
    for candidate in names(&name) {
        let target = destination.join(candidate);
        match platform::rename_no_replace(source, &target) {
            Ok(()) => return Ok(target),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
                return move_across(source, destination, transfer);
            }
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name"))
}

/// A move between drives: a flushed copy, then the original removed. When the original cannot go, the copy goes
/// instead, so that the file is in one place only.
fn move_across(source: &Path, destination: &Path, transfer: &Transfer) -> io::Result<PathBuf> {
    let copy = copy_into(source, destination, true, transfer)?;
    let complete = fs::metadata(&copy)?.len() == fs::metadata(source)?.len();
    let removed = if complete {
        fs::remove_file(source)
    } else {
        Err(io::Error::other("the copy is not complete"))
    };
    if let Err(error) = removed {
        let _ = fs::remove_file(&copy);
        return Err(error);
    }
    Ok(copy)
}

fn file_name(path: &Path) -> io::Result<String> {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))
}

/// The names a file may take in a folder, in order: its own, then ` (2)`, ` (3)` before its extension.
pub(crate) fn names(name: &str) -> impl Iterator<Item = String> + '_ {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        _ => (name, None),
    };
    (1..10_000).map(move |number| match (number, extension) {
        (1, _) => name.to_string(),
        (_, Some(extension)) => format!("{stem} ({number}).{extension}"),
        (_, None) => format!("{stem} ({number})"),
    })
}

/// Moves files to the Recycle Bin (the trash elsewhere). Returns which were moved: those that were there before and
/// are gone after. A file already gone is not moved, and leaves the library all the same.
pub(crate) fn move_to_recycle_bin(paths: &[PathBuf]) -> Vec<bool> {
    let present: Vec<bool> = paths.iter().map(|path| path.exists()).collect();
    let existing: Vec<PathBuf> = paths
        .iter()
        .zip(&present)
        .filter(|(_, present)| **present)
        .map(|(path, _)| path.clone())
        .collect();
    if !existing.is_empty() {
        // On Windows `trash` sets COM up for its thread, apartment-threaded, and panics where the thread has COM in the
        // other mode already (RPC_E_CHANGED_MODE), as one that asked Windows for the networks has. A thread of its own
        // has no COM yet, whichever thread asks.
        let recycled = std::thread::Builder::new()
            .name("recycle-bin".to_string())
            .spawn(move || recycle(&existing))
            .map(std::thread::JoinHandle::join);
        match recycled {
            Ok(Ok(())) => {}
            Ok(Err(_)) => log::warn!("moving files to the Recycle Bin failed"),
            Err(error) => log::warn!("could not start moving files to the Recycle Bin: {error}"),
        }
    }
    paths
        .iter()
        .zip(present)
        .map(|(path, present)| present && !path.exists())
        .collect()
}

/// Moves files that are there to the Recycle Bin: all at once, and those still there each on its own, so that one file
/// that cannot go keeps none of the others back.
fn recycle(existing: &[PathBuf]) {
    if let Err(error) = trash::delete_all(existing) {
        log::warn!(
            "could not move all of {} files to the Recycle Bin: {error}",
            existing.len()
        );
        for path in existing.iter().filter(|path| path.exists()) {
            if let Err(error) = trash::delete(path) {
                log::warn!("could not move {} to the Recycle Bin: {error}", path.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    #[test]
    fn copies_and_moves_a_folder_with_what_is_in_it_without_replacing_one() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Trips");
        fs::create_dir_all(source.join("Rome 2025")).unwrap();
        fs::write(source.join("plan.pdf"), b"plan").unwrap();
        fs::write(source.join("Rome 2025").join("IMG_1.jpg"), b"photo").unwrap();
        let destination = dir.path().join("Backup");
        fs::create_dir_all(destination.join("Trips")).unwrap();

        let none = Transfer::unwatched();
        let copy = copy_folder(&source, &destination, &none).unwrap();
        assert_eq!(copy, destination.join("Trips (2)"));
        assert_eq!(fs::read(copy.join("Rome 2025").join("IMG_1.jpg")).unwrap(), b"photo");
        assert_eq!(fs::read(copy.join("plan.pdf")).unwrap(), b"plan");
        assert!(source.join("plan.pdf").exists());

        let moved = move_folder(&source, &destination, &none).unwrap();
        assert_eq!(moved, destination.join("Trips (3)"));
        assert!(!source.exists());
        assert_eq!(fs::read(moved.join("plan.pdf")).unwrap(), b"plan");

        let error = move_folder(&moved, &moved.join("Rome 2025"), &none).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(copy_folder(&moved, &moved, &none).is_err());
    }

    #[test]
    fn renames_without_replacing_and_only_to_names_a_file_can_have() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("IMG_1.jpg");
        fs::write(&file, b"photo").unwrap();
        fs::write(dir.path().join("taken.jpg"), b"other").unwrap();

        let error = rename(&file, "taken.jpg").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(dir.path().join("taken.jpg")).unwrap(), b"other");
        let renamed = rename(&file, "Garden in May.jpg").unwrap();
        assert_eq!(fs::read(&renamed).unwrap(), b"photo");
        assert!(!file.exists());
        let recased = rename(&renamed, "garden in may.jpg").unwrap();
        assert_eq!(fs::read(&recased).unwrap(), b"photo");

        for name in [
            "", " ", "a/b", "a\\b", "what?", "CON", "nul.txt", "dot.", "space ", "..",
        ] {
            assert!(!valid_name(name), "{name:?}");
            assert_eq!(rename(&recased, name).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        }
        for name in [
            "Holiday plans.zip",
            "2026-11 Alps weekend",
            "Über.pdf",
            ".hidden",
            "CONTRACT.pdf",
        ] {
            assert!(valid_name(name), "{name:?}");
        }
    }

    #[test]
    fn copies_without_overwriting_and_keeps_the_modified_time() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let destination = dir.path().join("destination");
        fs::create_dir_all(&source_dir).unwrap();
        fs::create_dir_all(&destination).unwrap();
        let source = source_dir.join("IMG_1.jpg");
        fs::write(&source, b"photo").unwrap();
        let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        File::options()
            .write(true)
            .open(&source)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        fs::write(destination.join("IMG_1.jpg"), b"other").unwrap();

        let none = Transfer::unwatched();
        let copies = [
            copy_file(&source, &destination, &none).unwrap(),
            copy_file(&source, &destination, &none).unwrap(),
        ];
        assert!(copy_file(&source_dir.join("gone.jpg"), &destination, &none).is_err());
        assert_eq!(
            copies,
            [destination.join("IMG_1 (2).jpg"), destination.join("IMG_1 (3).jpg")]
        );
        assert_eq!(fs::read(destination.join("IMG_1.jpg")).unwrap(), b"other");
        assert_eq!(fs::read(destination.join("IMG_1 (2).jpg")).unwrap(), b"photo");
        assert_eq!(fs::read(destination.join("IMG_1 (3).jpg")).unwrap(), b"photo");
        assert_eq!(
            fs::metadata(destination.join("IMG_1 (2).jpg"))
                .unwrap()
                .modified()
                .unwrap(),
            modified
        );
        assert!(!destination.join("gone.jpg").exists());
    }

    #[test]
    fn moves_without_replacing_and_keeps_the_file_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("source");
        let destination = dir.path().join("destination");
        fs::create_dir_all(&source_dir).unwrap();
        fs::create_dir_all(&destination).unwrap();
        let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for name in ["IMG_1.jpg", "IMG_2.jpg", "notes"] {
            let path = source_dir.join(name);
            fs::write(&path, name.as_bytes()).unwrap();
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(modified)
                .unwrap();
        }
        fs::write(destination.join("IMG_1.jpg"), b"other").unwrap();
        fs::write(destination.join("notes"), b"other").unwrap();

        let none = Transfer::unwatched();
        let moved = move_file(&source_dir.join("IMG_1.jpg"), &destination, &none).unwrap();
        assert_eq!(moved, destination.join("IMG_1 (2).jpg"));
        assert_eq!(fs::read(&moved).unwrap(), b"IMG_1.jpg");
        assert_eq!(fs::read(destination.join("IMG_1.jpg")).unwrap(), b"other");
        assert!(!source_dir.join("IMG_1.jpg").exists());
        assert_eq!(fs::metadata(&moved).unwrap().modified().unwrap(), modified);
        assert_eq!(
            move_file(&source_dir.join("IMG_2.jpg"), &destination, &none).unwrap(),
            destination.join("IMG_2.jpg")
        );
        assert_eq!(
            move_file(&source_dir.join("notes"), &destination, &none).unwrap(),
            destination.join("notes (2)")
        );
        assert!(move_file(&source_dir.join("gone.jpg"), &destination, &none).is_err());
    }

    #[test]
    fn a_move_between_drives_copies_then_removes_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("IMG_1.jpg");
        let destination = dir.path().join("destination");
        fs::create_dir_all(&destination).unwrap();
        fs::write(&source, b"photo").unwrap();
        let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        File::options()
            .write(true)
            .open(&source)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        fs::write(destination.join("IMG_1.jpg"), b"other").unwrap();

        let moved = move_across(&source, &destination, &Transfer::unwatched()).unwrap();
        assert_eq!(moved, destination.join("IMG_1 (2).jpg"));
        assert_eq!(fs::read(&moved).unwrap(), b"photo");
        assert_eq!(fs::metadata(&moved).unwrap().modified().unwrap(), modified);
        assert!(!source.exists());
        assert_eq!(fs::read(destination.join("IMG_1.jpg")).unwrap(), b"other");
    }

    #[test]
    fn names_number_before_the_extension() {
        let first: Vec<String> = names("IMG_1.jpg").take(3).collect();
        assert_eq!(first, ["IMG_1.jpg", "IMG_1 (2).jpg", "IMG_1 (3).jpg"]);
        let first: Vec<String> = names(".hidden").take(2).collect();
        assert_eq!(first, [".hidden", ".hidden (2)"]);
        let first: Vec<String> = names("archive.tar.gz").take(2).collect();
        assert_eq!(first, ["archive.tar.gz", "archive.tar (2).gz"]);
    }

    #[test]
    fn copying_needs_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("IMG_1.jpg");
        fs::write(&file, b"photo").unwrap();
        let error = copy_file(&file, &dir.path().join("nowhere"), &Transfer::unwatched()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_stopped_copy_leaves_no_folder_in_part_and_tells_how_far_it_was() {
        use crate::model::TransferProgress;
        use crate::transfer::Measure;
        use std::sync::atomic::{AtomicBool, Ordering};

        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Wedding Laura");
        fs::create_dir_all(source.join("Party")).unwrap();
        for (name, size) in [("IMG_1.jpg", 4000), ("IMG_2.jpg", 6000), ("Party/IMG_3.jpg", 5000)] {
            fs::write(source.join(name), vec![1u8; size]).unwrap();
        }
        let destination = dir.path().join("Archive");
        fs::create_dir_all(&destination).unwrap();

        // Watched to the end: every file and byte counted.
        let stop = AtomicBool::new(false);
        let observer = |_: TransferProgress| {};
        let transfer = Transfer::new(&stop, &observer);
        transfer.expect(Measure::of(&source));
        let copy = copy_folder(&source, &destination, &transfer).unwrap();
        assert_eq!(
            transfer.progress(),
            TransferProgress {
                files_done: 3,
                files_total: 3,
                bytes_done: 15_000,
                bytes_total: 15_000
            }
        );
        assert_eq!(fs::read(copy.join("Party/IMG_3.jpg")).unwrap().len(), 5000);

        // Stopped once the first file is there: the folder half copied goes again, the original stays whole.
        let stop = AtomicBool::new(false);
        let observer = |progress: TransferProgress| {
            if progress.files_done >= 1 {
                stop.store(true, Ordering::Relaxed);
            }
        };
        let transfer = Transfer::new(&stop, &observer);
        let error = copy_folder(&source, &destination, &transfer).unwrap_err();
        assert!(transfer::is_stop(&error));
        assert!(!destination.join("Wedding Laura (2)").exists());
        assert_eq!(
            Measure::of(&source),
            Measure {
                files: 3,
                bytes: 15_000
            }
        );

        // A file moved to another drive and stopped stays where it was, with no copy left behind.
        let stop = AtomicBool::new(true);
        let transfer = Transfer::new(&stop, &observer);
        let error = move_across(&source.join("IMG_1.jpg"), &destination, &transfer).unwrap_err();
        assert!(transfer::is_stop(&error));
        assert!(source.join("IMG_1.jpg").exists());
        assert!(!destination.join("IMG_1.jpg").exists());
    }

    // A command's thread may have asked Windows for the networks before, which sets COM up multithreaded on it.
    #[cfg(windows)]
    #[test]
    fn moves_to_the_recycle_bin_from_a_thread_with_multithreaded_com() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        // SAFETY: COM for this test's thread, as `platform::windows::network_names` sets it up.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Old notes.txt");
        fs::write(&file, b"notes").unwrap();
        assert_eq!(move_to_recycle_bin(std::slice::from_ref(&file)), [true]);
        assert!(!file.exists());
    }
}
