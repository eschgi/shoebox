//! Where a photo's EXIF is, and how it goes in: the APP1 segment of a JPEG, the `eXIf` chunk of a PNG, the `EXIF`
//! chunk of a WebP, a TIFF itself, and the `Exif` item of a HEIF image (HEIC, HEIF, AVIF). The date taken
//! (`taken/write.rs`) and the rotation (`rotation/`) write through it; reading a photo's metadata is `metadata.rs`,
//! through `nom-exif`.

use std::ops::Range;

/// Where a photo's EXIF is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    /// Its TIFF data.
    pub tiff: Range<usize>,
    /// The APP1 segment or the chunk that holds it, whole.
    pub holder: Range<usize>,
    /// A PNG chunk's start, whose sum follows its data.
    png_chunk: Option<usize>,
}

#[derive(Debug, Default)]
pub(crate) struct Photo {
    pub blocks: Vec<Block>,
    /// Where an EXIF block goes in a JPEG or PNG that has none.
    pub insert_at: Option<usize>,
}

/// Where the photo's EXIF is; `None` for a format that has none.
pub(crate) fn find(bytes: &[u8], format: &str) -> Option<Photo> {
    Some(match format {
        "JPEG" => jpeg(bytes),
        "PNG" => png(bytes),
        "WebP" => webp(bytes),
        "TIFF" => Photo {
            blocks: vec![Block {
                tiff: 0..bytes.len(),
                holder: 0..bytes.len(),
                png_chunk: None,
            }],
            insert_at: None,
        },
        "HEIC" | "HEIF" | "AVIF" => Photo {
            blocks: heif(bytes).into_iter().collect(),
            insert_at: None,
        },
        _ => return None,
    })
}

/// Puts TIFF data in the place of the photo's first EXIF block, or in as its EXIF where it has none; the bytes stay as
/// they were, and `None` comes back, where it does not fit or the format takes none.
pub(crate) fn put(bytes: &mut Vec<u8>, format: &str, photo: &Photo, tiff: &[u8]) -> Option<()> {
    let block = photo.blocks.first();
    match format {
        "JPEG" => {
            let segment = jpeg_segment(tiff)?;
            let at = match block {
                Some(block) => block.holder.clone(),
                None => photo.insert_at.map(|at| at..at)?,
            };
            bytes.splice(at, segment);
        }
        "PNG" => {
            // Before the picture, wherever it was: Chromium passes over an `eXIf` chunk that follows it.
            let at = photo.insert_at?;
            if let Some(block) = block {
                bytes.drain(block.holder.clone());
            }
            bytes.splice(at..at, png_chunk(b"eXIf", tiff));
        }
        "WebP" => put_in_webp(bytes, block, tiff)?,
        "TIFF" => *bytes = tiff.to_vec(),
        _ => return None,
    }
    Some(())
}

pub(crate) fn be_u16(bytes: &[u8], at: usize) -> Option<usize> {
    let pair = bytes.get(at..at + 2)?;
    Some(usize::from(u16::from_be_bytes([pair[0], pair[1]])))
}

pub(crate) fn be_u32(bytes: &[u8], at: usize) -> Option<usize> {
    let four = bytes.get(at..at + 4)?;
    usize::try_from(u32::from_be_bytes([four[0], four[1], four[2], four[3]])).ok()
}

pub(crate) fn be_uint(bytes: &[u8], at: usize, size: usize) -> Option<u64> {
    let field = bytes.get(at..at + size)?;
    Some(field.iter().fold(0u64, |value, byte| (value << 8) | u64::from(*byte)))
}

/// A JPEG's segments up to its picture: the APP1 segments of EXIF, and the place for one after the start or after
/// the JFIF segment that comes first.
fn jpeg(bytes: &[u8]) -> Photo {
    let mut photo = Photo::default();
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return photo;
    }
    photo.insert_at = Some(2);
    let mut at = 2;
    let mut first = true;
    while bytes.get(at) == Some(&0xFF) {
        let mut marker_at = at + 1;
        while bytes.get(marker_at) == Some(&0xFF) {
            marker_at += 1;
        }
        let Some(&marker) = bytes.get(marker_at) else {
            break;
        };
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            at = marker_at + 1;
            continue;
        }
        let Some(length) = be_u16(bytes, marker_at + 1).filter(|length| *length >= 2) else {
            break;
        };
        let data = marker_at + 3..marker_at + 1 + length;
        if data.end > bytes.len() {
            break;
        }
        if marker == 0xE1 && bytes[data.clone()].starts_with(b"Exif\0\0") {
            photo.blocks.push(Block {
                tiff: data.start + 6..data.end,
                holder: at..data.end,
                png_chunk: None,
            });
        }
        if first && marker == 0xE0 {
            photo.insert_at = Some(data.end);
        }
        first = false;
        at = data.end;
    }
    photo
}

