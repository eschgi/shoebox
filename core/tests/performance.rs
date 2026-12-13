//! A library of 100,000 items answers at once (`docs/architecture.md`: the timeline well under half a second). The
//! items are written into the database directly, as a scan of that many files would leave them; the times are
//! printed, and the limits leave room for a debug build on a slow runner.

mod common;

use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use common::TestLibrary;
use rusqlite::params;
use shoebox_core::{AlbumRef, SearchFilter, SearchQuery, ShowFilter, SortField, SortOrder, TimelineQuery};

const ITEMS: i64 = 100_000;
const FOLDERS: i64 = 500;
const LIMIT: Duration = Duration::from_secs(3);

fn timed<T>(what: &str, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = work();
    let elapsed = start.elapsed();
    println!("{what}: {elapsed:?}");
    assert!(elapsed < LIMIT, "{what} took {elapsed:?}");
    result
}

#[test]
fn a_library_of_100_000_items_answers_at_once() {
    let test = TestLibrary::new();
    let photos = test.folder("Photos");
    {
        let mut connection = rusqlite::Connection::open(test.data().join("library.sqlite")).unwrap();
        let transaction = connection.transaction().unwrap();
        transaction
            .execute(
                "insert into library_folder (id, path, added_at) values (1, ?1, 0)",
                [photos.to_str().unwrap()],
            )
            .unwrap();
        transaction
            .execute(
                "insert into folder (id, library_folder_id, parent_id, relative_path, name) values (1, 1, null, '', 'Photos')",
                [],
            )
            .unwrap();
        for folder in 0..FOLDERS {
            let name = format!("{folder:03}");
            transaction
                .execute(
                    "insert into folder (id, library_folder_id, parent_id, relative_path, name) values (?1, 1, 1, ?2, ?2)",
                    params![folder + 2, name],
                )
                .unwrap();
        }
        let mut insert = transaction
            .prepare(
                "insert into item (library_folder_id, folder_id, relative_path, file_name, name_key, kind, format,
                     mime_type, size_bytes, modified_at, added_at, stamp, read_state, pending_read, width, height,
                     aspect_milli, duration_ms, taken_local, taken_local_ms, taken_utc, taken_day, taken_source,
                     thumbnail_state)
                 values (1, ?1, ?2, ?3, ?4, ?5, 'JPEG', 'image/jpeg', ?6, ?7, ?7, 1, 1, 0, 4032, 3024, 1333, ?8, ?9,
                     ?10, ?10, ?11, 'exifOriginal', 1)",
            )
            .unwrap();
        // Ten years, an item every 53 minutes.
        let first = 1_480_000_000_000_i64;
        for index in 0..ITEMS {
            let folder = index % FOLDERS;
            let name = format!("IMG_{index:06}.jpg");
            let taken_ms = first + index * 53 * 60_000;
            let taken = DateTime::<Utc>::from_timestamp_millis(taken_ms).unwrap().naive_utc();
            let kind = i64::from(index % 10 == 0);
            insert
                .execute(params![
                    folder + 2,
                    format!("{folder:03}/{name}"),
                    name,
                    name.as_bytes(),
                    kind,
                    1_000_000 + index * 7 % 5_000_000,
                    taken_ms + 1000,
                    if kind == 1 { Some(15_000) } else { None },
                    taken.format("%Y-%m-%dT%H:%M:%S").to_string(),
                    taken_ms,
                    taken.format("%Y-%m-%d").to_string(),
                ])
                .unwrap();
        }
        drop(insert);
        transaction.commit().unwrap();
    }
    let library = &test.library;

    let timeline = timed("the timeline by the date taken", || {
        library.timeline(&TimelineQuery::default()).unwrap()
    });
    assert_eq!(timeline.total, ITEMS as u32);
    assert!(timeline.groups.len() > 3000, "{} days", timeline.groups.len());
    let json = timed("the timeline as JSON", || serde_json::to_string(&timeline).unwrap());
    println!("the timeline's JSON: {} bytes", json.len());
    timed("oldest first", || {
        library
            .timeline(&TimelineQuery {
                order: SortOrder::Asc,
                ..TimelineQuery::default()
            })
            .unwrap()
    });
    timed("by name", || {
        library
            .timeline(&TimelineQuery {
                sort: SortField::Name,
                ..TimelineQuery::default()
            })
            .unwrap()
    });
    timed("by size", || {
        library
            .timeline(&TimelineQuery {
                sort: SortField::Size,
                ..TimelineQuery::default()
            })
            .unwrap()
    });
    timed("by the date modified", || {
        library
            .timeline(&TimelineQuery {
                sort: SortField::Modified,
                ..TimelineQuery::default()
            })
            .unwrap()
    });
    let videos = timed("videos alone", || {
        library
            .timeline(&TimelineQuery {
                show: ShowFilter::Videos,
                ..TimelineQuery::default()
            })
            .unwrap()
    });
    assert_eq!(videos.total, (ITEMS / 10) as u32);

    let some: Vec<i64> = timeline
        .groups
        .iter()
        .flat_map(|group| &group.items)
        .map(|entry| entry.0)
        .step_by(10)
        .collect();
    let album = timed("an album of 10,000 items", || {
        library.create_album("Ten thousand", &some).unwrap()
    });
    assert_eq!(album.item_count, 10_000);
    let albums = timed("the albums", || library.albums().unwrap());
    assert_eq!(albums.folders.len(), FOLDERS as usize);
    let AlbumRef::Own { id } = album.album else {
        panic!("an album of one's own")
    };
    let in_album = timed("an album's timeline", || {
        library
            .timeline(&TimelineQuery {
                album: Some(AlbumRef::Own { id }),
                ..TimelineQuery::default()
            })
            .unwrap()
    });
    assert_eq!(in_album.total, 10_000);
    timed("an item's details", || library.item_details(some[0]).unwrap());
    let found = timed("a search", || {
        library
            .search(&SearchQuery {
                filter: SearchFilter {
                    text: "img_0042".into(),
                    ..SearchFilter::default()
                },
                show: ShowFilter::All,
                limit: 60,
                file_limit: 60,
            })
            .unwrap()
    });
    assert_eq!(found.photos + found.videos, 100);
    timed("what there is to search", || library.search_overview().unwrap());
    timed("the library folders", || library.library_folders().unwrap());

    // A thousand pairs of copies the same byte for byte, and a thousand pairs that look alike.
    {
        let connection = rusqlite::Connection::open(test.data().join("library.sqlite")).unwrap();
        connection
            .execute(
                "update item set sha256 = cast((id + 1) / 2 as blob), hashed_stamp = stamp where id <= 2000",
                [],
            )
            .unwrap();
        connection
            .execute(
                "insert into similar_pair (first_id, second_id, distance)
                 select id, id + 1, 0.01 from item where id > 2000 and id <= 4000 and id % 2 = 1",
                [],
            )
            .unwrap();
    }
    let duplicates = timed("the duplicates", || library.duplicates().unwrap());
    assert_eq!(duplicates.groups.len(), 2000);
}
