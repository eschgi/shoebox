//! Duplicates (`docs/architecture.md`, *Duplicates*), after Immich's: files that are the same byte for byte, any file
//! of the library, and photos and videos that look alike to an image embedder that Shoebox.exe holds and runs itself.
//! The indexer does the work after the thumbnails, in three steps: it hashes the files whose size another one shares
//! ([`hash`]), makes each item's vector from its grid thumbnail ([`embedding`]) and compares it with those of the
//! items before it ([`compare`]). The groups are made when the page asks: the files of one hash, and the items closer
//! than the setting's distance, joined where they meet, less the pairs the user kept both of.

pub(crate) mod compare;
pub(crate) mod embedding;
pub(crate) mod hash;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::error::Result;
use crate::folders;
use crate::model::{DuplicateGroup, DuplicateList, DuplicateMember, FileKind, IndexState, ItemKind, SimilarDuplicates};
use crate::scan;
use crate::thumbnails;
use crate::{Inner, ThumbnailSize, time};
use compare::{Entry, Index};
use hash::{Hashed, ToHash};

const HASH_BATCH: usize = 64;
/// A batch reads at most this much, unless its first file is larger.
const HASH_BATCH_BYTES: u64 = 1 << 30;
/// Files are read by at most this many threads: the disk, not the processor, sets the pace.
const HASH_WORKERS: usize = 4;
const EMBED_BATCH: usize = 64;
const COMPARE_BATCH: usize = 256;

/// The distance two photos or videos may be apart to be shown as duplicates, by the setting; `None` when only files
/// the same byte for byte are. Measured with Shoebox's grid thumbnails of photos: a copy sent by a messenger is 0.003
/// apart, one made half the size and saved at JPEG quality 50 is 0.02, one cropped by 2 % on each side 0.03 to 0.12,
/// two different photos 0.4 and more.
pub(crate) fn distance_for(setting: SimilarDuplicates) -> Option<f32> {
    match setting {
        SimilarDuplicates::Off => None,
        SimilarDuplicates::Strict => Some(0.025),
        SimilarDuplicates::Normal => Some(0.06),
        SimilarDuplicates::Loose => Some(compare::LOOSEST),
    }
}

/// The key of a member: an item by its id, a file by its id made negative.
pub(crate) fn key(item: bool, id: i64) -> i64 {
    if item { id } else { -id }
}

/// What the indexer keeps between its steps.
#[derive(Default)]
pub(crate) struct Work {
    /// The items' vectors, loaded when first compared and dropped once the indexer is idle.
    index: Option<Index>,
    /// Items and files to leave alone until they change (by their key and stamp): gone since the scan, or without a
    /// thumbnail to look at.
    skipped: HashSet<(i64, i64)>,
    /// The embedder cannot run: logged once, and nothing is looked at.
    embedder_failed: bool,
}

impl Work {
    /// Frees the vectors while there is nothing to compare.
    pub(crate) fn rest(&mut self) {
        self.index = None;
    }
}

/// One step of the work; `None` when there was nothing to do, else whether duplicates may have changed.
pub(crate) fn step(
    inner: &Inner,
    library: &mut Connection,
    thumbnail_db: &Connection,
    workers: usize,
    work: &mut Work,
) -> Result<Option<bool>> {
    if let Some(changed) = hash_batch(inner, library, work)? {
        return Ok(Some(changed));
    }
    if distance_for(inner.settings().similar_duplicates).is_none() || work.embedder_failed {
        return Ok(None);
    }
    if let Some(changed) = embed_batch(inner, library, thumbnail_db, workers, work)? {
        return Ok(Some(changed));
    }
    compare_batch(inner, library, workers, work)
}

fn working(inner: &Inner) {
    inner.status_changed(|status| {
        status.state = IndexState::Duplicates;
        status.paused_reason = None;
        status.current_folder = None;
    });
}

/// The sizes that more than one file has, as SQL: those files alone can be the same byte for byte.
const SHARED_SIZES: &str = "with shared as (
     select size_bytes from (
         select size_bytes from item where offline = 0 union all select size_bytes from file where offline = 0
     ) group by size_bytes having count(*) > 1
 )";

