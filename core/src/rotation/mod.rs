//! Rotating photos, as the user asks (`Library::rotate`, `docs/architecture.md`, *Rotating photos*): the rotation goes
//! into the file where its format takes it (`write.rs`), its picture as it was, byte for byte; and Shoebox keeps it
//! (`item.kept_rotation`) where it does not: a RAW file, a format without a rotation to write, a file read-only, online
//! only or in use. A rotation Shoebox keeps is laid over the file's own by the indexer (`read_batch`), the thumbnails
//! and the viewer, which then shows the preview; turned once more, the photo is offered all of it again.

use std::fs;
use std::io::{self, Seek, SeekFrom, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;
use crate::indexer::aspect_milli;
use crate::model::{ItemKind, RotateReport};
use crate::taken::write::{Writes, writes};
use crate::{Inner, folders, metadata, operations, taken, time};

mod heif;
mod write;

/// A photo to turn, as the database knows it.
struct Photo {
    id: i64,
    path: PathBuf,
    file_name: String,
    format: String,
    offline: bool,
    /// As displayed.
    size: Option<(u32, u32)>,
    aspect_milli: Option<u32>,
    orientation: u8,
    kept_rotation: u8,
}

/// Turns photos by quarter turns clockwise (counter-clockwise below 0); videos are left as they are.
pub(crate) fn rotate(inner: &Inner, ids: &[i64], quarter_turns: i32) -> Result<RotateReport> {
    let turns = quarter_turns.rem_euclid(4) as u8;
    let mut report = RotateReport::default();
    if turns == 0 {
        return Ok(report);
    }
    let mut done = Ok(());
    for &id in ids {
        done = rotate_one(inner, id, turns, &mut report);
        if done.is_err() {
            break;
        }
    }
    if report.rotated > 0 {
        inner.changed(true, true, false);
        inner.indexer.wake();
    }
    done.map(|()| report)
}

fn rotate_one(inner: &Inner, id: i64, turns: u8, report: &mut RotateReport) -> Result<()> {
    // The file and its row change together, one rotation of a photo after the other: the row is read under the lock.
    let _files = inner.indexer.hold_files();
    let connection = inner.library.get()?;
    let Some((kind, photo)) = photo(&connection, id)? else {
        report.missing += 1;
        return Ok(());
    };
    if kind == ItemKind::Video {
        return Ok(());
    }
    if !photo.path.exists() {
        report.missing += 1;
        return Ok(());
    }
    let rotation = (photo.kept_rotation + turns) % 4;
    // Turned back to what its file shows, there is nothing to write.
    let written = if rotation == 0 { None } else { written(&photo, rotation) };
    let kept_rotation = if written.is_some() { 0 } else { rotation };

    let transaction = connection.unchecked_transaction()?;
    let quarter = turns % 2 == 1;
    let size = photo
        .size
        .map(|(width, height)| if quarter { (height, width) } else { (width, height) });
    let aspect = match size {
        Some((width, height)) => Some(aspect_milli(width, height)),
        None if quarter => photo.aspect_milli.map(|aspect| aspect_milli(1000, aspect)),
        None => photo.aspect_milli,
    };
    transaction
        .prepare_cached(
            "update item set width = ?2, height = ?3, aspect_milli = ?4, orientation = ?5, kept_rotation = ?6
             where id = ?1",
        )?
        .execute(params![
            photo.id,
            size.map(|size| size.0),
            size.map(|size| size.1),
            aspect,
            written.unwrap_or(photo.orientation),
            kept_rotation,
        ])?;
    if written.is_some() {
        taken::change::file_changed(&transaction, photo.id, &photo.path)?;
    } else {
        transaction.execute(
            "update item set stamp = stamp + 1, thumbnail_state = 0 where id = ?1",
            [photo.id],
        )?;
    }
    transaction.commit()?;
    report.rotated += 1;
    report.kept += u32::from(kept_rotation != 0);
    Ok(())
}

fn photo(connection: &Connection, id: i64) -> Result<Option<(ItemKind, Photo)>> {
    Ok(connection
        .prepare_cached(
            "select i.kind, i.relative_path, l.path, i.file_name, i.format, i.offline, i.width, i.height,
                 i.aspect_milli, i.orientation, i.kept_rotation
             from item i join library_folder l on l.id = i.library_folder_id where i.id = ?1",
        )?
        .query_row([id], |row| {
            let kind: i64 = row.get(0)?;
            let relative: String = row.get(1)?;
            let root: String = row.get(2)?;
            let width: Option<u32> = row.get(6)?;
            let height: Option<u32> = row.get(7)?;
            Ok((
                if kind == 1 { ItemKind::Video } else { ItemKind::Photo },
                Photo {
                    id,
                    path: folders::absolute(Path::new(&root), &relative),
                    file_name: row.get(3)?,
                    format: row.get(4)?,
                    offline: row.get(5)?,
                    size: width.zip(height),
                    aspect_milli: row.get(8)?,
                    orientation: row.get(9)?,
                    kept_rotation: row.get(10)?,
                },
            ))
        })
        .optional()?)
}

/// Writes the rotation into the photo's file: the EXIF orientation it has now, or `None` where Shoebox is to keep it.
fn written(photo: &Photo, turns: u8) -> Option<u8> {
    if writes(&photo.format) != Writes::Yes
        || photo.offline
        || fs::metadata(&photo.path).is_ok_and(|metadata| metadata.permissions().readonly())
    {
        return None;
    }
    let result = catch_unwind(AssertUnwindSafe(|| write_file(photo, turns)))
        .unwrap_or_else(|_| Err(io::Error::other("its metadata is malformed")));
    result.unwrap_or_else(|error| {
        log::warn!("could not write the rotation into {}: {error}", photo.path.display());
        None
    })
}

fn write_file(photo: &Photo, turns: u8) -> io::Result<Option<u8>> {
    let mut bytes = fs::read(&photo.path)?;
    let Some(orientation) = write::turn(&mut bytes, &photo.format, turns) else {
        return Ok(None);
    };
    let modified = modified_to_keep(photo)?;
    operations::rewrite(&photo.path, |copy| {
        copy.set_len(0)?;
        copy.seek(SeekFrom::Start(0))?;
        copy.write_all(&bytes)?;
        match modified {
            Some(modified) => copy.set_modified(modified),
            None => Ok(()),
        }
    })?;
    Ok(Some(orientation))
}

/// The file's modified time where its date taken rests on it, as when neither its metadata nor its name tells one: it
/// is kept then, so that a photo turned today stays on its day. Everywhere else a file written today says so.
fn modified_to_keep(photo: &Photo) -> io::Result<Option<SystemTime>> {
    let modified = fs::metadata(&photo.path)?.modified()?;
    let found = metadata::read(&photo.path, ItemKind::Photo)?.found;
    let taken_by = |modified_ms: i64| taken::decide(&found, &photo.file_name, modified_ms);
    Ok((taken_by(time::system_time_ms(modified)) != taken_by(time::now_ms())).then_some(modified))
}
