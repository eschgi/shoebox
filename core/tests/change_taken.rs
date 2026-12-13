//! Changing the date taken through the library (`docs/architecture.md`, *Changing the date taken*): written into the
//! files that take it and read back from them by the same rules, kept in Shoebox for the others, and put back.

mod common;

use std::fs;

use common::{Exif, TestLibrary, Video, id_of, write_jpeg, write_png, write_video};
use shoebox_core::{KeptReason, TakenChange, TakenSource};

fn photos(test: &TestLibrary) -> std::path::PathBuf {
    let photos = test.folder("Photos");
    write_jpeg(
        &photos.join("IMG_1234.jpg"),
        64,
        48,
        Some(&Exif {
            make: Some("Canon"),
            date_time_original: Some("2024:05:21 14:30:12"),
            offset_time_original: Some("+02:00"),
            create_date: Some("2024:05:21 14:30:12"),
            ..Exif::default()
        }),
    );
    write_png(&photos.join("Screenshot_2024-05-22-09-15-00.png"), 32, 16);
    write_video(
        &photos.join("IMG_0001.MOV"),
        &Video {
            brand: b"qt  ",
            movie_header_unix: Some(1_716_537_600),
            duration_ms: 1_000,
            width: 640,
            height: 480,
            turned: false,
            keys: &[("com.apple.quicktime.creationdate", "2024-05-24T10:00:00+0200")],
        },
    );
    // A GIF and a RAW file keep their date in Shoebox.
    fs::write(photos.join("IMG_20240525_080000.gif"), b"GIF89a\x01\0\x01\0\0\0\0;").unwrap();
    common::write_tiff(&photos.join("DSC04797.NEF"), 16, 16);
    photos
}

fn started(test: &TestLibrary, photos: &std::path::Path) {
    test.library.start();
    test.library.add_library_folders(&[photos.to_path_buf()]).unwrap();
    test.wait_until_idle();
}

#[test]
fn a_day_later_in_the_files_and_back() {
    let test = TestLibrary::new();
    let photos = photos(&test);
    started(&test, &photos);
    let library = &test.library;
    let names = [
        "IMG_1234.jpg",
        "Screenshot_2024-05-22-09-15-00.png",
        "IMG_0001.MOV",
        "IMG_20240525_080000.gif",
        "DSC04797.NEF",
    ];
    let ids: Vec<i64> = names.iter().map(|name| id_of(library, name)).collect();
    let before: Vec<_> = ids.iter().map(|id| library.item_details(*id).unwrap()).collect();

    let plan = library.taken_plan(&ids).unwrap();
    let kept: Vec<_> = plan.iter().map(|item| item.kept).collect();
    assert_eq!(
        kept,
        [None, None, None, Some(KeptReason::Format), Some(KeptReason::Raw)]
    );
    assert_eq!(plan[0].taken_local, "2024-05-21T14:30:12");

    let report = library
        .change_taken(&ids, &TakenChange::Shift { seconds: 86_400 + 60 })
        .unwrap();
    assert_eq!(report.changed, 5);
    assert_eq!(report.written, 3);
    let kept: Vec<_> = report
        .kept
        .iter()
        .map(|kept| (kept.file_name.as_str(), kept.reason))
        .collect();
    assert_eq!(
        kept,
        [
            ("IMG_20240525_080000.gif", KeptReason::Format),
            ("DSC04797.NEF", KeptReason::Raw)
        ]
    );
    // Read again from the files, the dates stay.
    test.wait_until_idle();
    let after: Vec<_> = ids.iter().map(|id| library.item_details(*id).unwrap()).collect();
    let shown: Vec<_> = after
        .iter()
        .map(|item| (item.taken_local.as_str(), item.taken_source))
        .collect();
    assert_eq!(
        shown,
        [
            ("2024-05-22T14:31:12", TakenSource::ExifOriginal),
            ("2024-05-23T09:16:00", TakenSource::ExifOriginal),
            ("2024-05-25T10:01:00", TakenSource::QuickTimeCreationDate),
            ("2024-05-26T08:01:00", TakenSource::Shoebox),
            (after[4].taken_local.as_str(), TakenSource::Shoebox),
        ]
    );
    assert_eq!(after[0].taken_offset_minutes, Some(120));
    for (item, was) in after.iter().zip(&before) {
        let change = item.taken_change.as_ref().unwrap();
        assert_eq!(change.before_local, was.taken_local);
        assert_eq!(change.before_source, was.taken_source);
    }
    assert_eq!(after[0].taken_change.as_ref().unwrap().kept, None);
    assert_eq!(after[4].taken_change.as_ref().unwrap().kept, Some(KeptReason::Raw));
    let jpeg = fs::read(photos.join("IMG_1234.jpg")).unwrap();
    assert!(String::from_utf8_lossy(&jpeg).contains("2024:05:22 14:31:12"));
    assert!(String::from_utf8_lossy(&jpeg).contains("Canon"));
    assert_ne!(after[0].stamp, before[0].stamp);
    // No copy is left beside the files.
    let mut left: Vec<_> = fs::read_dir(&photos)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left.len(), 5, "{left:?}");

    let report = library.put_back_taken(&ids).unwrap();
    assert_eq!((report.changed, report.written), (5, 3));
    test.wait_until_idle();
    for (id, was) in ids.iter().zip(&before) {
        let item = library.item_details(*id).unwrap();
        assert_eq!(
            (&item.taken_local, item.taken_source),
            (&was.taken_local, was.taken_source),
            "{}",
            item.file_name
        );
        assert_eq!(item.taken_change, None);
    }
    // The PNG had no EXIF, and has none again.
    let png = fs::read(photos.join("Screenshot_2024-05-22-09-15-00.png")).unwrap();
    assert!(!png.windows(4).any(|window| window == b"eXIf"));
}

