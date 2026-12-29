//! The two SQLite databases: `library.sqlite` and `thumbnails.sqlite`, in WAL mode so that the UI reads while the
//! indexer writes. Their schema is the SQL files beside this one, applied in order and counted by `PRAGMA user_version`.

use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::Connection;

use crate::error::{Error, Result};

const LIBRARY_MIGRATIONS: &[&str] = &[
    include_str!("library/001_initial.sql"),
    include_str!("library/002_files.sql"),
    include_str!("library/003_duplicates.sql"),
    include_str!("library/004_taken_change.sql"),
    include_str!("library/005_rotation.sql"),
];
const THUMBNAIL_MIGRATIONS: &[&str] = &[include_str!("thumbnails/001_initial.sql")];

/// How many idle connections a pool keeps.
const IDLE_CONNECTIONS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Library,
    Thumbnails,
}

/// One database and a pool of connections to it, for the API's callers on any thread.
pub(crate) struct Db {
    path: PathBuf,
    kind: Kind,
    idle: Mutex<Vec<Connection>>,
}

impl Db {
    /// Opens the database, creating it the first time, and brings its schema up to date.
    pub(crate) fn open(path: PathBuf, kind: Kind) -> Result<Db> {
        let connection = connect(&path, kind)?;
        migrate(&connection, kind)?;
        Ok(Db {
            path,
            kind,
            idle: Mutex::new(vec![connection]),
        })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// A connection from the pool; it goes back when dropped.
    pub(crate) fn get(&self) -> Result<Pooled<'_>> {
        let idle = self.idle.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).pop();
        let connection = match idle {
            Some(connection) => connection,
            None => connect(&self.path, self.kind)?,
        };
        Ok(Pooled {
            db: self,
            connection: Some(connection),
        })
    }

    /// A connection of its own, for a thread that keeps it.
    pub(crate) fn connect(&self) -> Result<Connection> {
        connect(&self.path, self.kind)
    }
}

/// A connection borrowed from a [`Db`]'s pool.
pub(crate) struct Pooled<'a> {
    db: &'a Db,
    connection: Option<Connection>,
}

impl Deref for Pooled<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.connection
            .as_ref()
            .expect("a pooled connection is there until dropped")
    }
}

impl DerefMut for Pooled<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        self.connection
            .as_mut()
            .expect("a pooled connection is there until dropped")
    }
}

impl Drop for Pooled<'_> {
    fn drop(&mut self) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        if !connection.is_autocommit() {
            // A transaction left open by a panic: the connection is dropped, which rolls it back.
            return;
        }
        let mut idle = self.db.idle.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if idle.len() < IDLE_CONNECTIONS {
            idle.push(connection);
        }
    }
}

fn connect(path: &Path, kind: Kind) -> Result<Connection> {
    let connection = Connection::open(path)?;
    connection.busy_timeout(Duration::from_secs(10))?;
    if kind == Kind::Thumbnails {
        // Thumbnails are blobs of some 30 KB: larger pages read them in fewer steps. Only a new database takes it.
        connection.pragma_update(None, "page_size", 16384)?;
    }
    let mode: String = connection.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        log::warn!("{} is in journal mode {mode}, not WAL", path.display());
    }
    connection.execute_batch(
        "PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA temp_store = MEMORY;
         PRAGMA journal_size_limit = 67108864;",
    )?;
    connection.set_prepared_statement_cache_capacity(64);
    Ok(connection)
}

fn migrate(connection: &Connection, kind: Kind) -> Result<()> {
    let migrations = match kind {
        Kind::Library => LIBRARY_MIGRATIONS,
        Kind::Thumbnails => THUMBNAIL_MIGRATIONS,
    };
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let version = usize::try_from(version).unwrap_or(usize::MAX);
    if version > migrations.len() {
        return Err(Error::Invalid(format!(
            "the database is of a newer Shoebox (schema {version}, this one knows {})",
            migrations.len()
        )));
    }
    for (index, sql) in migrations.iter().enumerate().skip(version) {
        let transaction = connection.unchecked_transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", index + 1)?;
        transaction.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_both_databases_and_counts_their_schema() {
        let dir = tempfile::tempdir().unwrap();
        for kind in [Kind::Library, Kind::Thumbnails] {
            let path = dir.path().join(format!("{kind:?}.sqlite"));
            let db = Db::open(path.clone(), kind).unwrap();
            let connection = db.get().unwrap();
            let version: i64 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap();
            let migrations = match kind {
                Kind::Library => LIBRARY_MIGRATIONS.len(),
                Kind::Thumbnails => THUMBNAIL_MIGRATIONS.len(),
            };
            assert_eq!(version, i64::try_from(migrations).unwrap());
            let mode: String = connection
                .pragma_query_value(None, "journal_mode", |row| row.get(0))
                .unwrap();
            assert_eq!(mode, "wal");
            drop(connection);
            // Opening again applies nothing twice.
            Db::open(path, kind).unwrap();
        }
    }

    #[test]
    fn refuses_a_newer_schema() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        {
            let connection = Connection::open(&path).unwrap();
            connection.pragma_update(None, "user_version", 99).unwrap();
        }
        assert!(matches!(Db::open(path, Kind::Library), Err(Error::Invalid(_))));
    }

    #[test]
    fn hands_out_and_takes_back_connections() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path().join("library.sqlite"), Kind::Library).unwrap();
        let first = db.get().unwrap();
        let second = db.get().unwrap();
        drop(first);
        drop(second);
        assert_eq!(db.idle.lock().unwrap().len(), 2);
    }
}
