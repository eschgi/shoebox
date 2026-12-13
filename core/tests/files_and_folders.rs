//! Every file of the library, not only photos and videos: found, counted and shown by its kind in the timeline and the
//! folders; and files and folders copied, moved, renamed, made and moved to the Recycle Bin, with the library following.

mod common;

use std::fs;
use std::path::Path;

use common::{Exif, TestLibrary, id_of, other_files, timeline_ids, write_jpeg};
use shoebox_core::{
    AlbumRef, ErrorCode, FileKind, Library, Selection, SettingsPatch, ShowFilter, SortField, SortOrder, Target,
    TimelineQuery, Transfer,
};

fn no_watching(test: &TestLibrary) {
    test.library
        .update_settings(SettingsPatch {
            watch_folders: Some(false),
            ..SettingsPatch::default()
        })
        .unwrap();
}

fn photo(path: &Path, date: &str) {
    write_jpeg(
        path,
        64,
        48,
        Some(&Exif {
            date_time_original: Some(date),
            ..Exif::default()
        }),
    );
}

/// How many items, and the names of the other files, sorted.
fn shown(library: &Library, show: ShowFilter) -> (usize, Vec<String>) {
    let timeline = library
        .timeline(&TimelineQuery {
            show,
            ..TimelineQuery::default()
        })
        .unwrap();
    let items = timeline.groups.iter().map(|group| group.items.len()).sum();
    let mut files: Vec<String> = timeline
        .groups
        .into_iter()
        .flat_map(|group| group.files)
        .map(|file| file.2)
        .collect();
    files.sort();
    (items, files)
}

fn folder_id(library: &Library, path: &Path) -> i64 {
    library
        .folders()
        .unwrap()
        .into_iter()
        .find(|node| Path::new(&node.path) == path)
        .unwrap_or_else(|| panic!("no folder {}", path.display()))
        .id
}

fn file_id(library: &Library, name: &str) -> i64 {
    library
        .timeline(&TimelineQuery {
            show: ShowFilter::Everything,
            ..TimelineQuery::default()
        })
        .unwrap()
        .groups
        .into_iter()
        .flat_map(|group| group.files)
        .find(|file| file.2 == name)
        .unwrap_or_else(|| panic!("no file {name}"))
        .0
}

#[test]
fn a_folder_shows_its_newest_item_and_its_days_or_those_of_the_folders_below() {
    let test = TestLibrary::new();
    no_watching(&test);
    let root = test.folder("Photos");
    photo(&root.join("Garden.jpg"), "2025:05:01 10:00:00");
    photo(&root.join("2026").join("Alps").join("IMG_1.jpg"), "2026:11:28 16:50:00");
    photo(&root.join("2026").join("Alps").join("IMG_2.jpg"), "2026:11:29 08:10:00");
    photo(&root.join("2026").join("Ski").join("IMG_3.jpg"), "2026:02:10 12:00:00");
    fs::create_dir_all(root.join("Papers")).unwrap();
    fs::write(root.join("Papers").join("Plan.pdf"), b"%PDF-1.7").unwrap();
    test.library.start();
    test.library.add_library_folders(std::slice::from_ref(&root)).unwrap();
    test.wait_until_idle();
    let library = &test.library;
    let folders = library.folders().unwrap();
    let node = |name: &str| folders.iter().find(|node| node.name == name).unwrap();
    let shown = |name: &str| {
        let node = node(name);
        (node.first_day.clone(), node.last_day.clone(), node.cover_item_id)
    };
    let day = |day: &str| Some(day.to_string());

    // Its own items: the library folder's photo, not those of the folders below.
    assert_eq!(
        shown("Photos"),
        (day("2025-05-01"), day("2025-05-01"), Some(id_of(library, "Garden.jpg")))
    );
    assert_eq!(
        shown("Alps"),
        (day("2026-11-28"), day("2026-11-29"), Some(id_of(library, "IMG_2.jpg")))
    );
    assert!(node("Alps").cover_stamp.is_some());
    // None of its own: those of the folders below, the newest of all of them.
    assert_eq!(
        shown("2026"),
        (day("2026-02-10"), day("2026-11-29"), Some(id_of(library, "IMG_2.jpg")))
    );
    // No photo or video anywhere in it.
    assert_eq!(shown("Papers"), (None, None, None));

    // The same cover as its album from a folder.
    let albums = library.albums().unwrap();
    let alps = albums.folders.iter().find(|album| album.name == "Alps").unwrap();
    assert_eq!(alps.cover_item_id, node("Alps").cover_item_id);
}

