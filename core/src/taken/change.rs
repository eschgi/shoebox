//! Changing the date taken, as the user asks (`Library::change_taken`, `docs/architecture.md`, *Changing the date
//! taken*): the new date goes into the file where its format takes it (`write.rs`), and Shoebox keeps it in the
//! file's place where it does not: a RAW file, a format without a date to write, a file read-only, online only or in
//! use. The last change of each item is recorded in `taken_change`, which *Put back* undoes, one step.
//!
//! The indexer reads a changed file again as any other (`applied`): the date the rules find is the one written, and the
//! record stays; another date means another program changed it, and the record goes. A date Shoebox keeps is laid over
//! the file's each time.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{NaiveDate, NaiveTime, Timelike};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::write::{self, Target, Writes, Written};
use super::{Taken, plausible, source_code, source_from_code};
use crate::error::{Error, Result};
use crate::model::{
    ItemKind, KeptReason, TakenChange, TakenChangeInfo, TakenKept, TakenPlanItem, TakenReport, TakenSource,
};
use crate::{Inner, folders, time};

/// How a change is undone, as `taken_change.undo` keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Undo {
    /// The file took the date: what was written undoes it.
    Written { written: Written },
    /// Shoebox keeps the date, for this reason; `before` is the date it kept before, where it kept one.
    Kept {
        reason: KeptReason,
        before: Option<KeptDate>,
    },
}

/// A date Shoebox keeps: its wall clock and its offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeptDate {
    local_ms: i64,
    offset_minutes: Option<i32>,
}

/// An item's record in `taken_change`.
#[derive(Debug, Clone)]
struct Record {
    undo: Undo,
    /// The file's own date, as Shoebox left it.
    file: KeptDate,
    file_source: TakenSource,
    kept: Option<KeptDate>,
}

/// An item to change, as the database knows it.
#[derive(Debug, Clone)]
struct Row {
    id: i64,
    path: PathBuf,
    file_name: String,
    kind: ItemKind,
    format: String,
    offline: bool,
    taken: Taken,
    record: Option<Record>,
}

fn invalid(what: impl std::fmt::Display) -> Error {
    Error::Invalid(what.to_string())
}

/// The date taken of a wall clock and its offset: its instant by the offset, or by the PC's zone without one.
fn taken_of(local_ms: i64, offset_minutes: Option<i32>, source: TakenSource) -> Taken {
    let wall_clock = time::wall_clock_from_ms(local_ms);
    let utc_ms = match offset_minutes {
        Some(offset) => local_ms - i64::from(offset) * 60_000,
        None => time::instant_of_local(wall_clock),
    };
    Taken {
        wall_clock,
        offset_minutes,
        utc_ms,
        source,
    }
}

fn rows(connection: &Connection, ids: &[i64]) -> Result<Vec<Row>> {
    let mut statement = connection.prepare_cached(
        "select i.relative_path, l.path, i.file_name, i.kind, i.format, i.offline, i.taken_local_ms,
             i.taken_offset_minutes, i.taken_utc, i.taken_source,
             c.undo, c.file_local_ms, c.file_offset_minutes, c.file_source, c.kept_local_ms, c.kept_offset_minutes
         from item i join library_folder l on l.id = i.library_folder_id
             left join taken_change c on c.item_id = i.id
         where i.id = ?1",
    )?;
    let mut rows = Vec::with_capacity(ids.len());
    for &id in ids {
        let row = statement
            .query_row([id], |row| {
                let relative: String = row.get(0)?;
                let root: String = row.get(1)?;
                let kind: i64 = row.get(3)?;
                let source: String = row.get(9)?;
                let undo: Option<String> = row.get(10)?;
                let record = match undo.as_deref().map(serde_json::from_str::<Undo>) {
                    Some(Ok(undo)) => {
                        let file_source: String = row.get(13)?;
                        let kept: Option<i64> = row.get(14)?;
                        Some(Record {
                            undo,
                            file: KeptDate {
                                local_ms: row.get(11)?,
                                offset_minutes: row.get(12)?,
                            },
                            file_source: source_from_code(&file_source),
                            kept: kept.map(|local_ms| KeptDate {
                                local_ms,
                                offset_minutes: row.get(15).unwrap_or(None),
                            }),
                        })
                    }
                    _ => None,
                };
                let local_ms: i64 = row.get(6)?;
                Ok(Row {
                    id,
                    path: folders::absolute(Path::new(&root), &relative),
                    file_name: row.get(2)?,
                    kind: if kind == 1 { ItemKind::Video } else { ItemKind::Photo },
                    format: row.get(4)?,
                    offline: row.get(5)?,
                    taken: Taken {
                        wall_clock: time::wall_clock_from_ms(local_ms),
                        offset_minutes: row.get(7)?,
                        utc_ms: row.get(8)?,
                        source: source_from_code(&source),
                    },
                    record,
                })
            })
            .optional()?;
        rows.push(row.ok_or_else(|| Error::NotFound(format!("item {id}")))?);
    }
    Ok(rows)
}