/// Hashes a batch of the files whose size another one shares and whose hash is missing or older than the file.
fn hash_batch(inner: &Inner, library: &mut Connection, work: &mut Work) -> Result<Option<bool>> {
    let rows: Vec<ToHash> = {
        let mut statement = library.prepare_cached(&format!(
            "{SHARED_SIZES}
             select 1, x.id, x.stamp, x.relative_path, l.path, x.size_bytes, x.modified_at
             from item x join library_folder l on l.id = x.library_folder_id
             where x.offline = 0 and l.missing = 0 and x.size_bytes in shared
                 and (x.hashed_stamp is null or x.hashed_stamp != x.stamp)
             union all
             select 0, x.id, x.stamp, x.relative_path, l.path, x.size_bytes, x.modified_at
             from file x join library_folder l on l.id = x.library_folder_id
             where x.offline = 0 and l.missing = 0 and x.size_bytes in shared
                 and (x.hashed_stamp is null or x.hashed_stamp != x.stamp)
             order by 7 desc limit ?1"
        ))?;
        statement
            .query_map([(HASH_BATCH + work.skipped.len()) as i64], |row| {
                let relative: String = row.get(3)?;
                let root: String = row.get(4)?;
                Ok(ToHash {
                    item: row.get(0)?,
                    id: row.get(1)?,
                    stamp: row.get(2)?,
                    path: folders::absolute(Path::new(&root), &relative),
                    size_bytes: row.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut batch = Vec::new();
    let mut bytes = 0u64;
    for row in rows {
        if work.skipped.contains(&(key(row.item, row.id), row.stamp)) {
            continue;
        }
        if batch.len() == HASH_BATCH || (!batch.is_empty() && bytes + row.size_bytes > HASH_BATCH_BYTES) {
            break;
        }
        bytes += row.size_bytes;
        batch.push(row);
    }
    if batch.is_empty() {
        return Ok(None);
    }
    working(inner);
    let indexer = &inner.indexer;
    let results = crate::indexer::parallel(
        &batch,
        HASH_WORKERS,
        indexer.quiet(),
        &|| indexer.keep_going(),
        &|row: &ToHash| hash::sha256(&row.path, &|| indexer.keep_going()),
    );
    let mut gone: Vec<PathBuf> = Vec::new();
    let mut changed = false;
    let transaction = library.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for (row, result) in batch.iter().zip(results) {
        let table = if row.item { "item" } else { "file" };
        let mut update = transaction.prepare_cached(&format!(
            "update {table} set sha256 = ?3, hashed_stamp = ?2 where id = ?1 and stamp = ?2"
        ))?;
        match result {
            Some(Hashed::Done(digest)) => {
                changed |= update.execute(params![row.id, row.stamp, digest.to_vec()])? > 0;
            }
            Some(Hashed::Unreadable) => {
                update.execute(params![row.id, row.stamp, None::<Vec<u8>>])?;
            }
            Some(Hashed::Gone) => {
                work.skipped.insert((key(row.item, row.id), row.stamp));
                gone.push(row.path.clone());
            }
            Some(Hashed::Stopped) | None => {}
        }
    }
    transaction.commit()?;
    if !gone.is_empty() {
        // Gone since the scan: its folder is scanned, and the file leaves.
        inner.indexer.queue_paths(gone);
    }
    Ok(Some(changed))
}

/// An item to look at.
struct ToEmbed {
    id: i64,
    stamp: i64,
    kind: ItemKind,
    duration_ms: Option<u64>,
    /// Its grid thumbnail; `None` where no decoder could read the file.
    thumbnail: Option<Vec<u8>>,
}

/// Makes the vectors of a batch of items whose thumbnail is there and whose vector is missing or older.
fn embed_batch(
    inner: &Inner,
    library: &mut Connection,
    thumbnail_db: &Connection,
    workers: usize,
    work: &mut Work,
) -> Result<Option<bool>> {
    let rows: Vec<(i64, i64, i64, Option<u64>, i64)> = {
        let mut statement = library.prepare_cached(
            "select i.id, i.stamp, i.kind, i.duration_ms, i.thumbnail_state
             from item i left join item_embedding e on e.item_id = i.id
             where i.thumbnail_state != 0 and i.offline = 0
                 and (e.item_id is null or e.stamp != i.stamp or e.model != ?1)
             order by i.taken_local_ms desc limit ?2",
        )?;
        statement
            .query_map(
                params![embedding::MODEL, (EMBED_BATCH + work.skipped.len()) as i64],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
            )?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut batch = Vec::new();
    for (id, stamp, kind, duration_ms, thumbnail_state) in rows {
        if batch.len() == EMBED_BATCH || work.skipped.contains(&(id, stamp)) {
            continue;
        }
        let thumbnail = if thumbnail_state == 1 {
            match thumbnails::stored(thumbnail_db, id, ThumbnailSize::Grid, stamp)? {
                Some(bytes) if !bytes.is_empty() => Some(bytes),
                // Made for another version of the file, or deleted meanwhile: it is looked at once it is made again.
                _ => {
                    work.skipped.insert((id, stamp));
                    continue;
                }
            }
        } else {
            None
        };
        batch.push(ToEmbed {
            id,
            stamp,
            kind: if kind == scan::kind_code(ItemKind::Video) {
                ItemKind::Video
            } else {
                ItemKind::Photo
            },
            duration_ms,
            thumbnail,
        });
    }
    if batch.is_empty() {
        return Ok(None);
    }
    working(inner);
    let indexer = &inner.indexer;
    let results = crate::indexer::parallel(
        &batch,
        workers,
        indexer.quiet(),
        &|| indexer.keep_going(),
        &|item: &ToEmbed| match &item.thumbnail {
            None => Ok(Vec::new()),
            Some(bytes) => embedding::embed(bytes).map(Option::unwrap_or_default),
        },
    );
    let transaction = library.transaction_with_behavior(TransactionBehavior::Immediate)?;
    {
        let mut put = transaction.prepare_cached(
            "insert into item_embedding (item_id, stamp, model, vector, compared)
             select ?1, ?2, ?3, ?4, ?5 where exists (select 1 from item where id = ?1 and stamp = ?2)
             on conflict (item_id) do update set
                 stamp = excluded.stamp, model = excluded.model, vector = excluded.vector, compared = excluded.compared",
        )?;
        let mut forget =
            transaction.prepare_cached("delete from similar_pair where first_id = ?1 or second_id = ?1")?;
        for (item, result) in batch.into_iter().zip(results) {
            let vector = match result {
                Some(Ok(vector)) => vector,
                Some(Err(error)) => {
                    if !work.embedder_failed {
                        log::error!("looking at photos for duplicates: {error}");
                    }
                    work.embedder_failed = true;
                    continue;
                }
                None => continue,
            };
            let as_bytes: Vec<u8> = vector.iter().map(|&value| value as u8).collect();
            if put.execute(params![
                item.id,
                item.stamp,
                embedding::MODEL,
                as_bytes,
                vector.is_empty()
            ])? == 0
            {
                continue;
            }
            // What it looked like before is no more.
            forget.execute([item.id])?;
            if let Some(index) = work.index.as_mut() {
                index.put(Entry::new(item.id, item.kind, item.duration_ms, vector, false));
            }
        }
    }
    transaction.commit()?;
    Ok(Some(true))
}

/// Loads the vectors of every item whose vector is of the model and of the file as it is.
fn load_index(library: &Connection) -> Result<Index> {
    let mut index = Index::default();
    let mut statement = library.prepare_cached(
        "select e.item_id, i.kind, i.duration_ms, e.vector, e.compared
         from item_embedding e join item i on i.id = e.item_id
         where e.model = ?1 and e.stamp = i.stamp and length(e.vector) > 0",
    )?;
    let rows = statement.query_map([embedding::MODEL], |row| {
        let kind: i64 = row.get(1)?;
        let vector: Vec<u8> = row.get(3)?;
        Ok(Entry::new(
            row.get(0)?,
            if kind == scan::kind_code(ItemKind::Video) {
                ItemKind::Video
            } else {
                ItemKind::Photo
            },
            row.get(2)?,
            vector.into_iter().map(|value| value as i8).collect(),
            row.get(4)?,
        ))
    })?;
    for entry in rows {
        index.put(entry?);
    }
    Ok(index)
}

/// Compares a batch of the items not compared yet with every item compared before them, and keeps the pairs found.
fn compare_batch(inner: &Inner, library: &mut Connection, workers: usize, work: &mut Work) -> Result<Option<bool>> {
    let ids: Vec<i64> = {
        let mut statement = library.prepare_cached(
            "select item_id from item_embedding where compared = 0 and model = ?1 order by item_id limit ?2",
        )?;
        statement
            .query_map(params![embedding::MODEL, COMPARE_BATCH as i64], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    if ids.is_empty() {
        return Ok(None);
    }
    working(inner);
    if work.index.is_none() {
        work.index = Some(load_index(library)?);
    }
    let Some(index) = work.index.as_mut() else {
        return Ok(None);
    };
    let indexer = &inner.indexer;
    let results = index.compare(&ids, workers, &|| indexer.keep_going());
    let mut changed = false;
    let transaction = library.transaction_with_behavior(TransactionBehavior::Immediate)?;
    {
        let mut pair = transaction.prepare_cached(
            "insert into similar_pair (first_id, second_id, distance)
             select ?1, ?2, ?3 where exists (select 1 from item where id = ?1) and exists (select 1 from item where id = ?2)
             on conflict (first_id, second_id) do update set distance = excluded.distance",
        )?;
        let mut compared = transaction.prepare_cached("update item_embedding set compared = 1 where item_id = ?1")?;
        for (&id, found) in ids.iter().zip(results) {
            let Some(found) = found else {
                continue;
            };
            for (first, second, distance) in found {
                changed |= pair.execute(params![first, second, f64::from(distance)])? > 0;
            }
            compared.execute([id])?;
            index.mark_compared(id);
        }
    }
    transaction.commit()?;
    Ok(Some(changed))
}

/// How much is still to compare: files to hash, and, with the setting on, items to look at and to compare.
pub(crate) fn pending(library: &Connection, similar: bool) -> Result<u32> {
    let to_hash: u32 = library.query_row(
        &format!(
            "{SHARED_SIZES}
             select (select count(*) from item where offline = 0 and size_bytes in shared
                         and (hashed_stamp is null or hashed_stamp != stamp))
                  + (select count(*) from file where offline = 0 and size_bytes in shared
                         and (hashed_stamp is null or hashed_stamp != stamp))"
        ),
        [],
        |row| row.get(0),
    )?;
    if !similar {
        return Ok(to_hash);
    }
    let to_look_at: u32 = library.query_row(
        "select (select count(*) from item i left join item_embedding e on e.item_id = i.id
                     where i.offline = 0 and i.read_state != 0 and i.thumbnail_state != 2
                         and (e.item_id is null or e.stamp != i.stamp or e.model != ?1))
              + (select count(*) from item_embedding where compared = 0)",
        [embedding::MODEL],
        |row| row.get(0),
    )?;
    Ok(to_hash + to_look_at)
}

/// Joins keys into groups, each named by its smallest key.
#[derive(Default)]
struct Groups {
    parent: HashMap<i64, i64>,
}

impl Groups {
    fn root(&mut self, key: i64) -> i64 {
        let mut root = key;
        while let Some(&parent) = self.parent.get(&root) {
            if parent == root {
                break;
            }
            root = parent;
        }
        // Shortens the way for the next time.
        let mut current = key;
        while current != root {
            let next = self.parent.get(&current).copied().unwrap_or(root);
            self.parent.insert(current, root);
            current = next;
        }
        root
    }

    fn join(&mut self, a: i64, b: i64) {
        self.parent.entry(a).or_insert(a);
        self.parent.entry(b).or_insert(b);
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.parent.insert(a.max(b), a.min(b));
        }
    }

    fn into_groups(mut self) -> Vec<Vec<i64>> {
        let keys: Vec<i64> = self.parent.keys().copied().collect();
        let mut groups: HashMap<i64, Vec<i64>> = HashMap::new();
        for key in keys {
            let root = self.root(key);
            groups.entry(root).or_default().push(key);
        }
        groups
            .into_values()
            .map(|mut members| {
                members.sort_unstable();
                members
            })
            .collect()
    }
}

fn pair(a: i64, b: i64) -> (i64, i64) {
    (a.min(b), a.max(b))
}

/// The groups of duplicates: the files of one hash, and the items closer than `distance`, joined where they meet, less
/// the pairs the user kept both of; the newest first.
pub(crate) fn list(library: &Connection, distance: Option<f32>) -> Result<DuplicateList> {
    let dismissed: HashSet<(i64, i64)> = {
        let mut statement = library.prepare_cached("select first_key, second_key from duplicate_dismissed")?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut hashes: HashMap<i64, Vec<u8>> = HashMap::new();
    let mut by_hash: HashMap<Vec<u8>, Vec<i64>> = HashMap::new();
    {
        let mut statement = library.prepare_cached(
            "select 1, id, sha256 from item where sha256 is not null and hashed_stamp = stamp and offline = 0
             union all
             select 0, id, sha256 from file where sha256 is not null and hashed_stamp = stamp and offline = 0",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, bool>(0)?, row.get::<_, i64>(1)?, row.get(2)?))
        })?;
        for row in rows {
            let (item, id, digest): (bool, i64, Vec<u8>) = row?;
            let member = key(item, id);
            by_hash.entry(digest.clone()).or_default().push(member);
            hashes.insert(member, digest);
        }
    }
    let mut groups = Groups::default();
    for members in by_hash.values().filter(|members| members.len() > 1) {
        // Each two of a hash, unless kept; a hash of very many joins each to the first.
        if members.len() <= 64 {
            for (index, &a) in members.iter().enumerate() {
                for &b in &members[index + 1..] {
                    if !dismissed.contains(&pair(a, b)) {
                        groups.join(a, b);
                    }
                }
            }
        } else {
            for &b in &members[1..] {
                if !dismissed.contains(&pair(members[0], b)) {
                    groups.join(members[0], b);
                }
            }
        }
    }
    if let Some(distance) = distance {
        let mut statement = library.prepare_cached(
            "select p.first_id, p.second_id from similar_pair p
             join item a on a.id = p.first_id join item b on b.id = p.second_id
             where p.distance <= ?1 and a.offline = 0 and b.offline = 0",
        )?;
        let rows = statement.query_map([f64::from(distance)], |row| Ok((row.get(0)?, row.get(1)?)))?;
        for row in rows {
            let (a, b): (i64, i64) = row?;
            if !dismissed.contains(&pair(a, b)) {
                groups.join(a, b);
            }
        }
    }
    let mut found: Vec<(i64, DuplicateGroup)> = Vec::new();
    for keys in groups.into_groups() {
        let mut members = Vec::with_capacity(keys.len());
        let mut newest = i64::MIN;
        for &member in &keys {
            if let Some((member, when)) = describe(library, member)? {
                newest = newest.max(when);
                members.push(member);
            }
        }
        if members.len() < 2 {
            continue;
        }
        let first_hash = hashes.get(&members[0].key);
        let identical = first_hash.is_some() && members.iter().all(|member| hashes.get(&member.key) == first_hash);
        let keep = suggest(&members);
        found.push((
            newest,
            DuplicateGroup {
                key: members.iter().map(|member| member.key).min().unwrap_or(0),
                identical,
                keep,
                members,
            },
        ));
    }
    found.sort_by_key(|(newest, group)| (Reverse(*newest), group.key));
    Ok(DuplicateList {
        groups: found.into_iter().map(|(_, group)| group).collect(),
        pending: 0,
    })
}

/// The one to keep: the most pixels, then the largest file (Immich's first rule), then the most details of its own
/// (Immich's second), then the one Shoebox found first, the original rather than its copy.
pub(crate) fn suggest(members: &[DuplicateMember]) -> i64 {
    members
        .iter()
        .min_by_key(|member| {
            let pixels = u64::from(member.width.unwrap_or(0)) * u64::from(member.height.unwrap_or(0));
            (
                Reverse(pixels),
                Reverse(member.size_bytes),
                Reverse(member.details),
                member.added_at.clone(),
                member.key.abs(),
            )
        })
        .map_or(0, |member| member.key)
}

/// A member as the page shows it, and when it was taken (an item) or modified (a file), for the order of the groups;
/// `None` when it is no longer in the library.
fn describe(library: &Connection, member: i64) -> Result<Option<(DuplicateMember, i64)>> {
    if member > 0 {
        let found = library
            .prepare_cached(
                "select i.kind, i.file_name, i.folder_id, i.relative_path, l.path, i.size_bytes, i.modified_at,
                     i.added_at, i.stamp, i.width, i.height, i.duration_ms, i.format, i.taken_local, i.camera_make,
                     i.camera_model,
                     (i.camera_make is not null) + (i.camera_model is not null) + (i.lens is not null)
                         + (i.f_number is not null) + (i.exposure_time is not null) + (i.iso is not null)
                         + (i.focal_length_mm is not null) + (i.latitude is not null) + (i.altitude_m is not null)
                         + (i.taken_offset_minutes is not null)
                         + (i.taken_source not in ('fileName', 'fileModified')),
                     (select count(*) from album_item x where x.item_id = i.id),
                     i.taken_local_ms, i.read_state
                 from item i join library_folder l on l.id = i.library_folder_id where i.id = ?1",
            )?
            .query_row([member], |row| {
                let kind: i64 = row.get(0)?;
                let relative: String = row.get(3)?;
                let root: String = row.get(4)?;
                let make: Option<String> = row.get(14)?;
                let model: Option<String> = row.get(15)?;
                let read: i64 = row.get(19)?;
                let taken_local: String = row.get(13)?;
                Ok((
                    DuplicateMember {
                        key: member,
                        item_kind: Some(if kind == scan::kind_code(ItemKind::Video) {
                            ItemKind::Video
                        } else {
                            ItemKind::Photo
                        }),
                        file_kind: None,
                        name: row.get(1)?,
                        folder_id: row.get(2)?,
                        folder: folder_of(&root, &relative),
                        size_bytes: row.get(5)?,
                        modified_at: time::rfc3339(row.get(6)?),
                        added_at: time::rfc3339(row.get(7)?),
                        stamp: row.get(8)?,
                        width: row.get(9)?,
                        height: row.get(10)?,
                        duration_ms: row.get(11)?,
                        format: Some(row.get(12)?),
                        taken_local: (read != 0).then_some(taken_local),
                        camera: camera(make, model),
                        details: row.get(16)?,
                        albums: row.get(17)?,
                    },
                    row.get::<_, i64>(18)?,
                ))
            })
            .optional()?;
        Ok(found)
    } else {
        let found = library
            .prepare_cached(
                "select f.kind, f.file_name, f.folder_id, f.relative_path, l.path, f.size_bytes, f.modified_at,
                     f.added_at, f.stamp
                 from file f join library_folder l on l.id = f.library_folder_id where f.id = ?1",
            )?
            .query_row([-member], |row| {
                let kind: String = row.get(0)?;
                let relative: String = row.get(3)?;
                let root: String = row.get(4)?;
                let modified_at: i64 = row.get(6)?;
                Ok((
                    DuplicateMember {
                        key: member,
                        item_kind: None,
                        file_kind: Some(
                            serde_json::from_value(serde_json::Value::String(kind)).unwrap_or(FileKind::Other),
                        ),
                        name: row.get(1)?,
                        folder_id: row.get(2)?,
                        folder: folder_of(&root, &relative),
                        size_bytes: row.get(5)?,
                        modified_at: time::rfc3339(modified_at),
                        added_at: time::rfc3339(row.get(7)?),
                        stamp: row.get(8)?,
                        width: None,
                        height: None,
                        duration_ms: None,
                        format: None,
                        taken_local: None,
                        camera: None,
                        details: 0,
                        albums: 0,
                    },
                    modified_at,
                ))
            })
            .optional()?;
        Ok(found)
    }
}

fn folder_of(root: &str, relative: &str) -> String {
    folders::absolute(Path::new(root), folders::parent(relative).unwrap_or(""))
        .to_string_lossy()
        .into_owned()
}

/// The camera as the details name it: its model, after its make where the model does not start with it.
fn camera(make: Option<String>, model: Option<String>) -> Option<String> {
    match (make, model) {
        (Some(make), Some(model)) if model.to_lowercase().starts_with(&make.to_lowercase()) => Some(model),
        (Some(make), Some(model)) => Some(format!("{make} {model}")),
        (make, model) => make.or(model),
    }
}

/// Keeps both of each two of every group: they are not shown together again.
pub(crate) fn dismiss(library: &Connection, groups: &[Vec<i64>]) -> Result<()> {
    let transaction = library.unchecked_transaction()?;
    {
        let mut statement = transaction
            .prepare_cached("insert or ignore into duplicate_dismissed (first_key, second_key) values (?1, ?2)")?;
        for members in groups {
            for (index, &a) in members.iter().enumerate() {
                for &b in &members[index + 1..] {
                    if a != b {
                        let (first, second) = pair(a, b);
                        statement.execute(params![first, second])?;
                    }
                }
            }
        }
    }
    transaction.commit()?;
    Ok(())
}

/// The albums of one's own the items are in.
pub(crate) fn own_albums_of(library: &Connection, item_ids: &[i64]) -> Result<Vec<i64>> {
    let mut albums = Vec::new();
    let mut statement = library.prepare_cached("select album_id from album_item where item_id = ?1")?;
    for id in item_ids {
        for album in statement.query_map([id], |row| row.get::<_, i64>(0))? {
            let album = album?;
            if !albums.contains(&album) {
                albums.push(album);
            }
        }
    }
    Ok(albums)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(key: i64, pixels: (u32, u32), size_bytes: u64, details: u32, added_at: &str) -> DuplicateMember {
        DuplicateMember {
            key,
            item_kind: Some(ItemKind::Photo),
            file_kind: None,
            name: format!("{key}.jpg"),
            folder_id: 1,
            folder: "/photos".into(),
            size_bytes,
            modified_at: added_at.into(),
            added_at: added_at.into(),
            stamp: 1,
            width: Some(pixels.0),
            height: Some(pixels.1),
            duration_ms: None,
            format: Some("JPEG".into()),
            taken_local: None,
            camera: None,
            details,
            albums: 0,
        }
    }

    #[test]
    fn suggests_the_most_pixels_then_the_largest_then_the_most_details_then_the_first_found() {
        let early = "2026-01-01T00:00:00.000Z";
        let late = "2026-06-01T00:00:00.000Z";
        assert_eq!(
            suggest(&[
                member(1, (1600, 1200), 900_000, 9, early),
                member(2, (4000, 3000), 300_000, 2, late)
            ]),
            2
        );
        assert_eq!(
            suggest(&[
                member(1, (4000, 3000), 2_000_000, 9, early),
                member(2, (4000, 3000), 3_000_000, 2, late)
            ]),
            2
        );
        assert_eq!(
            suggest(&[
                member(1, (4000, 3000), 2_000_000, 3, early),
                member(2, (4000, 3000), 2_000_000, 9, late)
            ]),
            2
        );
        assert_eq!(
            suggest(&[
                member(3, (4000, 3000), 2_000_000, 9, late),
                member(2, (4000, 3000), 2_000_000, 9, early)
            ]),
            2
        );
    }

    #[test]
    fn joins_what_meets_into_one_group() {
        let mut groups = Groups::default();
        groups.join(5, 3);
        groups.join(-2, 5);
        groups.join(10, 11);
        let mut found = groups.into_groups();
        found.sort();
        assert_eq!(found, vec![vec![-2, 3, 5], vec![10, 11]]);
    }

    #[test]
    fn names_the_camera_once() {
        assert_eq!(
            camera(Some("Apple".into()), Some("iPhone 15 Pro".into())).as_deref(),
            Some("Apple iPhone 15 Pro")
        );
        assert_eq!(
            camera(Some("Canon".into()), Some("Canon EOS R6".into())).as_deref(),
            Some("Canon EOS R6")
        );
        assert_eq!(camera(None, Some("X100V".into())).as_deref(), Some("X100V"));
        assert_eq!(camera(None, None), None);
    }
}
