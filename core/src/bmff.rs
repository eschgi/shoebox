//! ISO base media files (MP4, MOV, HEIF), read for what the core needs: a video's dates, length, size and rotation,
//! and its camera and place from QuickTime's metadata; its tracks' formats for the viewer (`read_tracks`); a HEIF
//! image's size and rotation.
//!
//! Its own reader rather than `nom-exif`'s: that one cannot tell `com.apple.quicktime.creationdate` from the `mvhd`
//! creation time, which the date taken keeps apart, and leaves out a track's rotation and version 1 headers.

use std::io::{self, Read, Seek, SeekFrom};

use chrono::{DateTime, FixedOffset, NaiveDate, Utc};

use crate::model::Location;

/// What a video's boxes tell.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct VideoInfo {
    /// QuickTime's `com.apple.quicktime.creationdate`, with its zone.
    pub creation_date: Option<DateTime<FixedOffset>>,
    /// The `mvhd` box's creation time, UTC by the standard; `None` when it is not set.
    pub movie_header_time: Option<DateTime<Utc>>,
    pub duration_ms: Option<u32>,
    /// As displayed: the track's rotation applied.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub make: Option<String>,
    pub model: Option<String>,
    pub location: Option<Location>,
}

/// The most of one box read into memory.
pub(crate) const MAX_BOX_READ: u64 = 16 * 1024 * 1024;

/// Reads a video's metadata; `None` when it has no `moov` box.
pub(crate) fn read_video(file: &mut (impl Read + Seek)) -> io::Result<Option<VideoInfo>> {
    let end = file.seek(SeekFrom::End(0))?;
    let Some(moov) = places(file, 0, end)?.into_iter().find(|place| &place.kind == b"moov") else {
        return Ok(None);
    };
    let body = read_without_media(file, &moov, 0)?;
    Ok(Some(parse_moov(&body)))
}

/// A HEIF (or AVIF) image's size as displayed: the primary item's `ispe` with its `irot` applied.
pub(crate) fn read_heif_size(file: &mut (impl Read + Seek)) -> io::Result<Option<(u32, u32)>> {
    let end = file.seek(SeekFrom::End(0))?;
    let Some(meta) = places(file, 0, end)?.into_iter().find(|place| &place.kind == b"meta") else {
        return Ok(None);
    };
    if meta.body_length > MAX_BOX_READ {
        return Ok(None);
    }
    Ok(parse_heif_meta(&read_body(file, &meta)?))
}

/// Where a box is in the file.
pub(crate) struct Place {
    pub(crate) kind: [u8; 4],
    pub(crate) body_offset: u64,
    pub(crate) body_length: u64,
}

/// The boxes from `start` to `end` of the file, found by their headers alone, seeking over their bodies. A box that
/// runs past the end (a file cut short) ends there.
pub(crate) fn places(file: &mut (impl Read + Seek), start: u64, end: u64) -> io::Result<Vec<Place>> {
    let mut places = Vec::new();
    let mut offset = start;
    while offset + 8 <= end && places.len() < 4096 {
        file.seek(SeekFrom::Start(offset))?;
        let mut header = [0; 8];
        file.read_exact(&mut header)?;
        let mut size = u64::from(u32::from_be_bytes([header[0], header[1], header[2], header[3]]));
        let kind = [header[4], header[5], header[6], header[7]];
        let mut header_length = 8;
        if size == 1 {
            if offset + 16 > end {
                break;
            }
            let mut large = [0; 8];
            file.read_exact(&mut large)?;
            size = u64::from_be_bytes(large);
            header_length = 16;
        } else if size == 0 {
            size = end - offset;
        }
        if size < header_length {
            break;
        }
        let size = size.min(end - offset);
        places.push(Place {
            kind,
            body_offset: offset + header_length,
            body_length: size - header_length,
        });
        offset += size;
    }
    Ok(places)
}

pub(crate) fn read_body(file: &mut (impl Read + Seek), place: &Place) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(place.body_offset))?;
    let mut body = vec![0; usize::try_from(place.body_length).unwrap_or(0)];
    file.read_exact(&mut body)?;
    Ok(body)
}

/// A box's body without the media of its tracks (`minf`, whose sample tables are the bulk of a long video's `moov`):
/// its `trak` and `mdia` boxes are put together again from the children kept, and any other child too large is left
/// out.
fn read_without_media(file: &mut (impl Read + Seek), place: &Place, depth: u32) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    for child in places(file, place.body_offset, place.body_offset + place.body_length)? {
        let content = match &child.kind {
            b"minf" => continue,
            b"trak" | b"mdia" if depth < 3 => read_without_media(file, &child, depth + 1)?,
            _ if child.body_length <= MAX_BOX_READ => read_body(file, &child)?,
            _ => continue,
        };
        body.extend_from_slice(&u32::try_from(content.len() + 8).unwrap_or(u32::MAX).to_be_bytes());
        body.extend_from_slice(&child.kind);
        body.extend_from_slice(&content);
    }
    Ok(body)
}

/// One box within a body: its kind and its body.
struct IsoBox<'a> {
    kind: [u8; 4],
    body: &'a [u8],
}

/// The boxes one after another in `data`, as far as they are whole.
fn boxes(data: &[u8]) -> impl Iterator<Item = IsoBox<'_>> {
    let mut rest = data;
    std::iter::from_fn(move || {
        if rest.len() < 8 {
            return None;
        }
        let mut size = u64::from(be_u32(rest, 0)?);
        let kind = [rest[4], rest[5], rest[6], rest[7]];
        let mut header_length = 8;
        if size == 1 {
            size = be_u64(rest, 8)?;
            header_length = 16;
        } else if size == 0 {
            size = rest.len() as u64;
        }
        let size = usize::try_from(size).ok()?;
        if size < header_length || size > rest.len() {
            return None;
        }
        let found = IsoBox {
            kind,
            body: &rest[header_length..size],
        };
        rest = &rest[size..];
        Some(found)
    })
}

fn child<'a>(data: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(data).find(|found| &found.kind == kind).map(|found| found.body)
}

fn be_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn be_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn be_i32(data: &[u8], offset: usize) -> Option<i32> {
    be_u32(data, offset).map(|value| value as i32)
}