/// The new wall clock of an item that has `local_ms` now, its milliseconds kept, so that a burst keeps its order.
fn new_local_ms(change: &TakenChange, local_ms: i64) -> Result<i64> {
    let milliseconds = local_ms.rem_euclid(1000);
    let new = match change {
        TakenChange::Shift { seconds } => seconds
            .checked_mul(1000)
            .and_then(|span| local_ms.checked_add(span))
            .ok_or_else(|| invalid(format!("a shift of {seconds} s")))?,
        TakenChange::Set { date, time } => {
            let day = NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|_| invalid(format!("the day {date:?}")))?;
            let time_of_day = match time {
                Some(text) => NaiveTime::parse_from_str(text, "%H:%M:%S")
                    .or_else(|_| NaiveTime::parse_from_str(text, "%H:%M"))
                    .map_err(|_| invalid(format!("the time {text:?}")))?,
                None => time::wall_clock_from_ms(local_ms)
                    .time()
                    .with_nanosecond(0)
                    .unwrap_or_default(),
            };
            time::wall_clock_ms(day.and_time(time_of_day)) + milliseconds
        }
    };
    if !plausible(time::wall_clock_from_ms(new)) {
        return Err(invalid(format!("the date {}", time::wall_clock_from_ms(new))));
    }
    Ok(new)
}

/// Why an item's date will stay in Shoebox, where that is known before its file is read.
fn kept_reason(row: &Row) -> Option<KeptReason> {
    if let Some(Record {
        undo: Undo::Kept { reason, .. },
        ..
    }) = &row.record
    {
        // A date Shoebox keeps stays in Shoebox, so that Put back finds the file as it was.
        return Some(*reason);
    }
    match write::writes(&row.format) {
        Writes::Raw => Some(KeptReason::Raw),
        Writes::No => Some(KeptReason::Format),
        Writes::Yes if row.offline => Some(KeptReason::Offline),
        Writes::Yes => fs::metadata(&row.path)
            .is_ok_and(|metadata| metadata.permissions().readonly())
            .then_some(KeptReason::ReadOnly),
    }
}

/// The items as the dialog lists them.
pub(crate) fn plan(inner: &Inner, ids: &[i64]) -> Result<Vec<TakenPlanItem>> {
    let rows = rows(&*inner.library.get()?, ids)?;
    Ok(rows
        .iter()
        .map(|row| TakenPlanItem {
            id: row.id,
            file_name: row.file_name.clone(),
            kind: row.kind,
            taken_local: row.taken.local_text(),
            kept: kept_reason(row),
        })
        .collect())
}