/// A PNG's `eXIf` chunk, and the place for one after `IHDR`.
fn png(bytes: &[u8]) -> Photo {
    let mut photo = Photo::default();
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return photo;
    }
    let mut at = 8;
    while let Some(length) = be_u32(bytes, at) {
        let kind = &bytes.get(at + 4..at + 8).unwrap_or_default();
        let data = at + 8..at + 8 + length;
        let end = data.end + 4;
        if end > bytes.len() {
            break;
        }
        match *kind {
            b"IHDR" => photo.insert_at = Some(end),
            b"eXIf" => {
                let prefix = if bytes[data.clone()].starts_with(b"Exif\0\0") {
                    6
                } else {
                    0
                };
                photo.blocks.push(Block {
                    tiff: data.start + prefix..data.end,
                    holder: at..end,
                    png_chunk: Some(at),
                });
            }
            b"IEND" => break,
            _ => {}
        }
        at = end;
    }
    photo
}

/// A WebP's `EXIF` chunk.
fn webp(bytes: &[u8]) -> Photo {
    let mut photo = Photo::default();
    let mut at = 12;
    while let Some(four) = bytes.get(at + 4..at + 8) {
        let length = u32::from_le_bytes([four[0], four[1], four[2], four[3]]) as usize;
        let data = at + 8..at + 8 + length;
        if data.end > bytes.len() {
            break;
        }
        if &bytes[at..at + 4] == b"EXIF" {
            let prefix = if bytes[data.clone()].starts_with(b"Exif\0\0") {
                6
            } else {
                0
            };
            photo.blocks.push(Block {
                tiff: data.start + prefix..data.end,
                holder: at..data.end + (length & 1),
                png_chunk: None,
            });
        }
        at = data.end + (length & 1);
    }
    photo
}

/// The boxes in a range of the bytes: their kinds and where their bodies are.
pub(crate) fn boxes_in(bytes: &[u8], range: Range<usize>) -> Vec<([u8; 4], Range<usize>)> {
    let mut found = Vec::new();
    let mut at = range.start;
    while at + 8 <= range.end && found.len() < 4096 {
        let Some(mut size) = be_u32(bytes, at) else {
            break;
        };
        let kind = [bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]];
        let mut header = 8;
        if size == 1 {
            let Some(large) = be_uint(bytes, at + 8, 8).and_then(|large| usize::try_from(large).ok()) else {
                break;
            };
            size = large;
            header = 16;
        } else if size == 0 {
            size = range.end - at;
        }
        if size < header || at + size > range.end {
            break;
        }
        found.push((kind, at + header..at + size));
        at += size;
    }
    found
}

pub(crate) fn child(boxes: &[([u8; 4], Range<usize>)], kind: &[u8; 4]) -> Option<Range<usize>> {
    boxes
        .iter()
        .find(|(found, _)| found == kind)
        .map(|(_, body)| body.clone())
}

/// A HEIF image's items: each one's id and kind (`hvc1`, `grid`, `Exif`), from the body of `iinf`.
pub(crate) fn heif_items(bytes: &[u8], iinf: &Range<usize>) -> Vec<(usize, [u8; 4])> {
    let entries_at = if bytes.get(iinf.start) == Some(&0) { 6 } else { 8 };
    boxes_in(bytes, iinf.start + entries_at..iinf.end)
        .into_iter()
        .filter(|(kind, _)| kind == b"infe")
        .filter_map(|(_, infe)| {
            let version = *bytes.get(infe.start)?;
            let (id, kind_at) = match version {
                2 => (be_u16(bytes, infe.start + 4)?, infe.start + 8),
                3 => (be_u32(bytes, infe.start + 4)?, infe.start + 10),
                _ => return None,
            };
            Some((id, bytes.get(kind_at..kind_at + 4)?.try_into().ok()?))
        })
        .collect()
}

/// A number in the file: where it is, how many bytes wide (none at all where it is left out), and what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Field {
    pub at: usize,
    pub size: usize,
    pub value: u64,
}

/// Where a HEIF item's data is, as `iloc` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemPlace {
    pub item: usize,
    /// 0: in the file; 1: in `idat`; 2: in another item.
    pub method: usize,
    /// 0: in this file.
    pub reference: usize,
    pub base: Field,
    /// Each extent's offset from the base, and its length.
    pub extents: Vec<(Field, u64)>,
}