fn be_u64(data: &[u8], offset: usize) -> Option<u64> {
    let bytes = data.get(offset..offset + 8)?;
    let mut array = [0; 8];
    array.copy_from_slice(bytes);
    Some(u64::from_be_bytes(array))
}

fn parse_moov(moov: &[u8]) -> VideoInfo {
    let mut info = VideoInfo::default();
    if let Some(mvhd) = child(moov, b"mvhd") {
        parse_mvhd(mvhd, &mut info);
    }
    for trak in boxes(moov).filter(|found| &found.kind == b"trak") {
        if is_video_track(trak.body)
            && let Some(tkhd) = child(trak.body, b"tkhd")
            && let Some((width, height)) = parse_tkhd(tkhd)
        {
            info.width = Some(width);
            info.height = Some(height);
            if info.duration_ms.is_none() {
                info.duration_ms = child(trak.body, b"mdia")
                    .and_then(|mdia| child(mdia, b"mdhd"))
                    .and_then(parse_mdhd);
            }
            break;
        }
    }
    if let Some(meta) = child(moov, b"meta") {
        parse_quicktime_meta(meta, &mut info);
    }
    if let Some(udta) = child(moov, b"udta") {
        if info.location.is_none()
            && let Some(xyz) = child(udta, &[0xA9, b'x', b'y', b'z'])
        {
            // A 16-bit length and a 16-bit language, then the place in ISO 6709.
            info.location = xyz
                .get(4..)
                .and_then(|text| std::str::from_utf8(text).ok())
                .and_then(parse_iso6709);
        }
        if let Some(meta) = child(udta, b"meta") {
            parse_quicktime_meta(meta, &mut info);
        }
    }
    info
}

/// Seconds from 1904-01-01 to 1970-01-01.
pub(crate) const MAC_EPOCH_OFFSET: i64 = 2_082_844_800;

fn parse_mvhd(mvhd: &[u8], info: &mut VideoInfo) {
    let version = mvhd.first().copied().unwrap_or(0);
    let (creation, timescale, duration) = if version == 1 {
        (be_u64(mvhd, 4), be_u32(mvhd, 20), be_u64(mvhd, 24))
    } else {
        (
            be_u32(mvhd, 4).map(u64::from),
            be_u32(mvhd, 12),
            be_u32(mvhd, 16).map(u64::from),
        )
    };
    info.movie_header_time = creation.and_then(mac_time);
    if let (Some(timescale), Some(duration)) = (timescale, duration) {
        info.duration_ms = duration_ms(duration, timescale);
    }
}

fn parse_mdhd(mdhd: &[u8]) -> Option<u32> {
    let version = mdhd.first().copied().unwrap_or(0);
    let (timescale, duration) = if version == 1 {
        (be_u32(mdhd, 20)?, be_u64(mdhd, 24)?)
    } else {
        (be_u32(mdhd, 12)?, u64::from(be_u32(mdhd, 16)?))
    };
    duration_ms(duration, timescale)
}

fn duration_ms(duration: u64, timescale: u32) -> Option<u32> {
    if timescale == 0 || duration == 0 || duration == u64::from(u32::MAX) || duration == u64::MAX {
        return None;
    }
    u32::try_from(u128::from(duration) * 1000 / u128::from(timescale)).ok()
}

/// A creation time in seconds since 1904; `None` when it is not set (0) or before 1971, which some writers put there
/// for want of a clock.
pub(crate) fn mac_time(seconds: u64) -> Option<DateTime<Utc>> {
    let unix = i64::try_from(seconds).ok()? - MAC_EPOCH_OFFSET;
    let time = DateTime::<Utc>::from_timestamp(unix, 0)?;
    let earliest = NaiveDate::from_ymd_opt(1971, 1, 1)?.and_hms_opt(0, 0, 0)?.and_utc();
    (time >= earliest).then_some(time)
}

fn is_video_track(trak: &[u8]) -> bool {
    child(trak, b"mdia")
        .and_then(|mdia| child(mdia, b"hdlr"))
        .and_then(|hdlr| hdlr.get(8..12))
        == Some(b"vide")
}

/// A track's size as displayed: its width and height, swapped when its matrix turns it by 90 or 270 degrees.
fn parse_tkhd(tkhd: &[u8]) -> Option<(u32, u32)> {
    let version = tkhd.first().copied().unwrap_or(0);
    let matrix_offset = if version == 1 { 52 } else { 40 };
    let a = be_i32(tkhd, matrix_offset)?;
    let b = be_i32(tkhd, matrix_offset + 4)?;
    let c = be_i32(tkhd, matrix_offset + 12)?;
    let d = be_i32(tkhd, matrix_offset + 16)?;
    let width = be_u32(tkhd, matrix_offset + 36)? >> 16;
    let height = be_u32(tkhd, matrix_offset + 40)? >> 16;
    if width == 0 || height == 0 {
        return None;
    }
    let quarter_turn = a == 0 && d == 0 && b != 0 && c != 0;
    Some(if quarter_turn { (height, width) } else { (width, height) })
}

/// QuickTime's metadata: `hdlr`, `keys` and `ilst`, the values numbered by their key. In MP4 files the box is a full
/// box (with version and flags), in QuickTime files not.
fn parse_quicktime_meta(meta: &[u8], info: &mut VideoInfo) {
    let body = match meta.get(4..8) {
        Some(kind) if [b"hdlr", b"keys", b"ilst"].iter().any(|known| kind == *known) => meta,
        _ => meta.get(4..).unwrap_or_default(),
    };
    let keys: Vec<String> = child(body, b"keys").map(parse_keys).unwrap_or_default();
    let Some(ilst) = child(body, b"ilst") else {
        return;
    };
    for entry in boxes(ilst) {
        let index = u32::from_be_bytes(entry.kind) as usize;
        let Some(key) = index.checked_sub(1).and_then(|position| keys.get(position)) else {
            continue;
        };
        let Some(text) = child(entry.body, b"data").and_then(data_text) else {
            continue;
        };
        match key.as_str() {
            "com.apple.quicktime.creationdate" => {
                if info.creation_date.is_none() {
                    info.creation_date = parse_creation_date(&text);
                }
            }
            "com.apple.quicktime.make" => info.make = non_empty(text),
            "com.apple.quicktime.model" => info.model = non_empty(text),
            "com.apple.quicktime.location.ISO6709" => {
                if let Some(location) = parse_iso6709(&text) {
                    info.location = Some(location);
                }
            }
            _ => {}
        }
    }
}

