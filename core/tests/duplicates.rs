//! Duplicates: files the same byte for byte, any file of the library, and photos that look alike to the image
//! embedder; resolved as Immich resolves them, and kept both of.

mod common;

use std::fs;
use std::path::Path;

use common::{TestLibrary, id_of};
use image::{Rgb, RgbImage};
use shoebox_core::{
    AlbumRef, DuplicateGroup, DuplicateResolution, ItemKind, Library, SettingsPatch, SimilarDuplicates,
};

/// A picture drawn from a seed: soft shapes of colour on a gradient, as a photo has them.
fn scene(seed: u32, width: u32, height: u32) -> RgbImage {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    let shapes: Vec<(f32, f32, f32, [u8; 3])> = (0..12)
        .map(|_| {
            (
                (next() % 1000) as f32 / 1000.0,
                (next() % 1000) as f32 / 1000.0,
                0.05 + (next() % 300) as f32 / 1000.0,
                [(next() % 256) as u8, (next() % 256) as u8, (next() % 256) as u8],
            )
        })
        .collect();
    RgbImage::from_fn(width, height, |x, y| {
        let (u, v) = (x as f32 / width as f32, y as f32 / height as f32);
        let mut colour = [(u * 200.0) as u8, (v * 200.0) as u8, 120];
        for &(cx, cy, radius, shape) in &shapes {
            if (u - cx).powi(2) + (v - cy).powi(2) < radius * radius {
                colour = shape;
            }
        }
        Rgb(colour)
    })
}

fn save_jpeg(path: &Path, image: &RgbImage, quality: u8) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(image)
        .unwrap();
    fs::write(path, bytes).unwrap();
}

fn names(group: &DuplicateGroup) -> Vec<String> {
    let mut names: Vec<String> = group.members.iter().map(|member| member.name.clone()).collect();
    names.sort();
    names
}

fn groups(library: &Library) -> Vec<(bool, Vec<String>)> {
    let mut found: Vec<(bool, Vec<String>)> = library
        .duplicates()
        .unwrap()
        .groups
        .iter()
        .map(|group| (group.identical, names(group)))
        .collect();
    found.sort();
    found
}

fn similar(library: &Library, setting: SimilarDuplicates) {
    library
        .update_settings(SettingsPatch {
            similar_duplicates: Some(setting),
            ..SettingsPatch::default()
        })
        .unwrap();
}

#[test]
fn finds_files_the_same_byte_for_byte_and_photos_that_look_alike() {
    let test = TestLibrary::new();
    let photos = test.folder("Photos");
    let original = scene(1, 720, 480);
    save_jpeg(&photos.join("2026/IMG_0001.jpg"), &original, 92);
    fs::create_dir_all(photos.join("Backup")).unwrap();
    fs::copy(photos.join("2026/IMG_0001.jpg"), photos.join("Backup/IMG_0001.jpg")).unwrap();
    // The same photo as a messenger sends it: smaller, saved again.
    let smaller = image::imageops::resize(&original, 360, 240, image::imageops::FilterType::Lanczos3);
    save_jpeg(&photos.join("WhatsApp/IMG-20260101-WA0001.jpg"), &smaller, 60);
    // Another photo, and another file of the same size as a copy that differs in a byte.
    save_jpeg(&photos.join("2026/IMG_0002.jpg"), &scene(2, 720, 480), 92);
    let pdf: Vec<u8> = (0..40_000u32).map(|index| (index % 253) as u8).collect();
    fs::write(photos.join("Boarding pass.pdf"), &pdf).unwrap();
    fs::write(photos.join("Backup/Boarding pass.pdf"), &pdf).unwrap();
    let mut changed = pdf.clone();
    changed[39_999] ^= 1;
    fs::write(photos.join("Backup/Boarding pass (2).pdf"), &changed).unwrap();
    fs::write(photos.join("notes.txt"), b"alone").unwrap();

    test.library.add_library_folders(std::slice::from_ref(&photos)).unwrap();
    test.library.start();
    test.wait_until_idle();

    let list = test.library.duplicates().unwrap();
    assert_eq!(list.pending, 0);
    assert_eq!(
        groups(&test.library),
        vec![
            (
                false,
                vec![
                    "IMG-20260101-WA0001.jpg".into(),
                    "IMG_0001.jpg".into(),
                    "IMG_0001.jpg".into()
                ]
            ),
            (true, vec!["Boarding pass.pdf".into(), "Boarding pass.pdf".into()]),
        ]
    );
    let photo_group = list.groups.iter().find(|group| !group.identical).unwrap();
    assert!(
        photo_group
            .members
            .iter()
            .all(|member| member.item_kind == Some(ItemKind::Photo))
    );
    // The full-size one is suggested, the one found first of the two.
    let kept = photo_group
        .members
        .iter()
        .find(|member| member.key == photo_group.keep)
        .unwrap();
    assert_eq!(kept.width, Some(720));
    let files = list.groups.iter().find(|group| group.identical).unwrap();
    assert!(
        files
            .members
            .iter()
            .all(|member| member.key < 0 && member.item_kind.is_none())
    );

    // Only what is the same byte for byte, with the setting off.
    similar(&test.library, SimilarDuplicates::Off);
    assert_eq!(
        groups(&test.library),
        vec![
            (true, vec!["Boarding pass.pdf".into(), "Boarding pass.pdf".into()]),
            (true, vec!["IMG_0001.jpg".into(), "IMG_0001.jpg".into()]),
        ]
    );
}