/// Changes the items' date taken: into each file that takes it, else in Shoebox. All or none of the new dates are
/// valid: a day outside the years a photo can be from is refused before anything is written.
pub(crate) fn change(inner: &Inner, ids: &[i64], change: &TakenChange) -> Result<TakenReport> {
    let rows = rows(&*inner.library.get()?, ids)?;
    let planned = rows
        .into_iter()
        .map(|row| Ok((new_local_ms(change, row.taken.local_ms())?, row)))
        .collect::<Result<Vec<_>>>()?;
    let mut report = TakenReport::default();
    for (new_local, row) in planned {
        let wall_seconds = new_local.div_euclid(1000) - row.taken.local_ms().div_euclid(1000);
        if wall_seconds == 0 {
            continue;
        }
        let new = taken_of(new_local, row.taken.offset_minutes, row.taken.source);
        let target = Target {
            wall_seconds,
            instant_seconds: (new.utc_ms - row.taken.utc_ms + 500).div_euclid(1000),
            wall_clock: new.wall_clock,
            offset_minutes: new.offset_minutes,
            utc_ms: new.utc_ms,
        };
        // The file and its row change together: the indexer reads neither in between.
        let _files = inner.indexer.hold_files();
        let outcome = match kept_reason(&row) {
            Some(reason) => Err(reason),
            None => match write::change(&row.path, &row.format, &target) {
                Ok(Some(written)) => Ok(written),
                Ok(None) => Err(KeptReason::NoDateField),
                Err(error) => {
                    log::warn!("could not write the date taken into {}: {error}", row.path.display());
                    Err(KeptReason::Failed)
                }
            },
        };
        let connection = inner.library.get()?;
        match outcome {
            Ok(written) => {
                let source = match written {
                    Written::Shifted { .. } => row.taken.source,
                    Written::MovieHeader { .. } => TakenSource::QuickTimeMovieHeader,
                    Written::Added => TakenSource::ExifOriginal,
                };
                let new = Taken { source, ..new };
                record(
                    &connection,
                    &row,
                    Undo::Written { written },
                    (local_date(&new), new.source),
                    None,
                )?;
                set_taken(&connection, row.id, &new)?;
                file_changed(&connection, row.id, &row.path)?;
                report.written += 1;
            }
            Err(reason) => {
                let kept = KeptDate {
                    local_ms: new_local,
                    offset_minutes: row.taken.offset_minutes,
                };
                // The file's own date stays what it was before the first date Shoebox kept.
                let (file, before) = match &row.record {
                    Some(
                        record @ Record {
                            undo: Undo::Kept { .. },
                            ..
                        },
                    ) => ((record.file, record.file_source), record.kept),
                    _ => ((local_date(&row.taken), row.taken.source), None),
                };
                record(&connection, &row, Undo::Kept { reason, before }, file, Some(kept))?;
                set_taken(
                    &connection,
                    row.id,
                    &taken_of(kept.local_ms, kept.offset_minutes, TakenSource::Shoebox),
                )?;
                report.kept.push(TakenKept {
                    id: row.id,
                    file_name: row.file_name.clone(),
                    reason,
                });
            }
        }
        report.changed += 1;
    }
    finish(inner, &report);
    Ok(report)
}

/// Puts the items' date taken back as it was before its last change: the file's date written back, an EXIF block
/// Shoebox added taken away, a date Shoebox keeps given up for the one it kept before, or for the file's own.
pub(crate) fn put_back(inner: &Inner, ids: &[i64]) -> Result<TakenReport> {
    let rows = rows(&*inner.library.get()?, ids)?;
    let mut report = TakenReport::default();
    for row in rows {
        let Some(record) = &row.record else {
            continue;
        };
        let _files = inner.indexer.hold_files();
        let connection = inner.library.get()?;
        match record.undo {
            Undo::Kept {
                reason,
                before: Some(before),
            } => {
                // Back to the date kept before; once more, back to the file's own.
                record_parts(
                    &connection,
                    row.id,
                    (record.file, record.file_source),
                    Undo::Kept { reason, before: None },
                    (record.file, record.file_source),
                    Some(before),
                )?;
                set_taken(
                    &connection,
                    row.id,
                    &taken_of(before.local_ms, before.offset_minutes, TakenSource::Shoebox),
                )?;
            }
            Undo::Kept { before: None, .. } => {
                forget(&connection, row.id)?;
                set_taken(
                    &connection,
                    row.id,
                    &taken_of(record.file.local_ms, record.file.offset_minutes, record.file_source),
                )?;
                // Read again, for the instant the rules give it.
                connection.execute("update item set pending_read = 1 where id = ?1", [row.id])?;
            }
            Undo::Written { written } => match write::undo(&row.path, &row.format, written) {
                Ok(true) => {
                    let before = before_of(&connection, row.id)?;
                    forget(&connection, row.id)?;
                    if let Some(before) = before {
                        set_taken(&connection, row.id, &before)?;
                    }
                    file_changed(&connection, row.id, &row.path)?;
                    report.written += 1;
                }
                result => {
                    if let Err(error) = result {
                        log::warn!("could not put the date taken back into {}: {error}", row.path.display());
                    } else {
                        // Another program changed the file since: there is nothing of Shoebox's to put back.
                        forget(&connection, row.id)?;
                    }
                    report.kept.push(TakenKept {
                        id: row.id,
                        file_name: row.file_name.clone(),
                        reason: KeptReason::Failed,
                    });
                    continue;
                }
            },
        }
        report.changed += 1;
    }
    finish(inner, &report);
    Ok(report)
}