fn parse_keys(keys: &[u8]) -> Vec<String> {
    let count = be_u32(keys, 4).unwrap_or(0) as usize;
    let mut names = Vec::with_capacity(count.min(256));
    let mut offset = 8;
    for _ in 0..count.min(4096) {
        let Some(size) = be_u32(keys, offset).map(|size| size as usize) else {
            break;
        };
        if size < 8 {
            break;
        }
        let Some(name) = keys.get(offset + 8..offset + size) else {
            break;
        };
        names.push(String::from_utf8_lossy(name).into_owned());
        offset += size;
    }
    names
}

/// The text of a `data` box: its type (1, UTF-8), its locale, then the value.
fn data_text(data: &[u8]) -> Option<String> {
    let data_type = be_u32(data, 0)? & 0x00FF_FFFF;
    if data_type != 1 {
        return None;
    }
    let text = std::str::from_utf8(data.get(8..)?).ok()?;
    Some(text.trim_matches(char::from(0)).trim().to_string())
}

fn non_empty(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

/// `2024-05-21T14:30:12+0200`, `2024-05-21T14:30:12+02:00`, also with a fraction of a second.
pub(crate) fn parse_creation_date(text: &str) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .or_else(|| DateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%z").ok())
        .or_else(|| DateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f%z").ok())
}

/// A place in ISO 6709: `+27.1281+100.2508+000.000/`.
pub(crate) fn parse_iso6709(text: &str) -> Option<Location> {
    let text = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let mut numbers = Vec::new();
    let mut start = None;
    let mut end = text.len();
    for (index, c) in text.char_indices() {
        if c == '+' || c == '-' {
            if let Some(begin) = start {
                numbers.push(&text[begin..index]);
            }
            start = Some(index);
        } else if !(c.is_ascii_digit() || c == '.') {
            // The closing `/`, or a coordinate reference system (`CRSWGS_84`), ends the numbers.
            end = index;
            break;
        }
    }
    if let Some(begin) = start.filter(|&begin| begin < end) {
        numbers.push(&text[begin..end]);
    }
    let latitude: f64 = numbers.first()?.parse().ok()?;
    let longitude: f64 = numbers.get(1)?.parse().ok()?;
    let altitude_m = numbers.get(2).and_then(|number| number.parse().ok());
    let valid = latitude.abs() <= 90.0 && longitude.abs() <= 180.0 && (latitude != 0.0 || longitude != 0.0);
    valid.then_some(Location {
        latitude,
        longitude,
        altitude_m,
    })
}

/// A HEIF file's `meta`: the primary item (`pitm`), its properties (`iprp`/`ipco`, numbered from 1) and which belong
/// to which item (`ipma`).
fn parse_heif_meta(meta: &[u8]) -> Option<(u32, u32)> {
    let body = meta.get(4..)?;
    let pitm = child(body, b"pitm")?;
    let primary = if pitm.first() == Some(&0) {
        u32::from(be_u16(pitm, 4)?)
    } else {
        be_u32(pitm, 4)?
    };
    let iprp = child(body, b"iprp")?;
    let properties: Vec<IsoBox<'_>> = boxes(child(iprp, b"ipco")?).collect();
    let ipma = child(iprp, b"ipma")?;
    let version = ipma.first().copied()?;
    let large_index = be_u32(ipma, 0)? & 1 == 1;
    let count = be_u32(ipma, 4)?;
    let mut offset = 8;
    for _ in 0..count.min(65_536) {
        let item = if version < 1 {
            let item = u32::from(be_u16(ipma, offset)?);
            offset += 2;
            item
        } else {
            let item = be_u32(ipma, offset)?;
            offset += 4;
            item
        };
        let associations = usize::from(*ipma.get(offset)?);
        offset += 1;
        let mut indices = Vec::with_capacity(associations);
        for _ in 0..associations {
            let index = if large_index {
                let value = usize::from(be_u16(ipma, offset)? & 0x7FFF);
                offset += 2;
                value
            } else {
                let value = usize::from(*ipma.get(offset)? & 0x7F);
                offset += 1;
                value
            };
            indices.push(index);
        }
        if item != primary {
            continue;
        }
        let property = |index: usize| index.checked_sub(1).and_then(|position| properties.get(position));
        let mut size = None;
        let mut quarter_turn = false;
        for index in indices {
            let Some(found) = property(index) else {
                continue;
            };
            match &found.kind {
                b"ispe" => size = Some((be_u32(found.body, 4)?, be_u32(found.body, 8)?)),
                b"irot" => quarter_turn = found.body.first().is_some_and(|angle| angle & 1 == 1),
                _ => {}
            }
        }
        let (width, height) = size.filter(|&(width, height)| width > 0 && height > 0)?;
        return Some(if quarter_turn { (height, width) } else { (width, height) });
    }
    None
}

/// What a video's tracks tell of their formats: what the viewer's details show, and what the WebView is asked whether
/// it plays the file as it is.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Tracks {
    pub duration_ms: Option<u32>,
    pub video: Option<VideoTrack>,
    pub audio: Option<AudioTrack>,
}

/// The first video track's format.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct VideoTrack {
    /// The sample entry's kind: `avc1`, `hvc1`, `av01`, `vp09`, `mp4v`, `jpeg`, `apcn`…; `None` for a track without
    /// a sample description.
    pub entry: Option<[u8; 4]>,
    /// For `mp4v`, the elementary stream's object type: MPEG-4 Part 2, or MPEG-1 or MPEG-2 video.
    pub object_type: Option<u8>,
    /// As displayed, the track's rotation applied.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// On average, frames a second.
    pub frame_rate: Option<f64>,
    /// The codec and its profile as RFC 6381 names them, from its configuration: `avc1.640028`, `hvc1.2.4.L153.B0`.
    pub codec_string: Option<String>,
    pub bit_depth: Option<u8>,
    /// PQ (SMPTE ST 2084) or HLG, or Dolby Vision.
    pub hdr: bool,
}