/// The places of a HEIF image's items, from the body of `iloc`.
pub(crate) fn heif_places(bytes: &[u8], iloc: &Range<usize>) -> Option<Vec<ItemPlace>> {
    let version = *bytes.get(iloc.start)?;
    let sizes = *bytes.get(iloc.start + 4)?;
    let (offset_size, length_size) = (usize::from(sizes >> 4), usize::from(sizes & 15));
    let sizes = *bytes.get(iloc.start + 5)?;
    let base_size = usize::from(sizes >> 4);
    let index_size = if version == 1 || version == 2 {
        usize::from(sizes & 15)
    } else {
        0
    };
    let (count, mut at) = if version < 2 {
        (be_u16(bytes, iloc.start + 6)?, iloc.start + 8)
    } else {
        (be_u32(bytes, iloc.start + 6)?, iloc.start + 10)
    };
    let mut places = Vec::new();
    for _ in 0..count {
        if at >= iloc.end {
            return None;
        }
        let item = if version < 2 {
            at += 2;
            be_u16(bytes, at - 2)?
        } else {
            at += 4;
            be_u32(bytes, at - 4)?
        };
        let method = if version == 1 || version == 2 {
            at += 2;
            be_u16(bytes, at - 2)? & 15
        } else {
            0
        };
        let reference = be_u16(bytes, at)?;
        let base = Field {
            at: at + 2,
            size: base_size,
            value: be_uint(bytes, at + 2, base_size)?,
        };
        let count = be_u16(bytes, at + 2 + base_size)?;
        at += 4 + base_size;
        let mut extents = Vec::new();
        for _ in 0..count {
            let offset_at = at + index_size;
            let offset = Field {
                at: offset_at,
                size: offset_size,
                value: be_uint(bytes, offset_at, offset_size)?,
            };
            extents.push((offset, be_uint(bytes, offset_at + offset_size, length_size)?));
            at = offset_at + offset_size + length_size;
        }
        places.push(ItemPlace {
            item,
            method,
            reference,
            base,
            extents,
        });
    }
    Some(places)
}

/// A HEIF image's `Exif` item: its `infe` in `iinf`, its place in `iloc`, in the file or in `idat`. Its data starts
/// with the length of what comes before the TIFF data (`Exif\0\0`, as a rule).
fn heif(bytes: &[u8]) -> Option<Block> {
    let top = boxes_in(bytes, 0..bytes.len());
    let meta = child(&top, b"meta")?;
    let inner = boxes_in(bytes, meta.start + 4..meta.end);
    let (id, _) = heif_items(bytes, &child(&inner, b"iinf")?)
        .into_iter()
        .find(|(_, kind)| kind == b"Exif")?;
    let place = heif_places(bytes, &child(&inner, b"iloc")?)?
        .into_iter()
        .find(|place| place.item == id && place.reference == 0)?;
    let [(offset, length)] = place.extents.as_slice() else {
        return None;
    };
    let start = match place.method {
        0 => 0,
        1 => child(&inner, b"idat")?.start as u64,
        _ => return None,
    };
    let start = start.checked_add(place.base.value)?.checked_add(offset.value)?;
    let start = usize::try_from(start).ok()?;
    let end = start.checked_add(usize::try_from(*length).ok()?)?;
    let header = be_u32(bytes, start)?;
    let tiff = start.checked_add(4 + header)?..end;
    if tiff.end > bytes.len() || tiff.start >= tiff.end {
        return None;
    }
    Some(Block {
        tiff,
        holder: start..end,
        png_chunk: None,
    })
}

/// The TIFF data's byte order and an IFD's entries: tag, type, count and where the value field is.
pub(crate) struct Tiff<'a> {
    data: &'a [u8],
    little: bool,
}

impl<'a> Tiff<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Option<Tiff<'a>> {
        let little = match data.get(..4)? {
            b"II*\0" => true,
            b"MM\0*" => false,
            _ => return None,
        };
        Some(Tiff { data, little })
    }

    pub(crate) fn u16(&self, at: usize) -> Option<u16> {
        let pair = [*self.data.get(at)?, *self.data.get(at + 1)?];
        Some(if self.little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        })
    }

    pub(crate) fn u32(&self, at: usize) -> Option<usize> {
        let four: [u8; 4] = self.data.get(at..at + 4)?.try_into().ok()?;
        usize::try_from(if self.little {
            u32::from_le_bytes(four)
        } else {
            u32::from_be_bytes(four)
        })
        .ok()
    }

    /// The entries of the IFD at `at`: tag, type, count, and where the value field is.
    pub(crate) fn entries(&self, at: usize) -> Vec<(u16, u16, usize, usize)> {
        let count = self.u16(at).map_or(0, usize::from).min(512);
        (0..count)
            .map_while(|index| {
                let entry = at + 2 + 12 * index;
                Some((self.u16(entry)?, self.u16(entry + 2)?, self.u32(entry + 4)?, entry + 8))
            })
            .collect()
    }

    pub(crate) fn exif_ifd(&self) -> Option<usize> {
        let first = self.u32(4)?;
        let (_, _, _, value) = self
            .entries(first)
            .into_iter()
            .find(|(tag, _, count, _)| *tag == EXIF_IFD && *count == 1)?;
        self.u32(value)
    }
}