fn finish(inner: &Inner, report: &TakenReport) {
    if report.changed > 0 || !report.kept.is_empty() {
        inner.changed(true, true, false);
        inner.indexer.wake();
    }
}

fn local_date(taken: &Taken) -> KeptDate {
    KeptDate {
        local_ms: taken.local_ms(),
        offset_minutes: taken.offset_minutes,
    }
}

/// Records a change of the item: the date it showed before, from its row.
fn record(
    connection: &Connection,
    row: &Row,
    undo: Undo,
    file: (KeptDate, TakenSource),
    kept: Option<KeptDate>,
) -> Result<()> {
    record_parts(
        connection,
        row.id,
        (local_date(&row.taken), row.taken.source),
        undo,
        file,
        kept,
    )
}

fn record_parts(
    connection: &Connection,
    id: i64,
    before: (KeptDate, TakenSource),
    undo: Undo,
    file: (KeptDate, TakenSource),
    kept: Option<KeptDate>,
) -> Result<()> {
    let undo = serde_json::to_string(&undo).map_err(|error| Error::Other(error.to_string()))?;
    connection
        .prepare_cached(
            "insert or replace into taken_change (item_id, before_local_ms, before_offset_minutes, before_source, undo,
                 file_local_ms, file_offset_minutes, file_source, kept_local_ms, kept_offset_minutes)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )?
        .execute(params![
            id,
            before.0.local_ms,
            before.0.offset_minutes,
            source_code(before.1),
            undo,
            file.0.local_ms,
            file.0.offset_minutes,
            source_code(file.1),
            kept.map(|kept| kept.local_ms),
            kept.and_then(|kept| kept.offset_minutes),
        ])?;
    Ok(())
}

fn forget(connection: &Connection, id: i64) -> Result<()> {
    connection.execute("delete from taken_change where item_id = ?1", [id])?;
    Ok(())
}

fn before_of(connection: &Connection, id: i64) -> Result<Option<Taken>> {
    Ok(connection
        .prepare_cached(
            "select before_local_ms, before_offset_minutes, before_source from taken_change where item_id = ?1",
        )?
        .query_row([id], |row| {
            let source: String = row.get(2)?;
            Ok(taken_of(row.get(0)?, row.get(1)?, source_from_code(&source)))
        })
        .optional()?)
}

fn set_taken(connection: &Connection, id: i64, taken: &Taken) -> Result<()> {
    connection
        .prepare_cached(
            "update item set taken_local = ?2, taken_local_ms = ?3, taken_offset_minutes = ?4, taken_utc = ?5,
                 taken_day = ?6, taken_source = ?7
             where id = ?1",
        )?
        .execute(params![
            id,
            taken.local_text(),
            taken.local_ms(),
            taken.offset_minutes,
            taken.utc_ms,
            taken.day_text(),
            source_code(taken.source),
        ])?;
    Ok(())
}

/// The file was written: its size and modified time as they are now, so that the scan finds nothing to do, and a new
/// stamp, so that it is read, hashed and drawn again as any file that changed.
pub(crate) fn file_changed(connection: &Connection, id: i64, path: &Path) -> Result<()> {
    let metadata = fs::metadata(path)?;
    let modified = metadata
        .modified()
        .map(time::system_time_ms)
        .unwrap_or_else(|_| time::now_ms());
    connection
        .prepare_cached(
            "update item set size_bytes = ?2, modified_at = ?3, stamp = stamp + 1, pending_read = 1,
                 thumbnail_state = 0
             where id = ?1",
        )?
        .execute(params![id, metadata.len(), modified])?;
    Ok(())
}