/// The first sound track's format.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct AudioTrack {
    /// The sample entry's kind: `mp4a`, `ac-3`, `Opus`, `sowt`…
    pub entry: [u8; 4],
    /// For `mp4a`, the elementary stream's object type: 0x40 AAC, 0x69 and 0x6B MP3.
    pub object_type: Option<u8>,
    /// AAC's audio object type: 2 LC, 5 HE, 29 HE v2.
    pub audio_object_type: Option<u8>,
    pub channels: Option<u16>,
    pub sample_rate: Option<u32>,
}

/// Reads the formats of a video's first video and first sound track; `None` when it has no `moov` box. Of each
/// track's sample table it reads only the sample descriptions and their times (`stsd`, `stts`), not the tables of the
/// samples' sizes and places, the bulk of a long video's `moov`.
pub(crate) fn read_tracks(file: &mut (impl Read + Seek)) -> io::Result<Option<Tracks>> {
    let end = file.seek(SeekFrom::End(0))?;
    let Some(moov) = places(file, 0, end)?.into_iter().find(|place| &place.kind == b"moov") else {
        return Ok(None);
    };
    let mut tracks = Tracks::default();
    for place in places(file, moov.body_offset, moov.body_offset + moov.body_length)? {
        match &place.kind {
            b"mvhd" if place.body_length <= MAX_BOX_READ => {
                let mut info = VideoInfo::default();
                parse_mvhd(&read_body(file, &place)?, &mut info);
                tracks.duration_ms = info.duration_ms;
            }
            b"trak" => parse_track(&read_track_formats(file, &place, 0)?, &mut tracks),
            _ => {}
        }
    }
    Ok(Some(tracks))
}

/// A track's boxes that tell its format, put together again: its header, its media's header and handler, and of its
/// sample table the sample descriptions and their times.
fn read_track_formats(file: &mut (impl Read + Seek), place: &Place, depth: u32) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    for child in places(file, place.body_offset, place.body_offset + place.body_length)? {
        let content = match &child.kind {
            b"mdia" | b"minf" | b"stbl" if depth < 3 => read_track_formats(file, &child, depth + 1)?,
            b"tkhd" | b"mdhd" | b"hdlr" | b"stsd" | b"stts" if child.body_length <= MAX_BOX_READ => {
                read_body(file, &child)?
            }
            _ => continue,
        };
        body.extend_from_slice(&u32::try_from(content.len() + 8).unwrap_or(u32::MAX).to_be_bytes());
        body.extend_from_slice(&child.kind);
        body.extend_from_slice(&content);
    }
    Ok(body)
}

fn parse_track(trak: &[u8], tracks: &mut Tracks) {
    let Some(mdia) = child(trak, b"mdia") else {
        return;
    };
    let handler = child(mdia, b"hdlr").and_then(|hdlr| hdlr.get(8..12));
    let stbl = child(mdia, b"minf").and_then(|minf| child(minf, b"stbl"));
    let entry = stbl
        .and_then(|stbl| child(stbl, b"stsd"))
        .and_then(|stsd| boxes(stsd.get(8..)?).next());
    match handler {
        Some(b"vide") if tracks.video.is_none() => {
            let mut video = entry.map_or_else(VideoTrack::default, |entry| parse_visual_entry(entry.kind, entry.body));
            if let Some((width, height)) = child(trak, b"tkhd").and_then(parse_tkhd) {
                video.width = Some(width);
                video.height = Some(height);
            }
            let mdhd = child(mdia, b"mdhd");
            video.frame_rate = stbl
                .and_then(|stbl| child(stbl, b"stts"))
                .zip(mdhd.and_then(mdhd_timescale))
                .and_then(|(stts, timescale)| frame_rate(stts, timescale));
            if tracks.duration_ms.is_none() {
                tracks.duration_ms = mdhd.and_then(parse_mdhd);
            }
            tracks.video = Some(video);
        }
        Some(b"soun") if tracks.audio.is_none() => {
            tracks.audio = entry.map(|entry| parse_audio_entry(entry.kind, entry.body));
        }
        _ => {}
    }
}

/// A visual sample entry: 78 bytes of its own (the coded size among them), then boxes of its codec's configuration.
fn parse_visual_entry(kind: [u8; 4], entry: &[u8]) -> VideoTrack {
    let mut video = VideoTrack {
        entry: Some(kind),
        width: be_u16(entry, 24).map(u32::from).filter(|width| *width > 0),
        height: be_u16(entry, 26).map(u32::from).filter(|height| *height > 0),
        ..VideoTrack::default()
    };
    let prefix = String::from_utf8_lossy(&kind).into_owned();
    for found in boxes(entry.get(78..).unwrap_or_default()) {
        match &found.kind {
            b"avcC" => {
                if let Some(&[_, profile, constraints, level]) = found.body.get(..4) {
                    video.codec_string = Some(format!("{prefix}.{profile:02X}{constraints:02X}{level:02X}"));
                    // High 10 and the profiles above it carry more than 8 bits.
                    video.bit_depth = Some(if profile >= 110 { 10 } else { 8 });
                }
            }
            b"hvcC" => {
                if let Some((codec, depth)) = hevc_codec(&prefix, found.body) {
                    video.codec_string = Some(codec);
                    video.bit_depth = Some(depth);
                }
            }
            b"av1C" => {
                if let Some(&[_, profile_and_level, flags]) = found.body.get(..3) {
                    let profile = profile_and_level >> 5;
                    let level = profile_and_level & 0x1F;
                    let tier = if flags & 0x80 != 0 { 'H' } else { 'M' };
                    let depth = if flags & 0x20 != 0 {
                        12
                    } else if flags & 0x40 != 0 {
                        10
                    } else {
                        8
                    };
                    video.codec_string = Some(format!("av01.{profile}.{level:02}{tier}.{depth:02}"));
                    video.bit_depth = Some(depth);
                }
            }
            b"vpcC" => {
                if let Some(&[profile, level, depth_and_chroma]) = found.body.get(4..7) {
                    let depth = depth_and_chroma >> 4;
                    video.codec_string = Some(format!("vp09.{profile:02}.{level:02}.{depth:02}"));
                    video.bit_depth = Some(depth);
                }
            }
            b"esds" => video.object_type = decoder_config(found.body).map(|(object_type, _)| object_type),
            b"colr" => {
                // `nclx` (ISO) and `nclc` (QuickTime): the colour primaries, then the transfer characteristics.
                let kind = found.body.get(..4);
                if (kind == Some(b"nclx") || kind == Some(b"nclc")) && matches!(be_u16(found.body, 6), Some(16 | 18)) {
                    video.hdr = true;
                }
            }
            b"dvcC" | b"dvvC" | b"dvwC" => video.hdr = true,
            _ => {}
        }
    }
    video
}