pub(crate) const ASCII: u16 = 2;
pub(crate) const SHORT: u16 = 3;
pub(crate) const LONG: u16 = 4;
pub(crate) const ORIENTATION: u16 = 0x0112;
pub(crate) const EXIF_IFD: u16 = 0x8769;

/// An IFD entry of the orientation, in the TIFF data's byte order.
fn orientation_entry(orientation: u8, little: bool) -> [u8; 12] {
    let short = |value: u16| {
        if little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let long = |value: u32| {
        if little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let mut entry = [0; 12];
    entry[..2].copy_from_slice(&short(ORIENTATION));
    entry[2..4].copy_from_slice(&short(SHORT));
    entry[4..8].copy_from_slice(&long(1));
    entry[8..10].copy_from_slice(&short(u16::from(orientation)));
    entry
}

/// The orientation TIFF data tells, 1 to 8: 1, as stored, where it holds none or one that means nothing.
pub(crate) fn orientation(tiff: &[u8]) -> u8 {
    let read = || {
        let reader = Tiff::new(tiff)?;
        let (_, kind, _, value) = reader
            .entries(reader.u32(4)?)
            .into_iter()
            .find(|(tag, _, _, _)| *tag == ORIENTATION)?;
        let value = if kind == LONG {
            reader.u32(value)?
        } else {
            usize::from(reader.u16(value)?)
        };
        u8::try_from(value).ok().filter(|value| (1..=8).contains(value))
    };
    read().unwrap_or(1)
}

/// The TIFF data with this orientation: written over the one it has, else added to its first IFD, which then goes to
/// the end of the data, so that every offset in it (the picture's, a maker's notes) still points where it did. `None`
/// for what is no TIFF data.
pub(crate) fn with_orientation(tiff: &[u8], orientation: u8) -> Option<Vec<u8>> {
    let reader = Tiff::new(tiff)?;
    let little = reader.little;
    let first = reader.u32(4)?;
    let count = reader.u16(first)?;
    let entries_at = first + 2;
    let entries = tiff.get(entries_at..entries_at + 12 * usize::from(count))?;
    let entry = orientation_entry(orientation, little);
    let tags = || (0..usize::from(count)).filter_map(|index| reader.u16(entries_at + 12 * index));
    let mut out = tiff.to_vec();
    if let Some(index) = tags().position(|tag| tag == ORIENTATION) {
        let at = entries_at + 12 * index;
        out[at..at + 12].copy_from_slice(&entry);
        return Some(out);
    }
    // An IFD's entries are in the order of their tags, and it starts at an even offset.
    let split = 12 * tags().take_while(|tag| *tag < ORIENTATION).count();
    let next = tiff
        .get(entries_at + entries.len()..entries_at + entries.len() + 4)
        .unwrap_or(&[0; 4]);
    if out.len() % 2 == 1 {
        out.push(0);
    }
    let at = u32::try_from(out.len()).ok()?;
    let count = count.checked_add(1)?;
    out[4..8].copy_from_slice(&if little { at.to_le_bytes() } else { at.to_be_bytes() });
    out.extend_from_slice(&if little {
        count.to_le_bytes()
    } else {
        count.to_be_bytes()
    });
    out.extend_from_slice(&entries[..split]);
    out.extend_from_slice(&entry);
    out.extend_from_slice(&entries[split..]);
    out.extend_from_slice(next);
    Some(out)
}

/// The TIFF data of an EXIF block of the orientation alone.
pub(crate) fn orientation_exif(orientation: u8) -> Vec<u8> {
    let mut tiff = b"II*\0\x08\0\0\0\x01\0".to_vec();
    tiff.extend_from_slice(&orientation_entry(orientation, true));
    tiff.extend_from_slice(&[0; 4]);
    tiff
}

/// Whether TIFF data holds the orientation and nothing else, as `orientation_exif` makes it.
pub(crate) fn is_orientation_alone(tiff: &[u8]) -> bool {
    tiff == orientation_exif(orientation(tiff))
}

/// An APP1 segment of EXIF around TIFF data.
pub(crate) fn jpeg_segment(tiff: &[u8]) -> Option<Vec<u8>> {
    let length = u16::try_from(2 + 6 + tiff.len()).ok()?;
    let mut segment = vec![0xFF, 0xE1];
    segment.extend_from_slice(&length.to_be_bytes());
    segment.extend_from_slice(b"Exif\0\0");
    segment.extend_from_slice(tiff);
    Some(segment)
}

/// Puts TIFF data into a WebP as its `EXIF` chunk, in place of the one it has or after its picture, and says so in its
/// `VP8X` header, which a simple WebP gets first.
fn put_in_webp(bytes: &mut Vec<u8>, block: Option<&Block>, tiff: &[u8]) -> Option<()> {
    const EXIF_FLAG: u8 = 0x08;
    const ALPHA_FLAG: u8 = 0x10;
    if !bytes.starts_with(b"RIFF") || bytes.get(8..12)? != b"WEBP" {
        return None;
    }
    let riff_size = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
    let end = 8 + riff_size;
    if end > bytes.len() {
        return None;
    }
    let header = if bytes.get(12..16)? == b"VP8X" {
        None
    } else {
        // The picture's size and whether it is transparent, from its own header.
        let picture = bytes.get(20..30)?;
        let (width, height, flags) = match bytes.get(12..16)? {
            b"VP8 " if picture[3..6] == [0x9D, 0x01, 0x2A] => {
                let edge = |at: usize| u32::from(u16::from_le_bytes([picture[at], picture[at + 1]]) & 0x3FFF);
                (edge(6), edge(8), 0)
            }
            b"VP8L" if picture[0] == 0x2F => {
                let bits = u32::from_le_bytes([picture[1], picture[2], picture[3], picture[4]]);
                let flags = if bits & (1 << 28) != 0 { ALPHA_FLAG } else { 0 };
                ((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1, flags)
            }
            _ => return None,
        };
        let mut header = vec![flags, 0, 0, 0];
        for edge in [width, height] {
            header.extend_from_slice(&edge.checked_sub(1)?.to_le_bytes()[..3]);
        }
        Some(riff_chunk(b"VP8X", &header))
    };
    if block.is_some_and(|block| block.holder.start >= end) {
        return None;
    }
    let chunk = riff_chunk(b"EXIF", tiff);
    let place = block.map_or(end..end, |block| block.holder.start..block.holder.end.min(end));
    let grown = (riff_size + chunk.len() + header.as_ref().map_or(0, Vec::len)).checked_sub(place.len())?;
    let size = u32::try_from(grown).ok()?;
    bytes.splice(place, chunk);
    if let Some(header) = header {
        bytes.splice(12..12, header);
    }
    bytes[20] |= EXIF_FLAG;
    bytes[4..8].copy_from_slice(&size.to_le_bytes());
    Some(())
}

/// A chunk of a RIFF file, filled up to an even length.
fn riff_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut chunk = kind.to_vec();
    chunk.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_le_bytes());
    chunk.extend_from_slice(data);
    if data.len() % 2 == 1 {
        chunk.push(0);
    }
    chunk
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut chunk = u32::try_from(data.len()).unwrap_or(0).to_be_bytes().to_vec();
    chunk.extend_from_slice(kind);
    chunk.extend_from_slice(data);
    let sum = crc32(&chunk[4..]);
    chunk.extend_from_slice(&sum.to_be_bytes());
    chunk
}

/// Sums each PNG chunk that holds EXIF again, after its dates moved.
pub(crate) fn sum_png_chunks(bytes: &mut [u8], blocks: &[Block]) {
    for block in blocks {
        if let Some(at) = block.png_chunk {
            let end = block.holder.end - 4;
            let sum = crc32(&bytes[at + 4..end]);
            bytes[end..end + 4].copy_from_slice(&sum.to_be_bytes());
        }
    }
}

/// PNG's CRC-32 (ISO 3309), a bit at a time: a chunk of EXIF is short.
pub(crate) fn crc32(data: &[u8]) -> u32 {
    let mut sum = 0xFFFF_FFFFu32;
    for byte in data {
        sum ^= u32::from(*byte);
        for _ in 0..8 {
            sum = if sum & 1 == 0 {
                sum >> 1
            } else {
                (sum >> 1) ^ 0xEDB8_8320
            };
        }
    }
    !sum
}
