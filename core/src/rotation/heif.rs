//! The rotation of a HEIF image (HEIC, HEIF, AVIF): its property `irot`, quarter turns counter-clockwise, which every
//! program applies; its EXIF orientation is for information only. An image that has one has it turned in place. One
//! that has none gets one: the property in `ipco` and its association in `ipma`, for the image and for its thumbnail
//! and auxiliary images (transparency, a gain map), and the pictures' places in `iloc` moved by as much as the
//! metadata before them grew. The pictures themselves stay as they are, byte for byte.

use std::ops::Range;

use crate::exif::{Field, ItemPlace, be_u16, be_u32, boxes_in, child, heif_items, heif_places};

/// An item's associations in `ipma`: its properties, numbered from 1.
struct Associations {
    item: usize,
    /// Where their number is, a byte.
    count_at: usize,
    /// Where they end.
    end: usize,
    properties: Vec<usize>,
    /// Whether each takes two bytes rather than one.
    wide: bool,
    /// The `ipma` box they are in.
    holder: Range<usize>,
}

/// Turns the image by quarter turns clockwise; `None`, the bytes as they were, where that cannot be done safely.
pub(super) fn turn(bytes: &mut Vec<u8>, turns: u8) -> Option<()> {
    let top = boxes_in(bytes, 0..bytes.len());
    if child(&top, b"moov").is_some() {
        // An image sequence is turned by its track, which no photo's rotation reaches.
        return None;
    }
    let meta = child(&top, b"meta")?;
    let inner = boxes_in(bytes, meta.start + 4..meta.end);
    let primary = primary_item(bytes, &child(&inner, b"pitm")?)?;
    let iprp = child(&inner, b"iprp")?;
    let parts = boxes_in(bytes, iprp.clone());
    let ipco = child(&parts, b"ipco")?;
    let properties = boxes_in(bytes, ipco.clone());
    let mut associations = Vec::new();
    for (_, ipma) in parts.iter().filter(|(kind, _)| kind == b"ipma") {
        read_associations(bytes, ipma, &mut associations)?;
    }
    let of_primary = associations.iter().find(|each| each.item == primary)?;
    let is = |index: usize, kind: &[u8; 4]| {
        index
            .checked_sub(1)
            .and_then(|at| properties.get(at))
            .is_some_and(|(found, _)| found == kind)
    };
    if let Some(at) = of_primary.properties.iter().position(|index| is(*index, b"irot")) {
        // Mirrored after it was turned, a picture turns the other way.
        let mirrored = of_primary.properties[at + 1..].iter().any(|index| is(*index, b"imir"));
        let by = if mirrored { turns % 4 } else { (4 - turns % 4) % 4 };
        // Its thumbnail and its gain map share the property or have one alike: every one turns.
        for (_, angle) in properties.iter().filter(|(kind, _)| kind == b"irot") {
            let angle = bytes.get_mut(angle.clone())?.first_mut()?;
            *angle = (*angle + by) & 3;
        }
        return Some(());
    }
    if properties.iter().any(|(kind, _)| kind == b"irot") {
        return None;
    }

    let items = heif_items(bytes, &child(&inner, b"iinf")?);
    if items.iter().any(|(_, kind)| kind == b"tmap") {
        // A tone-mapped image over this one, which some programs show in its place.
        return None;
    }
    let mut with_primary = vec![primary];
    if let Some(iref) = child(&inner, b"iref") {
        with_primary.extend(images_of(bytes, &iref, primary)?);
    }
    let targets: Vec<&Associations> = associations
        .iter()
        .filter(|each| with_primary.contains(&each.item))
        .collect();
    let index = u16::try_from(properties.len() + 1).ok()?;
    let property = [0, 0, 0, 9, b'i', b'r', b'o', b't', (4 - turns % 4) % 4];

    // What goes in, and where: each target's association after those it has, so that it applies last, and the property.
    let mut inserts: Vec<(usize, Vec<u8>)> = vec![(ipco.end, property.to_vec())];
    let mut grown = bytes.clone();
    for target in &targets {
        let association = if target.wide {
            (0x8000 | index).to_be_bytes().to_vec()
        } else {
            vec![0x80 | u8::try_from(index).ok().filter(|index| *index < 0x80)?]
        };
        grown[target.count_at] = grown[target.count_at].checked_add(1)?;
        grow(&mut grown, &target.holder, association.len())?;
        inserts.push((target.end, association));
    }
    let by = inserts.iter().map(|(_, insert)| insert.len()).sum();
    grow(&mut grown, &ipco, property.len())?;
    grow(&mut grown, &iprp, by)?;
    grow(&mut grown, &meta, by)?;
    let iloc = child(&inner, b"iloc")?;
    let places = heif_places(bytes, &iloc)?;
    for place in places.iter().filter(|place| place.method == 0 && place.reference == 0) {
        move_place(&mut grown, place, &meta, by as u64)?;
    }
    inserts.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    for (at, insert) in inserts {
        grown.splice(at..at, insert);
    }

    // Read again, every picture is the one it was.
    if pictures(&grown)? != pictures(bytes)? {
        return None;
    }
    *bytes = grown;
    Some(())
}