#[test]
fn every_file_is_found_counted_and_shown_by_its_kind() {
    let test = TestLibrary::new();
    no_watching(&test);
    let root = test.folder("Pictures");
    photo(&root.join("Trips").join("IMG_1.jpg"), "2026:11:28 16:50:00");
    fs::write(root.join("Trips").join("Plan.pdf"), b"%PDF-1.7").unwrap();
    fs::write(root.join("Trips").join("Memo.m4a"), b"audio").unwrap();
    fs::write(root.join("Budget.xlsx"), b"sheet").unwrap();
    fs::write(root.join("Backup.zip"), b"zip").unwrap();
    fs::write(root.join("Contacts.vcf"), b"vcard").unwrap();
    fs::write(root.join("Thumbs.db"), b"the system's").unwrap();
    test.library.start();
    test.library.add_library_folders(std::slice::from_ref(&root)).unwrap();
    test.wait_until_idle();
    let library = &test.library;

    // Photos and videos, as the timeline always showed them; then each kind; then everything.
    let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    assert_eq!(shown(library, ShowFilter::All), (1, vec![]));
    assert_eq!(
        shown(library, ShowFilter::Documents),
        (0, names(&["Budget.xlsx", "Plan.pdf"]))
    );
    assert_eq!(shown(library, ShowFilter::Audio), (0, names(&["Memo.m4a"])));
    assert_eq!(shown(library, ShowFilter::Archives), (0, names(&["Backup.zip"])));
    assert_eq!(shown(library, ShowFilter::Other), (0, names(&["Contacts.vcf"])));
    assert_eq!(
        shown(library, ShowFilter::Everything),
        (
            1,
            names(&["Backup.zip", "Budget.xlsx", "Contacts.vcf", "Memo.m4a", "Plan.pdf"])
        )
    );
    assert!(other_files(library).contains(&("Plan.pdf".to_string(), FileKind::Pdf)));
    let counts = library.timeline(&TimelineQuery::default()).unwrap().counts;
    assert_eq!(
        (
            counts.photos,
            counts.videos,
            counts.documents,
            counts.audio,
            counts.archives,
            counts.other
        ),
        (1, 0, 2, 1, 1, 1)
    );

    // The counts: the indexer's, the library folder's, and each folder's own.
    let status = library.status();
    assert_eq!((status.items_total, status.files_total), (1, 5));
    let info = &library.library_folders().unwrap()[0];
    assert_eq!((info.item_count, info.file_count), (1, 5));
    let folders = library.folders().unwrap();
    assert_eq!(folders[0].parent_id, None, "the library folder comes first");
    assert_eq!((folders[0].items, folders[0].files), (0, 3));
    let trips = folders.iter().find(|node| node.name == "Trips").unwrap();
    assert_eq!((trips.items, trips.files, trips.parent_id), (1, 2, Some(folders[0].id)));

    // A folder shows what it holds itself.
    let in_trips = library
        .timeline(&TimelineQuery {
            show: ShowFilter::Everything,
            folder: Some(trips.id),
            ..TimelineQuery::default()
        })
        .unwrap();
    assert_eq!((in_trips.total, in_trips.files), (1, 2));
    assert_eq!((in_trips.counts.photos, in_trips.counts.documents), (1, 1));

    // By name, items and files make one grid, whose order the group tells.
    let by_name = library
        .timeline(&TimelineQuery {
            sort: SortField::Name,
            order: SortOrder::Asc,
            show: ShowFilter::Everything,
            ..TimelineQuery::default()
        })
        .unwrap();
    assert_eq!(by_name.groups.len(), 1);
    assert_eq!(by_name.groups[0].sequence.as_deref(), Some("fffiff"));
    let facts: Vec<&str> = by_name.groups[0]
        .item_facts
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(facts, ["IMG_1.jpg"]);

    // An album shows its items alone, whatever is shown.
    let album = library.create_album("Trips", &[id_of(library, "IMG_1.jpg")]).unwrap();
    let in_album = library
        .timeline(&TimelineQuery {
            show: ShowFilter::Everything,
            album: Some(album.album),
            ..TimelineQuery::default()
        })
        .unwrap();
    assert_eq!((in_album.total, in_album.files), (1, 0));

    // A file gone leaves the library at the next scan.
    fs::remove_file(root.join("Backup.zip")).unwrap();
    library.rescan(None).unwrap();
    test.wait_until_idle();
    assert_eq!(shown(library, ShowFilter::Archives), (0, vec![]));
    assert_eq!(library.status().files_total, 4);
}