/// The date the rules found in a file, read again, with Shoebox's change: the date it keeps laid over the file's, or
/// its record dropped when the file's date is no longer the one it left, as when another program changed it.
pub(crate) fn applied(connection: &Connection, id: i64, found: Taken) -> Result<Taken> {
    let record = connection
        .prepare_cached(
            "select file_local_ms, file_source, kept_local_ms, kept_offset_minutes from taken_change
             where item_id = ?1",
        )?
        .query_row([id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<i32>>(3)?,
            ))
        })
        .optional()?;
    let Some((file_local_ms, file_source, kept_local_ms, kept_offset)) = record else {
        return Ok(found);
    };
    let same =
        found.local_ms().div_euclid(1000) == file_local_ms.div_euclid(1000) && source_code(found.source) == file_source;
    if !same {
        if kept_local_ms.is_some() && found.source == TakenSource::FileModified && file_source == "fileModified" {
            // A file whose date is its modified time was saved again: the date Shoebox keeps stays over it.
            connection.execute(
                "update taken_change set file_local_ms = ?2, file_offset_minutes = ?3 where item_id = ?1",
                params![id, found.local_ms(), found.offset_minutes],
            )?;
        } else {
            forget(connection, id)?;
            return Ok(found);
        }
    }
    Ok(match kept_local_ms {
        Some(local_ms) => taken_of(local_ms, kept_offset, TakenSource::Shoebox),
        None => found,
    })
}

/// The last change of an item's date taken, for its details.
pub(crate) fn info(connection: &Connection, id: i64) -> Result<Option<TakenChangeInfo>> {
    Ok(connection
        .prepare_cached(
            "select before_local_ms, before_offset_minutes, before_source, undo from taken_change where item_id = ?1",
        )?
        .query_row([id], |row| {
            let local_ms: i64 = row.get(0)?;
            let source: String = row.get(2)?;
            let undo: String = row.get(3)?;
            Ok(TakenChangeInfo {
                before_local: time::wall_clock_from_ms(local_ms)
                    .format("%Y-%m-%dT%H:%M:%S")
                    .to_string(),
                before_offset_minutes: row.get(1)?,
                before_source: source_from_code(&source),
                kept: match serde_json::from_str(&undo) {
                    Ok(Undo::Kept { reason, .. }) => Some(reason),
                    _ => None,
                },
            })
        })
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(text: &str) -> i64 {
        time::wall_clock_ms(chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").unwrap())
    }

    #[test]
    fn new_dates_keep_their_milliseconds() {
        let now = ms("2024-05-21T14:30:12.045");
        assert_eq!(
            new_local_ms(&TakenChange::Shift { seconds: 3600 }, now).unwrap(),
            ms("2024-05-21T15:30:12.045")
        );
        let set = |time: Option<&str>| TakenChange::Set {
            date: "2026-11-28".into(),
            time: time.map(str::to_string),
        };
        assert_eq!(new_local_ms(&set(None), now).unwrap(), ms("2026-11-28T14:30:12.045"));
        assert_eq!(
            new_local_ms(&set(Some("16:42")), now).unwrap(),
            ms("2026-11-28T16:42:00.045")
        );
        assert_eq!(
            new_local_ms(&set(Some("16:42:07")), now).unwrap(),
            ms("2026-11-28T16:42:07.045")
        );
        assert!(new_local_ms(&set(Some("25:00")), now).is_err());
        let far = TakenChange::Set {
            date: "1800-01-01".into(),
            time: None,
        };
        assert!(new_local_ms(&far, now).is_err());
    }

    #[test]
    fn undo_is_kept_as_json() {
        let undo = Undo::Kept {
            reason: KeptReason::Raw,
            before: Some(KeptDate {
                local_ms: 5,
                offset_minutes: None,
            }),
        };
        let text = serde_json::to_string(&undo).unwrap();
        assert_eq!(serde_json::from_str::<Undo>(&text).unwrap(), undo);
        let written = Undo::Written {
            written: Written::Shifted {
                wall_seconds: 60,
                instant_seconds: 60,
            },
        };
        assert_eq!(
            serde_json::to_string(&written).unwrap(),
            r#"{"kind":"written","written":{"kind":"shifted","wallSeconds":60,"instantSeconds":60}}"#
        );
    }
}