fn primary_item(bytes: &[u8], pitm: &Range<usize>) -> Option<usize> {
    if bytes.get(pitm.start) == Some(&0) {
        be_u16(bytes, pitm.start + 4)
    } else {
        be_u32(bytes, pitm.start + 4)
    }
}

fn read_associations(bytes: &[u8], ipma: &Range<usize>, into: &mut Vec<Associations>) -> Option<()> {
    let version = *bytes.get(ipma.start)?;
    let wide = be_u32(bytes, ipma.start)? & 1 == 1;
    let count = be_u32(bytes, ipma.start + 4)?;
    let mut at = ipma.start + 8;
    for _ in 0..count {
        let item = if version < 1 {
            at += 2;
            be_u16(bytes, at - 2)?
        } else {
            at += 4;
            be_u32(bytes, at - 4)?
        };
        let count_at = at;
        at += 1;
        let mut properties = Vec::new();
        for _ in 0..*bytes.get(count_at)? {
            if wide {
                properties.push(be_u16(bytes, at)? & 0x7FFF);
                at += 2;
            } else {
                properties.push(usize::from(*bytes.get(at)? & 0x7F));
                at += 1;
            }
        }
        if at > ipma.end {
            return None;
        }
        into.push(Associations {
            item,
            count_at,
            end: at,
            properties,
            wide,
            holder: ipma.clone(),
        });
    }
    Some(())
}

/// The thumbnail and the auxiliary images of an item, by its references in `iref`.
fn images_of(bytes: &[u8], iref: &Range<usize>, item: usize) -> Option<Vec<usize>> {
    let wide = *bytes.get(iref.start)? != 0;
    let size = if wide { 4 } else { 2 };
    let id = |at: usize| if wide { be_u32(bytes, at) } else { be_u16(bytes, at) };
    let mut found = Vec::new();
    for (kind, body) in boxes_in(bytes, iref.start + 4..iref.end) {
        if ![b"thmb", b"auxl"].contains(&&kind) {
            continue;
        }
        let from = id(body.start)?;
        let count = be_u16(bytes, body.start + size)?;
        let first = body.start + size + 2;
        if (0..count).any(|index| id(first + index * size) == Some(item)) {
            found.push(from);
        }
    }
    Some(found)
}

/// Adds to a box's size, by where its body is; `None` for a box with a size of another kind.
fn grow(bytes: &mut [u8], body: &Range<usize>, by: usize) -> Option<()> {
    let at = body.start.checked_sub(8)?;
    let size = be_u32(bytes, at)?;
    if size < body.len() + 8 {
        return None;
    }
    let size = u32::try_from(size + by).ok()?;
    bytes[at..at + 4].copy_from_slice(&size.to_be_bytes());
    Some(())
}

