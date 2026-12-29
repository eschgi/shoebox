//! Rotating photos through the library (`docs/architecture.md`, *Rotating photos*): written into the files that take
//! it, kept in Shoebox for the others, and shown turned by the timeline, the details and the thumbnails.

mod common;

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use common::{Exif, TestLibrary, Video, id_of, write_heic, write_jpeg, write_png, write_video};
use shoebox_core::{Library, TakenChange, TakenSource, ThumbnailSize, TimelineQuery};

/// Two years ago, so that a file written today is told from one that kept its modified time.
fn long_ago() -> SystemTime {
    SystemTime::now() - Duration::from_secs(2 * 365 * 86_400)
}

fn started(test: &TestLibrary, photos: &Path) {
    test.library.start();
    test.library.add_library_folders(&[photos.to_path_buf()]).unwrap();
    test.wait_until_idle();
}

fn size(library: &Library, id: i64) -> (Option<u32>, Option<u32>) {
    let details = library.item_details(id).unwrap();
    (details.width, details.height)
}

fn aspect(library: &Library, id: i64) -> u32 {
    let timeline = library.timeline(&TimelineQuery::default()).unwrap();
    let mut items = timeline.groups.iter().flat_map(|group| &group.items);
    items.find(|entry| entry.0 == id).unwrap().1
}

/// The colours of a thumbnail's top corners, of a picture `common::quarters` drew.
fn top_corners(library: &Library, id: i64) -> [[u8; 3]; 2] {
    let thumbnail = library.thumbnail(id, ThumbnailSize::Grid).unwrap().unwrap();
    let image = image::load_from_memory(&thumbnail.bytes).unwrap().to_rgb8();
    let inside = image.width() / 8;
    [
        image.get_pixel(inside, inside).0,
        image.get_pixel(image.width() - 1 - inside, inside).0,
    ]
}