#[test]
fn files_and_folders_are_made_moved_renamed_copied_and_recycled() {
    let test = TestLibrary::new();
    no_watching(&test);
    let root = test.folder("Pictures");
    let rome_path = root.join("Trips").join("Rome");
    photo(&rome_path.join("IMG_1.jpg"), "2025:06:01 10:00:00");
    fs::write(rome_path.join("Tickets.pdf"), b"%PDF-1.7").unwrap();
    fs::write(root.join("Notes.txt"), b"notes").unwrap();
    let outside = test.folder("Elsewhere");
    test.library.start();
    test.library.add_library_folders(std::slice::from_ref(&root)).unwrap();
    test.wait_until_idle();
    let library = &test.library;
    let photo_id = id_of(library, "IMG_1.jpg");
    let album = library.create_album("Rome", &[photo_id]).unwrap();
    let rome = folder_id(library, &rome_path);
    let notes = file_id(library, "Notes.txt");
    let tickets = file_id(library, "Tickets.pdf");
    let in_album = |library: &Library| {
        library
            .timeline(&TimelineQuery {
                album: Some(album.album),
                ..TimelineQuery::default()
            })
            .unwrap()
            .total
    };

    // A new folder; a name taken fails and makes nothing.
    let sorted = library.create_folder(folder_id(library, &root), "Sorted").unwrap();
    assert!(root.join("Sorted").is_dir());
    assert_eq!(Path::new(&sorted.path), root.join("Sorted"));
    let error = library.create_folder(folder_id(library, &root), "Sorted").unwrap_err();
    assert_eq!(error.code(), ErrorCode::Exists);

    // A folder moved into it takes its photo along, which keeps its album, and keeps its album from the folder.
    let report = library
        .move_to(
            &Selection {
                folders: vec![rome],
                ..Selection::default()
            },
            &root.join("Sorted"),
        )
        .unwrap();
    assert_eq!((report.moved, report.failed, report.in_library), (1, 0, true));
    let moved = root.join("Sorted").join("Rome");
    assert!(moved.join("IMG_1.jpg").is_file() && !rome_path.exists());
    assert_eq!(id_of(library, "IMG_1.jpg"), photo_id);
    assert_eq!(in_album(library), 1);
    assert_eq!(folder_id(library, &moved), rome);
    assert_eq!(file_id(library, "Tickets.pdf"), tickets);
    let folder_album = library
        .albums()
        .unwrap()
        .folders
        .into_iter()
        .find(|album| album.album == AlbumRef::Folder { id: rome });
    assert!(folder_album.is_some(), "the folder keeps its album");

    // Renaming a file, a folder and an item; a name taken fails and replaces nothing.
    assert_eq!(
        library.rename(Target::File { id: notes }, "Ideas.txt").unwrap(),
        "Ideas.txt"
    );
    assert!(root.join("Ideas.txt").is_file() && !root.join("Notes.txt").exists());
    assert_eq!(file_id(library, "Ideas.txt"), notes);
    library.rename(Target::Folder { id: rome }, "Rome 2025").unwrap();
    let renamed = root.join("Sorted").join("Rome 2025");
    assert!(renamed.join("Tickets.pdf").is_file());
    assert_eq!(folder_id(library, &renamed), rome);
    let error = library
        .rename(Target::Item { id: photo_id }, "Tickets.pdf")
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::Exists);
    assert_eq!(fs::read(renamed.join("Tickets.pdf")).unwrap(), b"%PDF-1.7");
    library.rename(Target::Item { id: photo_id }, "Colosseum.jpg").unwrap();
    assert!(renamed.join("Colosseum.jpg").is_file());
    assert_eq!(in_album(library), 1);
    let error = library.rename(Target::File { id: tickets }, "a/b.pdf").unwrap_err();
    assert_eq!(error.code(), ErrorCode::Invalid);
    let library_folder = folder_id(library, &root);
    let error = library
        .rename(Target::Folder { id: library_folder }, "Photos")
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::Invalid, "a library folder keeps its name");

    // Copies of a folder and a file outside the library: nothing replaced, nothing left behind.
    let report = library
        .copy_to(
            &Selection {
                files: vec![notes],
                folders: vec![rome],
                ..Selection::default()
            },
            &outside,
        )
        .unwrap();
    assert_eq!((report.copied, report.failed), (2, 0));
    assert!(outside.join("Rome 2025").join("Colosseum.jpg").is_file());
    assert!(outside.join("Ideas.txt").is_file());
    assert!(renamed.join("Colosseum.jpg").is_file() && root.join("Ideas.txt").is_file());

    // A file moved out of the library leaves it.
    let report = library
        .move_to(
            &Selection {
                files: vec![tickets],
                ..Selection::default()
            },
            &outside,
        )
        .unwrap();
    assert_eq!((report.moved, report.in_library), (1, false));
    assert!(outside.join("Tickets.pdf").is_file());
    assert!(
        !shown(library, ShowFilter::Everything)
            .1
            .contains(&"Tickets.pdf".to_string())
    );

    // The Recycle Bin takes a folder with its photo, and a file; the library lets them go.
    let recycled = library
        .recycle(&Selection {
            files: vec![notes],
            folders: vec![rome],
            ..Selection::default()
        })
        .unwrap();
    assert_eq!(recycled, 2);
    assert!(!renamed.exists() && !root.join("Ideas.txt").exists());
    assert!(timeline_ids(library).is_empty());
    assert_eq!(in_album(library), 0);
    assert!(library.folders().unwrap().iter().all(|node| node.id != rome));
    assert_eq!(shown(library, ShowFilter::Everything), (0, vec![]));
}