/// Moves an item's data that follows the metadata by as much as the metadata grew.
fn move_place(bytes: &mut [u8], place: &ItemPlace, meta: &Range<usize>, by: u64) -> Option<()> {
    let end = meta.end as u64;
    if place.base.value >= end {
        return set(bytes, &place.base, place.base.value.checked_add(by)?);
    }
    for (offset, _) in &place.extents {
        let start = place.base.value.checked_add(offset.value)?;
        if start >= end {
            set(bytes, offset, offset.value.checked_add(by)?)?;
        } else if start >= meta.start as u64 {
            return None;
        }
    }
    Some(())
}

/// Writes a number as wide as it was; `None` where it no longer fits.
fn set(bytes: &mut [u8], field: &Field, value: u64) -> Option<()> {
    if field.size == 0 || (field.size < 8 && value >> (8 * field.size) != 0) {
        return None;
    }
    let text = value.to_be_bytes();
    bytes
        .get_mut(field.at..field.at + field.size)?
        .copy_from_slice(&text[8 - field.size..]);
    Some(())
}

/// Every item's data in the file, by `iloc`.
fn pictures(bytes: &[u8]) -> Option<Vec<(usize, &[u8])>> {
    let top = boxes_in(bytes, 0..bytes.len());
    let meta = child(&top, b"meta")?;
    let inner = boxes_in(bytes, meta.start + 4..meta.end);
    let mut found = Vec::new();
    for place in heif_places(bytes, &child(&inner, b"iloc")?)? {
        if place.method != 0 || place.reference != 0 {
            continue;
        }
        for (offset, length) in &place.extents {
            let start = usize::try_from(place.base.value.checked_add(offset.value)?).ok()?;
            let end = start.checked_add(usize::try_from(*length).ok()?)?;
            found.push((place.item, bytes.get(start..end)?));
        }
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bmff;

    fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out
    }

    /// A HEIC of a picture of 40 × 30 (item 1, in two parts), its thumbnail (item 2) and another picture (item 3), the
    /// properties given following the size, each of the first two items associated with those of `associated`.
    fn heic(properties: &[Vec<u8>], associated: &[u8]) -> Vec<u8> {
        let ispe = bx(b"ispe", b"\0\0\0\0\0\0\0\x28\0\0\0\x1E");
        let ipco = bx(b"ipco", &[ispe, properties.concat()].concat());
        let mut ipma = b"\0\0\0\0\0\0\0\x03".to_vec();
        for item in 1..=3u8 {
            let own = if item < 3 { associated } else { &[] };
            ipma.extend_from_slice(&[0, item, 1 + own.len() as u8, 0x01]);
            ipma.extend_from_slice(own);
        }
        let iprp = bx(b"iprp", &[ipco, bx(b"ipma", &ipma)].concat());
        let infe =
            |item: u8, kind: &[u8; 4]| bx(b"infe", &[b"\x02\0\0\0\0", &[item][..], b"\0\0", kind, b"\0"].concat());
        let iinf = bx(
            b"iinf",
            &[
                &b"\0\0\0\0\0\x03"[..],
                &infe(1, b"hvc1"),
                &infe(2, b"hvc1"),
                &infe(3, b"hvc1"),
            ]
            .concat(),
        );
        let iref = bx(
            b"iref",
            &[&b"\0\0\0\0"[..], &bx(b"thmb", b"\0\x02\0\x01\0\x01")].concat(),
        );
        let ftyp = bx(b"ftyp", b"heic\0\0\0\0mif1heic");
        let build = |data: u32| {
            let mut iloc = b"\x01\0\0\0\x44\x40\0\x03".to_vec();
            // Item 1 in two parts from no base, item 2 from a base, item 3 in `idat`.
            iloc.extend_from_slice(b"\0\x01\0\0\0\0\0\0\0\0\0\x02");
            for (offset, length) in [(data, 4u32), (data + 4, 4)] {
                iloc.extend_from_slice(&offset.to_be_bytes());
                iloc.extend_from_slice(&length.to_be_bytes());
            }
            iloc.extend_from_slice(b"\0\x02\0\0\0\0");
            iloc.extend_from_slice(&(data + 8).to_be_bytes());
            iloc.extend_from_slice(b"\0\x01\0\0\0\0\0\0\0\x05");
            iloc.extend_from_slice(b"\0\x03\0\x01\0\0\0\0\0\0\0\x01\0\0\0\0\0\0\0\x02");
            let meta = [
                b"\0\0\0\0".to_vec(),
                bx(b"pitm", b"\0\0\0\0\0\x01"),
                bx(b"iloc", &iloc),
                iinf.clone(),
                iref.clone(),
                iprp.clone(),
                bx(b"idat", b"xy"),
            ];
            [ftyp.clone(), bx(b"meta", &meta.concat())].concat()
        };
        let head = build(0);
        let data = head.len() as u32 + 8;
        [build(data), bx(b"mdat", b"PICTURE!thumb")].concat()
    }

    fn size(bytes: &[u8]) -> Option<(u32, u32)> {
        bmff::read_heif_size(&mut std::io::Cursor::new(bytes)).unwrap()
    }

    /// The angle of the first `irot`, quarters counter-clockwise.
    fn angle(bytes: &[u8]) -> u8 {
        let at = bytes.windows(4).position(|window| window == b"irot").unwrap();
        bytes[at + 4]
    }

    #[test]
    fn turns_the_property_it_has_in_place() {
        let mut bytes = heic(&[bx(b"irot", &[3])], &[0x82]);
        let before = bytes.clone();
        assert_eq!(size(&bytes), Some((30, 40)));
        turn(&mut bytes, 1).unwrap();
        assert_eq!((angle(&bytes), size(&bytes)), (2, Some((40, 30))));
        turn(&mut bytes, 3).unwrap();
        assert_eq!(bytes, before);
        // Mirrored after it is turned, the other way round.
        let mut bytes = heic(&[bx(b"irot", &[3]), bx(b"imir", &[0])], &[0x82, 0x83]);
        turn(&mut bytes, 1).unwrap();
        assert_eq!(angle(&bytes), 0);
    }

    #[test]
    fn an_image_without_the_property_gets_it_with_its_thumbnail() {
        let before = heic(&[], &[]);
        let mut bytes = before.clone();
        assert_eq!(size(&bytes), Some((40, 30)));
        turn(&mut bytes, 1).unwrap();
        // The property, and an association each for the picture and its thumbnail, not for the other picture.
        assert_eq!(bytes.len(), before.len() + 9 + 2);
        assert_eq!((angle(&bytes), size(&bytes)), (3, Some((30, 40))));
        assert_eq!(
            pictures(&bytes).unwrap(),
            [(1, &b"PICT"[..]), (1, b"URE!"), (2, b"thumb")]
        );
        turn(&mut bytes, 1).unwrap();
        assert_eq!((angle(&bytes), size(&bytes)), (2, Some((40, 30))));
    }

    #[test]
    fn leaves_what_it_cannot_turn_as_it_is() {
        // An image sequence, and one shown through a tone map.
        let sequence = [heic(&[bx(b"irot", &[0])], &[0x82]), bx(b"moov", b"")].concat();
        let mut tone_mapped = heic(&[], &[]);
        let at = tone_mapped.windows(4).rposition(|window| window == b"hvc1").unwrap();
        tone_mapped[at..at + 4].copy_from_slice(b"tmap");
        for before in [sequence, tone_mapped] {
            let mut bytes = before.clone();
            assert_eq!(turn(&mut bytes, 1), None);
            assert_eq!(bytes, before);
        }
    }
}
