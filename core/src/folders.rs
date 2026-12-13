//! Library folders, the folders the user chose, and how paths below them are written: relative to their library
//! folder, `/`-separated, `''` for the library folder itself.

use std::io;
use std::path::{Component, Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::model::{FolderNode, FolderState, LibraryFolderInfo};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LibraryFolder {
    pub id: i64,
    pub path: PathBuf,
}

/// An absolute path without `.` and trailing separators, its links not resolved.
pub(crate) fn normalize(path: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    Ok(absolute
        .components()
        .filter(|component| *component != Component::CurDir)
        .collect())
}

/// What two paths are compared by: on Windows without regard to case or the kind of separator.
pub(crate) fn key(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('/', "\\").to_lowercase()
    } else {
        text.into_owned()
    }
}

/// Whether `inner` is `outer` or inside it.
pub(crate) fn contains(outer: &Path, inner: &Path) -> bool {
    let outer = key(outer);
    let inner = key(inner);
    if inner == outer {
        return true;
    }
    let separator = if cfg!(windows) { '\\' } else { '/' };
    if outer.ends_with(separator) {
        inner.starts_with(&outer)
    } else {
        inner.starts_with(&format!("{outer}{separator}"))
    }
}

/// `inner` relative to `outer`, `/`-separated; `''` when they are the same. `None` when it is not inside, or not
/// valid Unicode.
pub(crate) fn relative(outer: &Path, inner: &Path) -> Option<String> {
    if !contains(outer, inner) {
        return None;
    }
    let depth = outer.components().count();
    let parts: Option<Vec<&str>> = inner
        .components()
        .skip(depth)
        .map(|component| component.as_os_str().to_str())
        .collect();
    Some(parts?.join("/"))
}

/// The full path of a relative one, with the system's separators.
pub(crate) fn absolute(library_folder: &Path, relative: &str) -> PathBuf {
    let mut path = library_folder.to_path_buf();
    for part in relative.split('/').filter(|part| !part.is_empty()) {
        path.push(part);
    }
    path
}

pub(crate) fn join(relative_dir: &str, name: &str) -> String {
    if relative_dir.is_empty() {
        name.to_string()
    } else {
        format!("{relative_dir}/{name}")
    }
}

/// The folder a relative path is in; `None` for the library folder itself.
pub(crate) fn parent(relative: &str) -> Option<&str> {
    if relative.is_empty() {
        return None;
    }
    Some(relative.rsplit_once('/').map_or("", |(parent, _)| parent))
}

/// The last part of a relative path; for the library folder itself, its own name.
pub(crate) fn name<'a>(relative: &'a str, library_folder: &'a Path) -> &'a str {
    match relative.rsplit_once('/') {
        Some((_, name)) => name,
        None if relative.is_empty() => library_folder
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_else(|| library_folder.to_str().unwrap_or("")),
        None => relative,
    }
}

/// The range of relative paths below a folder: from `prefix/` to just before `prefix0` (`0` follows `/`).
pub(crate) fn below(relative: &str) -> (String, String) {
    if relative.is_empty() {
        // Everything but the library folder itself.
        (String::from("\u{1}"), String::from("\u{10FFFF}"))
    } else {
        (format!("{relative}/"), format!("{relative}0"))
    }
}