fn is_like(colour: [u8; 3], other: [u8; 3]) -> bool {
    colour.iter().zip(other).all(|(a, b)| a.abs_diff(b) < 40)
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_rotation_goes_into_the_file_and_stays() {
    let mut test = TestLibrary::new();
    let photos = test.folder("Photos");
    write_jpeg(
        &photos.join("IMG_1.jpg"),
        400,
        300,
        Some(&Exif {
            make: Some("Canon"),
            orientation: Some(1),
            date_time_original: Some("2024:05:21 14:30:12"),
            ..Exif::default()
        }),
    );
    write_heic(&photos.join("IMG_2.heic"), 400, 300, 0);
    write_video(
        &photos.join("IMG_3.mp4"),
        &Video {
            brand: b"isom",
            movie_header_unix: Some(1_716_537_600),
            duration_ms: 1_000,
            width: 640,
            height: 480,
            turned: false,
            keys: &[],
        },
    );
    started(&test, &photos);
    let ids: Vec<i64> = ["IMG_1.jpg", "IMG_2.heic", "IMG_3.mp4"]
        .iter()
        .map(|name| id_of(&test.library, name))
        .collect();
    let before = test.library.item_details(ids[0]).unwrap();
    let upright = top_corners(&test.library, ids[0]);

    // The video among them is left as it is.
    let report = test.library.rotate(&ids, 1).unwrap();
    assert_eq!((report.rotated, report.kept, report.missing), (2, 0, 0));
    // At once, and the same once the indexer has read the files again.
    for _ in 0..2 {
        assert_eq!(size(&test.library, ids[0]), (Some(300), Some(400)));
        assert_eq!(aspect(&test.library, ids[0]), 750);
        assert_eq!(size(&test.library, ids[1]), (Some(300), Some(400)));
        assert_eq!(size(&test.library, ids[2]), (Some(640), Some(480)));
        test.wait_until_idle();
    }
    let after = test.library.item_details(ids[0]).unwrap();
    assert_ne!(after.stamp, before.stamp);
    assert!(after.viewable && !after.rotation_kept);
    assert_eq!(after.taken_local, "2024-05-21T14:30:12");
    assert_eq!(after.camera, before.camera);
    // Clockwise: what was at the top left is at the top right.
    assert!(is_like(top_corners(&test.library, ids[0])[1], upright[0]));
    assert_eq!(names_in(&photos), ["IMG_1.jpg", "IMG_2.heic", "IMG_3.mp4"]);

    // A new library reads it from the files alone.
    let other = TestLibrary::new();
    started(&other, &photos);
    assert_eq!(
        size(&other.library, id_of(&other.library, "IMG_1.jpg")),
        (Some(300), Some(400))
    );

    // Back again the other way, and after the next start.
    test.library.rotate(&ids[..1], -1).unwrap();
    test.reopen();
    test.library.start();
    test.wait_until_idle();
    assert_eq!(size(&test.library, ids[0]), (Some(400), Some(300)));
    assert!(is_like(top_corners(&test.library, ids[0])[0], upright[0]));
}

#[test]
fn a_file_that_cannot_take_it_is_left_alone_and_shoebox_keeps_the_rotation() {
    let mut test = TestLibrary::new();
    let photos = test.folder("Photos");
    common::quarters(400, 300).save(photos.join("scan.bmp")).unwrap();
    common::write_tiff(&photos.join("DSC04797.NEF"), 16, 16);
    write_jpeg(&photos.join("locked.jpg"), 400, 300, None);
    let locked = photos.join("locked.jpg");
    let mut permissions = fs::metadata(&locked).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&locked, permissions.clone()).unwrap();
    let names = ["scan.bmp", "DSC04797.NEF", "locked.jpg"];
    let files = || names.map(|name| fs::read(photos.join(name)).unwrap());
    let before = files();
    started(&test, &photos);
    let ids = names.map(|name| id_of(&test.library, name));
    let upright = top_corners(&test.library, ids[0]);
    let lower_right = common::quarters(400, 300).get_pixel(399, 299).0;
    assert!(test.library.item_details(ids[0]).unwrap().viewable);

    let report = test.library.rotate(&ids, 1).unwrap();
    assert_eq!((report.rotated, report.kept), (3, 3));
    assert!(files() == before);
    // Kept over the next start, and when the files are read again.
    test.wait_until_idle();
    test.reopen();
    test.library.start();
    common::set_modified(&photos.join("scan.bmp"), long_ago());
    test.library.rescan(None).unwrap();
    test.wait_until_idle();
    let library = &test.library;
    for id in [ids[0], ids[2]] {
        let details = library.item_details(id).unwrap();
        assert_eq!((details.width, details.height), (Some(300), Some(400)));
        assert_eq!(aspect(library, id), 750);
        // The preview, turned, stands in for the original.
        assert!(details.rotation_kept && !details.viewable);
        assert!(is_like(top_corners(library, id)[1], upright[0]));
    }

    // Once its file can be written, the whole rotation goes into it.
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&locked, permissions).unwrap();
    let report = library.rotate(&ids[2..], 1).unwrap();
    assert_eq!((report.rotated, report.kept), (1, 0));
    test.wait_until_idle();
    let details = library.item_details(ids[2]).unwrap();
    assert_eq!((details.width, details.height), (Some(400), Some(300)));
    assert!(details.viewable && !details.rotation_kept);
    assert!(is_like(top_corners(library, ids[2])[0], lower_right));

    // Turned back, nothing is kept.
    let report = library.rotate(&ids[..1], -1).unwrap();
    assert_eq!((report.rotated, report.kept), (1, 0));
    let details = library.item_details(ids[0]).unwrap();
    assert_eq!((details.width, details.height), (Some(400), Some(300)));
    assert!(details.viewable && !details.rotation_kept);
}