#[test]
fn what_is_dropped_from_explorer_is_copied_in_and_a_stop_keeps_what_came() {
    use std::sync::atomic::{AtomicBool, Ordering};

    use shoebox_core::TransferProgress;

    let test = TestLibrary::new();
    no_watching(&test);
    let root = test.folder("Pictures");
    fs::create_dir_all(root.join("Trips")).unwrap();
    fs::write(root.join("Trips").join("Packing list.txt"), b"socks").unwrap();
    let desktop = test.folder("Desktop");
    fs::write(desktop.join("Packing list.txt"), b"boots").unwrap();
    fs::create_dir_all(desktop.join("Wedding Laura").join("Party")).unwrap();
    photo(&desktop.join("Wedding Laura").join("IMG_1.jpg"), "2026:06:20 15:00:00");
    fs::write(
        desktop.join("Wedding Laura").join("Party").join("Speech.docx"),
        vec![1u8; 3000],
    )
    .unwrap();
    test.library.start();
    test.library.add_library_folders(std::slice::from_ref(&root)).unwrap();
    test.wait_until_idle();
    let library = &test.library;
    let trips = root.join("Trips");

    // Dropped onto Trips: copied in, a name taken there numbered, the folder whole, and every byte counted.
    let stop = AtomicBool::new(false);
    let last = std::cell::Cell::new(TransferProgress::default());
    let observer = |progress: TransferProgress| last.set(progress);
    let transfer = Transfer::new(&stop, &observer);
    let dropped = [desktop.join("Packing list.txt"), desktop.join("Wedding Laura")];
    let report = library.copy_paths_to(&dropped, &trips, &transfer).unwrap();
    assert_eq!((report.copied, report.failed, report.stopped), (2, 0, false));
    assert_eq!(fs::read(trips.join("Packing list.txt")).unwrap(), b"socks");
    assert_eq!(fs::read(trips.join("Packing list (2).txt")).unwrap(), b"boots");
    assert!(trips.join("Wedding Laura").join("Party").join("Speech.docx").is_file());
    assert_eq!((last.get().files_done, last.get().files_total), (3, 3));
    assert_eq!(last.get().bytes_done, last.get().bytes_total);
    assert!(
        desktop.join("Wedding Laura").join("IMG_1.jpg").is_file(),
        "what was dropped stays where it was"
    );
    test.wait_until_idle();
    assert!(
        shown(library, ShowFilter::Everything)
            .1
            .contains(&"Packing list (2).txt".to_string())
    );

    // Stopped as it starts: nothing comes, and what was there stays as it was.
    let stop = AtomicBool::new(true);
    let transfer = Transfer::new(&stop, &observer);
    let report = library.copy_paths_to(&dropped, &trips, &transfer).unwrap();
    assert_eq!((report.copied, report.stopped), (0, true));
    assert!(!trips.join("Wedding Laura (2)").exists() && !trips.join("Packing list (3).txt").exists());

    // A copy within the library stopped after its first file keeps that file and leaves the folder out.
    let packing = file_id(library, "Packing list.txt");
    let wedding = folder_id(library, &trips.join("Wedding Laura"));
    let backup = test.folder("Backup");
    let stop = AtomicBool::new(false);
    let observer = |progress: TransferProgress| {
        if progress.files_done >= 1 {
            stop.store(true, Ordering::Relaxed);
        }
    };
    let transfer = Transfer::new(&stop, &observer);
    let report = library
        .copy_to_watched(
            &Selection {
                files: vec![packing],
                folders: vec![wedding],
                ..Selection::default()
            },
            &backup,
            &transfer,
        )
        .unwrap();
    assert_eq!((report.copied, report.stopped), (1, true));
    assert!(backup.join("Packing list.txt").is_file());
    assert!(!backup.join("Wedding Laura").exists());
}