#[test]
fn resolving_keeps_one_in_the_others_albums_and_keeping_all_hides_the_group() {
    let test = TestLibrary::new();
    let photos = test.folder("Photos");
    save_jpeg(&photos.join("a/IMG_0001.jpg"), &scene(3, 480, 320), 90);
    fs::create_dir_all(photos.join("b")).unwrap();
    fs::copy(photos.join("a/IMG_0001.jpg"), photos.join("b/IMG_0001.jpg")).unwrap();
    fs::write(photos.join("a/report.docx"), b"the same report").unwrap();
    fs::write(photos.join("b/report.docx"), b"the same report").unwrap();
    test.library.add_library_folders(std::slice::from_ref(&photos)).unwrap();
    test.library.start();
    test.wait_until_idle();
    let list = test.library.duplicates().unwrap();
    assert_eq!(list.groups.len(), 2);

    // The copy in b is in an album; a's is kept, b's goes, and a's joins the album.
    let photo = list
        .groups
        .iter()
        .find(|group| group.members[0].file_kind.is_none())
        .unwrap();
    let keep = photo.keep;
    let other = photo
        .members
        .iter()
        .map(|member| member.key)
        .find(|key| *key != keep)
        .unwrap();
    let album = test.library.create_album("Trip", &[other]).unwrap();
    let AlbumRef::Own { id: album_id } = album.album else {
        panic!("an album of one's own");
    };
    let outcome = test
        .library
        .resolve_duplicates(&[DuplicateResolution {
            keep: vec![keep],
            recycle: vec![other],
        }])
        .unwrap();
    assert_eq!((outcome.groups, outcome.recycled, outcome.failed), (1, 1, 0));
    let remaining: Vec<i64> = test
        .library
        .duplicates()
        .unwrap()
        .groups
        .iter()
        .map(|group| group.key)
        .collect();
    assert_eq!(remaining.len(), 1);
    let details = test.library.item_details(keep).unwrap();
    assert!(
        details
            .albums
            .iter()
            .any(|link| link.album == AlbumRef::Own { id: album_id })
    );
    assert_eq!(id_of(&test.library, "IMG_0001.jpg"), keep);

    // Both reports kept: the group is not shown again.
    let reports = test.library.duplicates().unwrap().groups.remove(0);
    test.library
        .keep_duplicates(&[reports.members.iter().map(|member| member.key).collect()])
        .unwrap();
    assert!(test.library.duplicates().unwrap().groups.is_empty());
    assert!(
        test.library
            .resolve_duplicates(&[DuplicateResolution {
                keep: vec![1],
                recycle: vec![1],
            }])
            .is_err()
    );
}