/// HEVC's codec string from its `hvcC` (ISO/IEC 14496-15, annex E of RFC 6381's successors), and its bit depth.
fn hevc_codec(prefix: &str, hvcc: &[u8]) -> Option<(String, u8)> {
    let first = *hvcc.get(1)?;
    let space = match first >> 6 {
        0 => "",
        1 => "A",
        2 => "B",
        _ => "C",
    };
    let tier = if first & 0x20 != 0 { 'H' } else { 'L' };
    let profile = first & 0x1F;
    let compatibility = be_u32(hvcc, 2)?.reverse_bits();
    let constraints = hvcc.get(6..12)?;
    let level = *hvcc.get(12)?;
    let depth = 8 + (hvcc.get(17)? & 0x07);
    let kept = constraints
        .iter()
        .rposition(|byte| *byte != 0)
        .map_or(0, |last| last + 1);
    let mut codec = format!("{prefix}.{space}{profile}.{compatibility:X}.{tier}{level}");
    for byte in &constraints[..kept] {
        codec.push_str(&format!(".{byte:02X}"));
    }
    Some((codec, depth))
}

/// An audio sample entry: 28 bytes of its own (16 more in QuickTime's version 1, 36 more in its version 2), then
/// boxes; in QuickTime the `esds` may sit in a `wave` box.
fn parse_audio_entry(kind: [u8; 4], entry: &[u8]) -> AudioTrack {
    let version = be_u16(entry, 8).unwrap_or(0);
    let (channels, sample_rate, children) = match version {
        2 => (
            be_u32(entry, 40).and_then(|channels| u16::try_from(channels).ok()),
            be_u64(entry, 32).map(f64::from_bits).map(|rate| rate.round() as u32),
            64,
        ),
        1 => (be_u16(entry, 16), be_u32(entry, 24).map(|rate| rate >> 16), 44),
        _ => (be_u16(entry, 16), be_u32(entry, 24).map(|rate| rate >> 16), 28),
    };
    let mut audio = AudioTrack {
        entry: kind,
        channels: channels.filter(|channels| *channels > 0),
        sample_rate: sample_rate.filter(|rate| *rate > 0),
        ..AudioTrack::default()
    };
    let children = entry.get(children..).unwrap_or_default();
    let esds = child(children, b"esds").or_else(|| child(children, b"wave").and_then(|wave| child(wave, b"esds")));
    if let Some((object_type, specific)) = esds.and_then(decoder_config) {
        audio.object_type = Some(object_type);
        if matches!(object_type, 0x40 | 0x66..=0x68) {
            audio.audio_object_type = specific.and_then(audio_object_type);
        }
    }
    audio
}

/// An `esds` box's decoder configuration: the object type, and the decoder's own configuration where there is one.
fn decoder_config(esds: &[u8]) -> Option<(u8, Option<&[u8]>)> {
    // A full box: version and flags, then the ES descriptor.
    let (tag, es, _) = descriptor(esds.get(4..)?)?;
    if tag != 0x03 {
        return None;
    }
    let flags = *es.get(2)?;
    let mut offset = 3;
    if flags & 0x80 != 0 {
        offset += 2;
    }
    if flags & 0x40 != 0 {
        offset += 1 + usize::from(*es.get(offset)?);
    }
    if flags & 0x20 != 0 {
        offset += 2;
    }
    let (tag, config, _) = descriptor(es.get(offset..)?)?;
    if tag != 0x04 {
        return None;
    }
    let object_type = *config.first()?;
    let specific = config
        .get(13..)
        .and_then(descriptor)
        .and_then(|(tag, specific, _)| (tag == 0x05).then_some(specific));
    Some((object_type, specific))
}

/// An MPEG-4 descriptor: its tag, its body, and what follows it. Its length takes up to four bytes of seven bits.
fn descriptor(data: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let tag = *data.first()?;
    let mut length = 0usize;
    let mut offset = 1;
    loop {
        let byte = *data.get(offset)?;
        length = (length << 7) | usize::from(byte & 0x7F);
        offset += 1;
        if byte & 0x80 == 0 || offset > 4 {
            break;
        }
    }
    let body = data.get(offset..offset.checked_add(length)?)?;
    Some((tag, body, &data[offset + length..]))
}

/// AAC's audio object type, the first five bits of its configuration (or, after 31, six more).
fn audio_object_type(specific: &[u8]) -> Option<u8> {
    let first = *specific.first()?;
    let object_type = first >> 3;
    if object_type == 31 {
        let second = *specific.get(1)?;
        Some(32 + (((first & 0x07) << 3) | (second >> 5)))
    } else {
        Some(object_type)
    }
}

fn mdhd_timescale(mdhd: &[u8]) -> Option<u32> {
    let version = mdhd.first().copied().unwrap_or(0);
    be_u32(mdhd, if version == 1 { 20 } else { 12 }).filter(|timescale| *timescale > 0)
}