#[test]
fn what_is_dropped_from_explorer_is_moved_in_and_what_the_library_knew_keeps_its_rows() {
    let test = TestLibrary::new();
    no_watching(&test);
    let root = test.folder("Pictures");
    let rome_path = root.join("Trips").join("Rome");
    photo(&rome_path.join("IMG_1.jpg"), "2025:06:01 10:00:00");
    fs::write(rome_path.join("Tickets.pdf"), b"%PDF-1.7").unwrap();
    fs::create_dir_all(root.join("Sorted")).unwrap();
    fs::write(root.join("Sorted").join("Packing list.txt"), b"socks").unwrap();
    let desktop = test.folder("Desktop");
    fs::write(desktop.join("Packing list.txt"), b"boots").unwrap();
    fs::create_dir_all(desktop.join("Wedding Laura")).unwrap();
    photo(&desktop.join("Wedding Laura").join("IMG_2.jpg"), "2026:06:20 15:00:00");
    test.library.start();
    test.library.add_library_folders(std::slice::from_ref(&root)).unwrap();
    test.wait_until_idle();
    let library = &test.library;
    let sorted = root.join("Sorted");
    let photo_id = id_of(library, "IMG_1.jpg");
    let album = library.create_album("Rome", &[photo_id]).unwrap();
    let rome = folder_id(library, &rome_path);
    let tickets = file_id(library, "Tickets.pdf");

    // From the desktop: moved in, a name taken there numbered, and nothing left behind.
    let transfer = Transfer::unwatched();
    let dropped = [desktop.join("Packing list.txt"), desktop.join("Wedding Laura")];
    let report = library.move_paths_to(&dropped, &sorted, &transfer).unwrap();
    assert_eq!((report.moved, report.failed, report.in_library), (2, 0, true));
    assert_eq!(fs::read(sorted.join("Packing list.txt")).unwrap(), b"socks");
    assert_eq!(fs::read(sorted.join("Packing list (2).txt")).unwrap(), b"boots");
    assert!(sorted.join("Wedding Laura").join("IMG_2.jpg").is_file());
    assert!(!desktop.join("Packing list.txt").exists() && !desktop.join("Wedding Laura").exists());
    test.wait_until_idle();
    let (items, files) = shown(library, ShowFilter::Everything);
    assert_eq!(items, 2);
    assert!(files.contains(&"Packing list (2).txt".to_string()));

    // From the library itself: a photo keeps its row and its album, a folder its row and its album, a file its row.
    let report = library
        .move_paths_to(
            &[rome_path.join("IMG_1.jpg"), rome_path.join("Tickets.pdf")],
            &sorted,
            &transfer,
        )
        .unwrap();
    assert_eq!(report.moved, 2);
    assert_eq!(id_of(library, "IMG_1.jpg"), photo_id);
    assert_eq!(file_id(library, "Tickets.pdf"), tickets);
    let in_album = library
        .timeline(&TimelineQuery {
            album: Some(album.album),
            ..TimelineQuery::default()
        })
        .unwrap()
        .total;
    assert_eq!(in_album, 1);
    let report = library
        .move_paths_to(std::slice::from_ref(&rome_path), &sorted, &transfer)
        .unwrap();
    assert_eq!(report.moved, 1);
    assert_eq!(folder_id(library, &sorted.join("Rome")), rome);
    test.wait_until_idle();
    assert_eq!(id_of(library, "IMG_1.jpg"), photo_id);

    // Already there, a library folder, and a folder holding one stay where they are.
    let report = library
        .move_paths_to(
            &[
                sorted.join("Packing list.txt"),
                root.clone(),
                test.dir.path().to_path_buf(),
            ],
            &sorted,
            &transfer,
        )
        .unwrap();
    assert_eq!((report.moved, report.already_there, report.failed), (0, 1, 2));
    assert!(root.join("Sorted").join("Packing list.txt").is_file());
}