pub(crate) fn all(connection: &Connection) -> Result<Vec<LibraryFolder>> {
    let mut statement = connection.prepare_cached("select id, path from library_folder order by path")?;
    let folders = statement
        .query_map([], |row| {
            Ok(LibraryFolder {
                id: row.get(0)?,
                path: PathBuf::from(row.get::<_, String>(1)?),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(folders)
}

pub(crate) fn get(connection: &Connection, id: i64) -> Result<LibraryFolder> {
    connection
        .query_row("select id, path from library_folder where id = ?1", [id], |row| {
            Ok(LibraryFolder {
                id: row.get(0)?,
                path: PathBuf::from(row.get::<_, String>(1)?),
            })
        })
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("library folder {id}")))
}

/// What adding folders did.
#[derive(Debug, Default)]
pub(crate) struct Added {
    /// The library folders added.
    pub added: Vec<i64>,
    /// The library folders that were inside one added, and whose items and folders it took over.
    pub replaced: Vec<i64>,
}

/// Adds folders: one already in the library, or inside a library folder, adds nothing; one that contains library
/// folders takes their place, with their items, so that nothing is read again and no album loses an item.
pub(crate) fn add(connection: &mut Connection, paths: &[PathBuf], now_ms: i64) -> Result<Added> {
    let mut wanted = Vec::new();
    for path in paths {
        let path = normalize(path)?;
        if !path.is_dir() {
            return Err(Error::NotFound(format!("folder {}", path.display())));
        }
        if path.to_str().is_none() {
            return Err(Error::Invalid(format!(
                "folder {}: its name is not valid Unicode",
                path.display()
            )));
        }
        wanted.push(path);
    }
    let candidates = wanted.clone();
    wanted.retain(|path| {
        !candidates
            .iter()
            .any(|other| key(other) != key(path) && contains(other, path))
    });
    wanted.sort_by_key(|path| key(path));
    wanted.dedup_by_key(|path| key(path));

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing = all(&transaction)?;
    let mut added = Added::default();
    for path in wanted {
        if existing.iter().any(|folder| contains(&folder.path, &path)) {
            continue;
        }
        let text = path.to_str().unwrap_or_default();
        transaction.execute(
            "insert into library_folder (path, added_at) values (?1, ?2)",
            params![text, now_ms],
        )?;
        let id = transaction.last_insert_rowid();
        for inner in existing.iter().filter(|folder| contains(&path, &folder.path)) {
            let Some(prefix) = relative(&path, &inner.path) else {
                continue;
            };
            transaction.execute(
                "update folder set library_folder_id = ?1,
                     relative_path = case when relative_path = '' then ?2 else ?2 || '/' || relative_path end
                 where library_folder_id = ?3",
                params![id, prefix, inner.id],
            )?;
            for table in ["item", "file"] {
                transaction.execute(
                    &format!(
                        "update {table} set library_folder_id = ?1, relative_path = ?2 || '/' || relative_path
                         where library_folder_id = ?3"
                    ),
                    params![id, prefix, inner.id],
                )?;
            }
            transaction.execute("delete from library_folder where id = ?1", [inner.id])?;
            added.replaced.push(inner.id);
        }
        added.added.push(id);
    }
    transaction.commit()?;
    Ok(added)
}

/// Removes a library folder with its folders and items, which leave the albums. Returns the items' ids, whose
/// thumbnails go too.
pub(crate) fn remove(connection: &mut Connection, id: i64) -> Result<Vec<i64>> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    get(&transaction, id)?;
    let item_ids: Vec<i64> = {
        let mut statement = transaction.prepare("select id from item where library_folder_id = ?1")?;
        statement
            .query_map([id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    transaction.execute("delete from item where library_folder_id = ?1", [id])?;
    transaction.execute("delete from file where library_folder_id = ?1", [id])?;
    transaction.execute("delete from folder where library_folder_id = ?1", [id])?;
    transaction.execute("delete from library_folder where id = ?1", [id])?;
    transaction.commit()?;
    Ok(item_ids)
}

/// The library folders as Settings shows them. `scanning`: those the indexer is scanning now.
pub(crate) fn infos(connection: &Connection, scanning: &[i64]) -> Result<Vec<LibraryFolderInfo>> {
    let mut statement = connection.prepare_cached(
        "select l.id, l.path, l.missing,
             (select count(*) from folder f where f.library_folder_id = l.id),
             (select count(*) from file x where x.library_folder_id = l.id),
             count(i.id),
             coalesce(sum(i.pending_read = 0 or i.offline = 1), 0),
             coalesce(sum(i.offline = 0 and i.read_state != 0), 0),
             coalesce(sum(i.offline = 0 and i.read_state != 0 and i.thumbnail_state != 0), 0)
         from library_folder l left join item i on i.library_folder_id = l.id
         group by l.id order by l.path",
    )?;
    let infos = statement
        .query_map([], |row| {
            let id: i64 = row.get(0)?;
            let missing: bool = row.get(2)?;
            let folder_count: u32 = row.get(3)?;
            let file_count: u32 = row.get(4)?;
            let item_count: u32 = row.get(5)?;
            let read: u32 = row.get(6)?;
            let thumbnails_total: u32 = row.get(7)?;
            let thumbnails_done: u32 = row.get(8)?;
            let work = u64::from(item_count) + u64::from(thumbnails_total);
            let done = u64::from(read) + u64::from(thumbnails_done);
            let indexing = scanning.contains(&id) || done < work;
            let (state, progress) = if missing {
                (FolderState::Missing, None)
            } else if indexing {
                let progress = if work == 0 { 0.0 } else { done as f64 / work as f64 };
                (FolderState::Indexing, Some(progress.clamp(0.0, 1.0)))
            } else {
                (FolderState::UpToDate, None)
            };
            Ok(LibraryFolderInfo {
                id,
                path: row.get(1)?,
                item_count,
                file_count,
                folder_count,
                state,
                progress,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(infos)
}

/// Every folder of every library folder, the library folders themselves included, by their library folder's path and
/// then their own, each with how many items and other files it holds itself, the days its items were taken and its
/// cover: its own newest item, as its album from a folder has, or, with no item of its own, of the folders below.
pub(crate) fn tree(connection: &Connection) -> Result<Vec<FolderNode>> {
    let counts = |sql: &str| -> Result<HashMap<i64, u32>> {
        let mut statement = connection.prepare_cached(sql)?;
        let counts = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(counts)
    };
    let items = counts(&format!(
        "select i.folder_id, count(*) from item i where {} group by i.folder_id",
        crate::timeline::SHOWN
    ))?;
    let files = counts("select folder_id, count(*) from file group by folder_id")?;
    let own = shown_in_folders(connection)?;
    let mut statement = connection.prepare_cached(
        "select f.id, f.library_folder_id, f.parent_id, f.relative_path, f.name, l.path
         from folder f join library_folder l on l.id = f.library_folder_id
         order by l.path, f.relative_path",
    )?;
    let mut nodes: Vec<FolderNode> = statement
        .query_map([], |row| {
            let id: i64 = row.get(0)?;
            let relative: String = row.get(3)?;
            let root: String = row.get(5)?;
            Ok(FolderNode {
                id,
                library_folder_id: row.get(1)?,
                parent_id: row.get(2)?,
                name: row.get(4)?,
                path: absolute(Path::new(&root), &relative).to_string_lossy().into_owned(),
                items: items.get(&id).copied().unwrap_or(0),
                files: files.get(&id).copied().unwrap_or(0),
                first_day: None,
                last_day: None,
                cover_item_id: None,
                cover_stamp: None,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    // A folder with no item of its own shows what the folders below it hold: each folder's own is added to every
    // folder above it.
    let parents: HashMap<i64, Option<i64>> = nodes.iter().map(|node| (node.id, node.parent_id)).collect();
    let mut below: HashMap<i64, Shown> = HashMap::new();
    for (&id, shown) in &own {
        let mut parent = parents.get(&id).copied().flatten();
        while let Some(at) = parent {
            below
                .entry(at)
                .and_modify(|merged| merged.merge(shown))
                .or_insert_with(|| shown.clone());
            parent = parents.get(&at).copied().flatten();
        }
    }
    for node in &mut nodes {
        if let Some(shown) = own.get(&node.id).or_else(|| below.get(&node.id)) {
            node.first_day = Some(shown.first_day.clone());
            node.last_day = Some(shown.last_day.clone());
            node.cover_item_id = Some(shown.cover.1);
            node.cover_stamp = Some(shown.cover_stamp);
        }
    }
    Ok(nodes)
}

/// What a folder's items, or those of the folders below it, show on its tile.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    first_day: String,
    last_day: String,
    /// The newest item, by its date taken and then its id, as an album's cover is chosen.
    cover: (i64, i64),
    cover_stamp: i64,
}

impl Shown {
    fn merge(&mut self, other: &Shown) {
        if other.first_day < self.first_day {
            self.first_day.clone_from(&other.first_day);
        }
        if other.last_day > self.last_day {
            self.last_day.clone_from(&other.last_day);
        }
        if other.cover > self.cover {
            self.cover = other.cover;
            self.cover_stamp = other.cover_stamp;
        }
    }
}

/// Each folder's own items as its tile shows them: the days they were taken and the newest of them.
fn shown_in_folders(connection: &Connection) -> Result<HashMap<i64, Shown>> {
    let shown = crate::timeline::SHOWN;
    let mut statement = connection.prepare_cached(&format!(
        "select folder_id, first_day, last_day, taken_local_ms, id, stamp from (
             select i.folder_id, i.taken_local_ms, i.id, i.stamp,
                 min(i.taken_day) over folder as first_day, max(i.taken_day) over folder as last_day,
                 row_number() over (folder order by i.taken_local_ms desc, i.id desc) as place
             from item i where {shown}
             window folder as (partition by i.folder_id))
         where place = 1"
    ))?;
    let shown = statement
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                Shown {
                    first_day: row.get(1)?,
                    last_day: row.get(2)?,
                    cover: (row.get(3)?, row.get(4)?),
                    cover_stamp: row.get(5)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_paths_relative_to_their_library_folder() {
        let root = normalize(Path::new("/photos")).unwrap();
        assert_eq!(
            relative(&root, &root.join("2026").join("Alps")).as_deref(),
            Some("2026/Alps")
        );
        assert_eq!(relative(&root, &root).as_deref(), Some(""));
        assert_eq!(relative(&root, Path::new("/photos2/x")), None);
        assert_eq!(absolute(&root, "2026/Alps"), root.join("2026").join("Alps"));
        assert_eq!(absolute(&root, ""), root);
        assert_eq!(join("", "a.jpg"), "a.jpg");
        assert_eq!(join("2026", "a.jpg"), "2026/a.jpg");
        assert_eq!(parent("2026/Alps"), Some("2026"));
        assert_eq!(parent("2026"), Some(""));
        assert_eq!(parent(""), None);
        assert_eq!(name("2026/Alps", &root), "Alps");
        assert_eq!(name("", &root), "photos");
    }

    #[test]
    fn a_folder_contains_itself_and_what_is_inside() {
        assert!(contains(Path::new("/photos"), Path::new("/photos")));
        assert!(contains(Path::new("/photos"), Path::new("/photos/2026")));
        assert!(!contains(Path::new("/photos"), Path::new("/photos2")));
        assert!(contains(Path::new("/"), Path::new("/photos")));
    }

    #[test]
    fn the_range_below_a_folder() {
        let (from, to) = below("2026");
        for inside in ["2026/a.jpg", "2026/Alps/b.jpg"] {
            assert!(inside >= from.as_str() && inside < to.as_str(), "{inside}");
        }
        for outside in ["2026", "2026 Alps/a.jpg", "2025/a.jpg", "20260/a.jpg"] {
            assert!(!(outside >= from.as_str() && outside < to.as_str()), "{outside}");
        }
    }
}