/// Frames a second on average: the samples' count over their time (`stts`), rounded to thousandths.
fn frame_rate(stts: &[u8], timescale: u32) -> Option<f64> {
    let entries = be_u32(stts, 4)? as usize;
    let mut samples = 0u64;
    let mut duration = 0u64;
    for index in 0..entries.min(1 << 20) {
        let offset = 8 + index * 8;
        let (Some(count), Some(delta)) = (be_u32(stts, offset), be_u32(stts, offset + 4)) else {
            break;
        };
        samples += u64::from(count);
        duration += u64::from(count) * u64::from(delta);
    }
    if samples == 0 || duration == 0 {
        return None;
    }
    let rate = samples as f64 * f64::from(timescale) / duration as f64;
    Some((rate * 1000.0).round() / 1000.0)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use super::*;

    /// A box: its size, its kind, its body.
    pub(crate) fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(body.len() + 8);
        out.extend_from_slice(&u32::try_from(body.len() + 8).unwrap().to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out
    }

    fn concat(parts: &[Vec<u8>]) -> Vec<u8> {
        parts.concat()
    }

    fn mvhd(creation: u32, timescale: u32, duration: u32) -> Vec<u8> {
        let mut body = vec![0; 4];
        body.extend_from_slice(&creation.to_be_bytes());
        body.extend_from_slice(&creation.to_be_bytes());
        body.extend_from_slice(&timescale.to_be_bytes());
        body.extend_from_slice(&duration.to_be_bytes());
        body.extend_from_slice(&[0; 80]);
        bx(b"mvhd", &body)
    }

    fn tkhd(width: u32, height: u32, turned: bool) -> Vec<u8> {
        let mut body = vec![0; 4];
        body.extend_from_slice(&[0; 20]);
        body.extend_from_slice(&[0; 16]);
        let one = 0x0001_0000_i32;
        let matrix: [i32; 9] = if turned {
            [0, one, 0, -one, 0, 0, 0, 0, 0x4000_0000]
        } else {
            [one, 0, 0, 0, one, 0, 0, 0, 0x4000_0000]
        };
        for value in matrix {
            body.extend_from_slice(&value.to_be_bytes());
        }
        body.extend_from_slice(&(width << 16).to_be_bytes());
        body.extend_from_slice(&(height << 16).to_be_bytes());
        bx(b"tkhd", &body)
    }

    fn video_trak(width: u32, height: u32, turned: bool) -> Vec<u8> {
        let mut hdlr = vec![0; 8];
        hdlr.extend_from_slice(b"vide");
        hdlr.extend_from_slice(&[0; 12]);
        let mdia = bx(b"mdia", &bx(b"hdlr", &hdlr));
        bx(b"trak", &concat(&[tkhd(width, height, turned), mdia]))
    }

    fn quicktime_meta(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut keys = vec![0; 4];
        keys.extend_from_slice(&u32::try_from(entries.len()).unwrap().to_be_bytes());
        let mut ilst = Vec::new();
        for (index, (key, value)) in entries.iter().enumerate() {
            keys.extend_from_slice(&u32::try_from(key.len() + 8).unwrap().to_be_bytes());
            keys.extend_from_slice(b"mdta");
            keys.extend_from_slice(key.as_bytes());
            let mut data = vec![0, 0, 0, 1, 0, 0, 0, 0];
            data.extend_from_slice(value.as_bytes());
            let number = u32::try_from(index + 1).unwrap().to_be_bytes();
            ilst.extend_from_slice(&bx(&number, &bx(b"data", &data)));
        }
        let mut hdlr = vec![0; 8];
        hdlr.extend_from_slice(b"mdta");
        hdlr.extend_from_slice(&[0; 12]);
        bx(
            b"meta",
            &concat(&[bx(b"hdlr", &hdlr), bx(b"keys", &keys), bx(b"ilst", &ilst)]),
        )
    }

    #[test]
    fn reads_a_quicktime_video() {
        // 2024-05-21T12:30:12Z in seconds since 1904.
        let creation = u32::try_from(1_716_294_612 + MAC_EPOCH_OFFSET).unwrap();
        let moov = bx(
            b"moov",
            &concat(&[
                mvhd(creation, 600, 600 * 12 + 300),
                video_trak(1920, 1080, true),
                quicktime_meta(&[
                    ("com.apple.quicktime.creationdate", "2024-05-21T14:30:12+0200"),
                    ("com.apple.quicktime.make", "Apple"),
                    ("com.apple.quicktime.model", "iPhone 15"),
                    ("com.apple.quicktime.location.ISO6709", "+46.5547+008.5617+1200.000/"),
                ]),
            ]),
        );
        let file = concat(&[bx(b"ftyp", b"qt  \0\0\0\0qt  "), bx(b"mdat", &[0; 64]), moov]);
        let info = read_video(&mut Cursor::new(file)).unwrap().unwrap();
        assert_eq!(info.creation_date.unwrap().to_rfc3339(), "2024-05-21T14:30:12+02:00");
        assert_eq!(
            info.movie_header_time.unwrap().to_rfc3339(),
            "2024-05-21T12:30:12+00:00"
        );
        assert_eq!(info.duration_ms, Some(12_500));
        assert_eq!((info.width, info.height), (Some(1080), Some(1920)));
        assert_eq!(info.make.as_deref(), Some("Apple"));
        assert_eq!(info.model.as_deref(), Some("iPhone 15"));
        let location = info.location.unwrap();
        assert_eq!(
            (location.latitude, location.longitude, location.altitude_m),
            (46.5547, 8.5617, Some(1200.0))
        );
    }

    #[test]
    fn leaves_out_the_tracks_media() {
        let mut mdhd = vec![0; 4];
        mdhd.extend_from_slice(&[0; 8]);
        mdhd.extend_from_slice(&90_000u32.to_be_bytes());
        mdhd.extend_from_slice(&450_000u32.to_be_bytes());
        mdhd.extend_from_slice(&[0; 4]);
        let mut hdlr = vec![0; 8];
        hdlr.extend_from_slice(b"vide");
        hdlr.extend_from_slice(&[0; 12]);
        // A sample table of 20 MB, more than one box is read.
        let minf = bx(b"minf", &bx(b"stbl", &vec![0; 20 * 1024 * 1024]));
        let mdia = bx(b"mdia", &concat(&[bx(b"mdhd", &mdhd), bx(b"hdlr", &hdlr), minf]));
        let trak = bx(b"trak", &concat(&[tkhd(3840, 2160, false), mdia]));
        let moov = bx(b"moov", &concat(&[mvhd(0, 1000, 0), trak]));
        let info = read_video(&mut Cursor::new(concat(&[bx(b"ftyp", b"isom\0\0\0\0isom"), moov])))
            .unwrap()
            .unwrap();
        assert_eq!((info.width, info.height), (Some(3840), Some(2160)));
        // No length in the movie header: the track's media header gives it.
        assert_eq!(info.duration_ms, Some(5000));
    }

    #[test]
    fn a_movie_header_without_a_time_gives_none() {
        let moov = bx(b"moov", &concat(&[mvhd(0, 1000, 5000), video_trak(640, 480, false)]));
        let info = read_video(&mut Cursor::new(concat(&[bx(b"ftyp", b"isom\0\0\0\0isom"), moov])))
            .unwrap()
            .unwrap();
        assert_eq!(info.movie_header_time, None);
        assert_eq!(info.creation_date, None);
        assert_eq!(info.duration_ms, Some(5000));
        assert_eq!((info.width, info.height), (Some(640), Some(480)));
    }

    #[test]
    fn no_moov_no_video_info() {
        let file = concat(&[bx(b"ftyp", b"isom\0\0\0\0isom"), bx(b"mdat", &[1, 2, 3])]);
        assert_eq!(read_video(&mut Cursor::new(file)).unwrap(), None);
    }

    #[test]
    fn reads_a_heif_image_size_and_rotation() {
        let mut pitm = vec![0; 4];
        pitm.extend_from_slice(&1u16.to_be_bytes());
        let mut ispe = vec![0; 4];
        ispe.extend_from_slice(&4032u32.to_be_bytes());
        ispe.extend_from_slice(&3024u32.to_be_bytes());
        let ipco = bx(b"ipco", &concat(&[bx(b"ispe", &ispe), bx(b"irot", &[3])]));
        // Version 0, flags 0; one entry: item 1, two properties: 1 and 2.
        let mut ipma = vec![0, 0, 0, 0, 0, 0, 0, 1];
        ipma.extend_from_slice(&1u16.to_be_bytes());
        ipma.extend_from_slice(&[2, 0x81, 0x02]);
        let iprp = bx(b"iprp", &concat(&[ipco, bx(b"ipma", &ipma)]));
        let mut meta = vec![0; 4];
        meta.extend_from_slice(&concat(&[bx(b"pitm", &pitm), iprp]));
        let file = concat(&[bx(b"ftyp", b"heic\0\0\0\0mif1heic"), bx(b"meta", &meta)]);
        assert_eq!(read_heif_size(&mut Cursor::new(file)).unwrap(), Some((3024, 4032)));
    }

    fn mdhd(timescale: u32, duration: u32) -> Vec<u8> {
        let mut body = vec![0; 4];
        body.extend_from_slice(&[0; 8]);
        body.extend_from_slice(&timescale.to_be_bytes());
        body.extend_from_slice(&duration.to_be_bytes());
        body.extend_from_slice(&[0; 4]);
        bx(b"mdhd", &body)
    }

    fn handler(kind: &[u8; 4]) -> Vec<u8> {
        let mut body = vec![0; 8];
        body.extend_from_slice(kind);
        body.extend_from_slice(&[0; 12]);
        bx(b"hdlr", &body)
    }

    /// A sample description of one entry.
    fn stsd(entry: Vec<u8>) -> Vec<u8> {
        let mut body = vec![0; 4];
        body.extend_from_slice(&1u32.to_be_bytes());
        body.extend_from_slice(&entry);
        bx(b"stsd", &body)
    }

    fn stts(entries: &[(u32, u32)]) -> Vec<u8> {
        let mut body = vec![0; 4];
        body.extend_from_slice(&u32::try_from(entries.len()).unwrap().to_be_bytes());
        for (count, delta) in entries {
            body.extend_from_slice(&count.to_be_bytes());
            body.extend_from_slice(&delta.to_be_bytes());
        }
        bx(b"stts", &body)
    }

    fn visual_entry(kind: &[u8; 4], width: u16, height: u16, children: &[Vec<u8>]) -> Vec<u8> {
        let mut body = vec![0; 24];
        body.extend_from_slice(&width.to_be_bytes());
        body.extend_from_slice(&height.to_be_bytes());
        body.extend_from_slice(&[0; 50]);
        body.extend_from_slice(&concat(children));
        bx(kind, &body)
    }

    fn audio_entry(kind: &[u8; 4], version: u16, channels: u16, rate: u32, children: &[Vec<u8>]) -> Vec<u8> {
        let mut body = vec![0; 8];
        body.extend_from_slice(&version.to_be_bytes());
        body.extend_from_slice(&[0; 6]);
        body.extend_from_slice(&channels.to_be_bytes());
        body.extend_from_slice(&16u16.to_be_bytes());
        body.extend_from_slice(&[0; 4]);
        body.extend_from_slice(&(rate << 16).to_be_bytes());
        if version == 1 {
            body.extend_from_slice(&[0; 16]);
        }
        body.extend_from_slice(&concat(children));
        bx(kind, &body)
    }

    /// An `esds` with its ES descriptor, decoder configuration and, where given, the decoder's own.
    fn esds(object_type: u8, specific: &[u8]) -> Vec<u8> {
        let mut config = vec![object_type, 0x15];
        config.extend_from_slice(&[0; 11]);
        if !specific.is_empty() {
            config.push(0x05);
            config.push(u8::try_from(specific.len()).unwrap());
            config.extend_from_slice(specific);
        }
        let mut es = vec![0, 1, 0, 0x04, u8::try_from(config.len()).unwrap()];
        es.extend_from_slice(&config);
        // The ES descriptor's length in four bytes, as some writers put it.
        let length = u8::try_from(es.len()).unwrap();
        let mut body = vec![0, 0, 0, 0, 0x03, 0x80, 0x80, 0x80, length];
        body.extend_from_slice(&es);
        bx(b"esds", &body)
    }

    fn track(handler_kind: &[u8; 4], tkhd_box: Vec<u8>, media: Vec<u8>, entry: Vec<u8>, times: Vec<u8>) -> Vec<u8> {
        // A table of sample sizes of 20 MB, more than one box is read, which the formats leave out.
        let sizes = bx(b"stsz", &vec![0; 20 * 1024 * 1024]);
        let stbl = bx(b"stbl", &concat(&[stsd(entry), times, sizes]));
        let minf = bx(b"minf", &stbl);
        bx(
            b"trak",
            &concat(&[tkhd_box, bx(b"mdia", &concat(&[media, handler(handler_kind), minf]))]),
        )
    }

    #[test]
    fn reads_the_tracks_formats() {
        let colr = bx(b"colr", &concat(&[b"nclx".to_vec(), vec![0, 9, 0, 16, 0, 9, 0]]));
        let video = track(
            b"vide",
            tkhd(1920, 1080, false),
            mdhd(30_000, 300_300),
            visual_entry(b"avc1", 1920, 1080, &[bx(b"avcC", &[1, 0x64, 0x00, 0x28, 0xFF]), colr]),
            stts(&[(300, 1001)]),
        );
        let sound = track(
            b"soun",
            tkhd(0, 0, false),
            mdhd(48_000, 480_000),
            audio_entry(b"mp4a", 0, 2, 48_000, &[esds(0x40, &[0x12, 0x10])]),
            stts(&[(469, 1024)]),
        );
        let moov = bx(b"moov", &concat(&[mvhd(0, 1000, 10_010), video, sound]));
        let file = concat(&[bx(b"ftyp", b"isom\0\0\0\0isom"), moov]);
        let tracks = read_tracks(&mut Cursor::new(file)).unwrap().unwrap();
        assert_eq!(tracks.duration_ms, Some(10_010));
        let video = tracks.video.unwrap();
        assert_eq!(video.entry, Some(*b"avc1"));
        assert_eq!(video.codec_string.as_deref(), Some("avc1.640028"));
        assert_eq!((video.width, video.height), (Some(1920), Some(1080)));
        assert_eq!(video.frame_rate, Some(29.97));
        assert_eq!(video.bit_depth, Some(8));
        assert!(video.hdr);
        let audio = tracks.audio.unwrap();
        assert_eq!(&audio.entry, b"mp4a");
        assert_eq!((audio.object_type, audio.audio_object_type), (Some(0x40), Some(2)));
        assert_eq!((audio.channels, audio.sample_rate), (Some(2), Some(48_000)));
    }

    #[test]
    fn reads_hevc_dolby_vision_and_a_quicktime_sound() {
        // Main 10, the general profile 2 compatible, constraints B0, level 5.1, 10 bits.
        let mut hvcc = vec![
            1, 0x02, 0x20, 0, 0, 0, 0xB0, 0, 0, 0, 0, 0, 153, 0xF0, 0, 0xFC, 0xFD, 0xFA, 0xFA,
        ];
        hvcc.extend_from_slice(&[0; 4]);
        let video = track(
            b"vide",
            tkhd(3840, 2160, true),
            mdhd(600, 25_200),
            visual_entry(
                b"hvc1",
                3840,
                2160,
                &[bx(b"hvcC", &hvcc), bx(b"dvvC", &[1, 0, 0x10, 0x35])],
            ),
            stts(&[(1, 10), (2518, 10)]),
        );
        // QuickTime's sound description version 1, the `esds` in its `wave`: HE-AAC, mono, 44.1 kHz.
        let wave = bx(
            b"wave",
            &concat(&[bx(b"frma", b"mp4a"), esds(0x40, &[0x2B, 0x8A, 0x08])]),
        );
        let sound = track(
            b"soun",
            tkhd(0, 0, false),
            mdhd(44_100, 0),
            audio_entry(b"mp4a", 1, 1, 44_100, &[wave]),
            stts(&[]),
        );
        let moov = bx(b"moov", &concat(&[mvhd(0, 600, 0), video, sound]));
        let file = concat(&[bx(b"ftyp", b"qt  \0\0\0\0qt  "), moov]);
        let tracks = read_tracks(&mut Cursor::new(file)).unwrap().unwrap();
        // No length in the movie header: the video track's.
        assert_eq!(tracks.duration_ms, Some(42_000));
        let video = tracks.video.unwrap();
        assert_eq!(video.codec_string.as_deref(), Some("hvc1.2.4.L153.B0"));
        assert_eq!(video.bit_depth, Some(10));
        // Turned a quarter: as displayed.
        assert_eq!((video.width, video.height), (Some(2160), Some(3840)));
        assert_eq!(video.frame_rate, Some(60.0));
        assert!(video.hdr);
        let audio = tracks.audio.unwrap();
        assert_eq!((audio.object_type, audio.audio_object_type), (Some(0x40), Some(5)));
        assert_eq!((audio.channels, audio.sample_rate), (Some(1), Some(44_100)));
    }

    #[test]
    fn reads_av1_and_vp9_configurations() {
        let av1 = parse_visual_entry(
            *b"av01",
            &visual_entry(b"av01", 0, 0, &[bx(b"av1C", &[0x81, 0x08, 0x40, 0])])[8..],
        );
        assert_eq!(av1.codec_string.as_deref(), Some("av01.0.08M.10"));
        assert_eq!(av1.bit_depth, Some(10));
        let vp9 = parse_visual_entry(
            *b"vp09",
            &visual_entry(b"vp09", 0, 0, &[bx(b"vpcC", &[1, 0, 0, 0, 0, 40, 0x80, 0])])[8..],
        );
        assert_eq!(vp9.codec_string.as_deref(), Some("vp09.00.40.08"));
    }

    #[test]
    fn parses_places_and_dates() {
        let location = parse_iso6709("-33.8688+151.2093/").unwrap();
        assert_eq!(
            (location.latitude, location.longitude, location.altitude_m),
            (-33.8688, 151.2093, None)
        );
        assert_eq!(parse_iso6709("+00.0000+000.0000/"), None);
        assert_eq!(parse_iso6709("nonsense"), None);
        assert!(parse_creation_date("2024-05-21T14:30:12+02:00").is_some());
        assert!(parse_creation_date("2024-05-21T14:30:12.123-0500").is_some());
        assert!(parse_creation_date("2024-05-21").is_none());
    }
}