#[test]
fn what_is_dragged_out_to_explorer_goes_by_its_paths_but_never_a_library_folder() {
    let test = TestLibrary::new();
    no_watching(&test);
    let root = test.folder("Pictures");
    let rome_path = root.join("Trips").join("Rome");
    photo(&rome_path.join("IMG_1.jpg"), "2025:06:01 10:00:00");
    fs::write(root.join("Notes.txt"), b"notes").unwrap();
    test.library.start();
    test.library.add_library_folders(std::slice::from_ref(&root)).unwrap();
    test.wait_until_idle();
    let library = &test.library;
    let photo_id = id_of(library, "IMG_1.jpg");
    let notes = file_id(library, "Notes.txt");
    let rome = folder_id(library, &rome_path);
    let library_folder = folder_id(library, &root);

    // Items, files and folders, in that order; the library folder itself and what the library does not know stay out.
    let paths = library
        .paths_of(&Selection {
            items: vec![photo_id, 99_999],
            files: vec![notes],
            folders: vec![library_folder, rome],
        })
        .unwrap();
    assert_eq!(
        paths,
        vec![rome_path.join("IMG_1.jpg"), root.join("Notes.txt"), rome_path.clone()]
    );

    // What is gone from the disk, as one moved in Explorer before the scan saw it, stays out too.
    fs::remove_file(root.join("Notes.txt")).unwrap();
    let paths = library
        .paths_of(&Selection {
            files: vec![notes],
            ..Selection::default()
        })
        .unwrap();
    assert!(paths.is_empty());
}

#[test]
fn the_files_folder_joins_the_library_once() {
    let mut test = TestLibrary::new();
    no_watching(&test);
    let files = test.dir.path().join("Downloads").join("From phone");
    fs::create_dir_all(&files).unwrap();
    fs::write(files.join("Boarding pass.pdf"), b"%PDF-1.7").unwrap();
    test.library
        .update_settings(SettingsPatch {
            receive_files_folder: Some(files.to_string_lossy().into_owned()),
            ..SettingsPatch::default()
        })
        .unwrap();
    let library_folder = |library: &Library| {
        library
            .library_folders()
            .unwrap()
            .into_iter()
            .find(|info| Path::new(&info.path) == files)
            .map(|info| info.id)
    };

    // The first start after the update makes the files folder, which a page of its own listed, a library folder.
    test.library.start();
    let id = library_folder(&test.library).expect("the files folder is a library folder");
    test.wait_until_idle();
    assert_eq!(shown(&test.library, ShowFilter::Documents).1, ["Boarding pass.pdf"]);

    // Removed from the library, it stays out at the next start.
    test.library.remove_library_folder(id).unwrap();
    test.reopen();
    no_watching(&test);
    test.library.start();
    assert_eq!(library_folder(&test.library), None);
}