#[test]
fn a_photo_the_webview_would_not_turn_is_shown_by_its_preview() {
    let test = TestLibrary::new();
    let photos = test.folder("Photos");
    // Chromium, WebView2's, reads no rotation from a WebP, and WebKit none from a PNG.
    let turned_by_webview = [("sticker.webp", false), ("screenshot.png", cfg!(windows))];
    for (name, _) in turned_by_webview {
        common::quarters(400, 300).save(photos.join(name)).unwrap();
    }
    started(&test, &photos);
    let library = &test.library;
    for (name, viewable) in turned_by_webview {
        let id = id_of(library, name);
        let upright = top_corners(library, id);
        let report = library.rotate(&[id], 1).unwrap();
        assert_eq!((report.rotated, report.kept), (1, 0), "{name}");
        let details = library.item_details(id).unwrap();
        assert_eq!((details.viewable, details.rotation_kept), (viewable, false), "{name}");
        assert!(is_like(top_corners(library, id)[1], upright[0]), "{name}");
        library.rotate(&[id], -1).unwrap();
        assert!(library.item_details(id).unwrap().viewable, "{name}");
    }
}

#[test]
fn a_photo_turned_today_stays_on_its_day() {
    let test = TestLibrary::new();
    let photos = test.folder("Photos");
    // Neither its metadata nor its name tells its date; the other's metadata does.
    write_png(&photos.join("holiday.png"), 32, 16);
    write_jpeg(
        &photos.join("camera.jpg"),
        64,
        48,
        Some(&Exif {
            date_time_original: Some("2024:05:21 14:30:12"),
            ..Exif::default()
        }),
    );
    for name in ["holiday.png", "camera.jpg"] {
        common::set_modified(&photos.join(name), long_ago());
    }
    started(&test, &photos);
    let library = &test.library;
    let (png, jpeg) = (id_of(library, "holiday.png"), id_of(library, "camera.jpg"));
    let before = [png, jpeg].map(|id| library.item_details(id).unwrap());
    assert_eq!(before[0].taken_source, TakenSource::FileModified);

    library.rotate(&[png, jpeg], 1).unwrap();
    test.wait_until_idle();
    let after = [png, jpeg].map(|id| library.item_details(id).unwrap());
    assert_eq!(after[0].width, Some(16));
    for (now, then) in after.iter().zip(&before) {
        assert_eq!(
            (&now.taken_local, now.taken_source),
            (&then.taken_local, then.taken_source)
        );
    }
    // The file whose date does not rest on it says that it changed today.
    assert_eq!(after[0].modified_at[..16], before[0].modified_at[..16]);
    assert_ne!(after[1].modified_at[..10], before[1].modified_at[..10]);
}

#[test]
fn a_date_changed_and_put_back_leaves_the_rotation() {
    let test = TestLibrary::new();
    let photos = test.folder("Photos");
    write_jpeg(&photos.join("holiday.jpg"), 64, 48, None);
    started(&test, &photos);
    let library = &test.library;
    let id = id_of(library, "holiday.jpg");
    library.rotate(&[id], 1).unwrap();
    let report = library
        .change_taken(&[id], &TakenChange::Shift { seconds: -86_400 })
        .unwrap();
    assert_eq!((report.written, report.kept.len()), (1, 0));
    test.wait_until_idle();
    assert_eq!(size(library, id), (Some(48), Some(64)));
    let taken = library.item_details(id).unwrap().taken_local;
    library.rotate(&[id], 1).unwrap();
    test.wait_until_idle();
    assert_eq!(library.item_details(id).unwrap().taken_local, taken);
    library.rotate(&[id], 1).unwrap();
    assert_eq!(library.put_back_taken(&[id]).unwrap().written, 1);
    test.wait_until_idle();
    assert_eq!(size(library, id), (Some(48), Some(64)));
}

#[test]
fn a_file_that_is_gone_is_told() {
    let test = TestLibrary::new();
    let photos = test.folder("Photos");
    write_jpeg(&photos.join("a.jpg"), 64, 48, None);
    write_jpeg(&photos.join("b.jpg"), 64, 48, None);
    started(&test, &photos);
    let library = &test.library;
    let (a, b) = (id_of(library, "a.jpg"), id_of(library, "b.jpg"));
    fs::remove_file(photos.join("a.jpg")).unwrap();
    let report = library.rotate(&[a, b, 99_999], 1).unwrap();
    assert_eq!((report.rotated, report.kept, report.missing), (1, 0, 2));
    assert_eq!(library.rotate(&[b], 4).unwrap().rotated, 0);
}