#[test]
fn a_date_kept_twice_goes_back_a_step_at_a_time() {
    let test = TestLibrary::new();
    let photos = photos(&test);
    started(&test, &photos);
    let library = &test.library;
    let gif = id_of(library, "IMG_20240525_080000.gif");
    let set = |date: &str, time: Option<&str>| TakenChange::Set {
        date: date.into(),
        time: time.map(str::to_string),
    };
    library.change_taken(&[gif], &set("2020-01-02", None)).unwrap();
    library.change_taken(&[gif], &set("2021-03-04", Some("12:00"))).unwrap();
    let item = library.item_details(gif).unwrap();
    assert_eq!(item.taken_local, "2021-03-04T12:00:00");
    assert_eq!(item.taken_change.unwrap().before_local, "2020-01-02T08:00:00");

    library.put_back_taken(&[gif]).unwrap();
    let item = library.item_details(gif).unwrap();
    assert_eq!(item.taken_local, "2020-01-02T08:00:00");
    assert_eq!(item.taken_source, TakenSource::Shoebox);
    assert_eq!(item.taken_change.unwrap().before_local, "2024-05-25T08:00:00");

    library.put_back_taken(&[gif]).unwrap();
    test.wait_until_idle();
    let item = library.item_details(gif).unwrap();
    assert_eq!(item.taken_local, "2024-05-25T08:00:00");
    assert_eq!(item.taken_source, TakenSource::FileName);
    assert_eq!(item.taken_change, None);
}

#[test]
fn another_program_changing_the_date_ends_put_back() {
    let test = TestLibrary::new();
    let photos = photos(&test);
    started(&test, &photos);
    let library = &test.library;
    let jpeg = id_of(library, "IMG_1234.jpg");
    library
        .change_taken(&[jpeg], &TakenChange::Shift { seconds: 3600 })
        .unwrap();
    test.wait_until_idle();
    assert!(library.item_details(jpeg).unwrap().taken_change.is_some());

    // Another program writes its own date.
    let path = photos.join("IMG_1234.jpg");
    let bytes = fs::read(&path).unwrap();
    let text = b"2024:05:21 15:30:12";
    let at = bytes.windows(text.len()).position(|window| window == text).unwrap();
    let mut changed = bytes.clone();
    changed[at..at + text.len()].copy_from_slice(b"2023:01:01 00:00:00");
    fs::write(&path, changed).unwrap();
    common::set_modified(&path, std::time::SystemTime::now() + std::time::Duration::from_secs(5));
    library.rescan(None).unwrap();
    assert!(common::wait_for(20, || {
        library.item_details(jpeg).unwrap().taken_local == "2023-01-01T00:00:00"
    }));
    test.wait_until_idle();
    assert_eq!(library.item_details(jpeg).unwrap().taken_change, None);
}

#[test]
fn a_day_no_photo_was_taken_on_is_refused() {
    let test = TestLibrary::new();
    let photos = photos(&test);
    started(&test, &photos);
    let library = &test.library;
    let jpeg = id_of(library, "IMG_1234.jpg");
    let far = TakenChange::Set {
        date: "1700-01-01".into(),
        time: None,
    };
    assert!(library.change_taken(&[jpeg], &far).is_err());
    assert_eq!(library.item_details(jpeg).unwrap().taken_local, "2024-05-21T14:30:12");
}
