//! The date taken: the one place its rules live (`docs/architecture.md`, *The date taken*). Every view reads the
//! result from the database (`taken_local`, `taken_day` and the rest) rather than working a date out again.
//!
//! The first rule that gives a date wins, and its source is kept with it:
//!
//! 1. EXIF `DateTimeOriginal`, with `OffsetTimeOriginal` and `SubSecTimeOriginal` where present.
//! 2. EXIF `DateTimeDigitized`, with `OffsetTimeDigitized` and `SubSecTimeDigitized`.
//! 3. A video's QuickTime `com.apple.quicktime.creationdate`, which carries its zone; else the `mvhd` creation time,
//!    UTC by the standard.
//! 4. A date in the file name: `IMG_20240521_143012`, `PXL_20240521_143012345`, `VID_20240521_143012`,
//!    `Screenshot_2024-05-21-14-30-12`, `IMG-20240521-WA0001` (WhatsApp, the day alone), `2024-05-21 14.30.12`.
//! 5. The file's modified time.
//!
//! A day is the calendar day of the wall clock where the item was taken. Where a date comes without its zone (EXIF
//! without an offset, a file name), its wall clock is taken as it is and the PC's zone gives the instant; where it
//! comes as an instant alone (`mvhd`, the modified time), the PC's zone gives the wall clock.

use std::sync::LazyLock;

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc};
use regex::Regex;

use crate::model::TakenSource;
use crate::time;

pub(crate) mod change;
pub(crate) mod write;

/// The dates a file's metadata holds, before the rules choose.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Found {
    pub exif_original: Option<ExifDate>,
    pub exif_digitized: Option<ExifDate>,
    pub quicktime_creation_date: Option<DateTime<FixedOffset>>,
    pub movie_header: Option<DateTime<Utc>>,
}

/// An EXIF date: its wall clock, with the sub-seconds, and its zone's offset where the file says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ExifDate {
    pub wall_clock: NaiveDateTime,
    pub offset_minutes: Option<i32>,
}

/// The date taken, as the database keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Taken {
    /// The wall clock where it was taken.
    pub wall_clock: NaiveDateTime,
    pub offset_minutes: Option<i32>,
    pub utc_ms: i64,
    pub source: TakenSource,
}

impl Taken {
    /// `2026-11-28T16:42:07`.
    pub(crate) fn local_text(&self) -> String {
        self.wall_clock.format("%Y-%m-%dT%H:%M:%S").to_string()
    }

    pub(crate) fn local_ms(&self) -> i64 {
        time::wall_clock_ms(self.wall_clock)
    }

    /// `2026-11-28`.
    pub(crate) fn day_text(&self) -> String {
        self.wall_clock.format("%Y-%m-%d").to_string()
    }
}

/// Applies the rules.
pub(crate) fn decide(found: &Found, file_name: &str, modified_ms: i64) -> Taken {
    if let Some(date) = found.exif_original {
        return from_exif(date, TakenSource::ExifOriginal);
    }
    if let Some(date) = found.exif_digitized {
        return from_exif(date, TakenSource::ExifDigitized);
    }
    if let Some(date) = found.quicktime_creation_date
        && plausible(date.naive_local())
    {
        return Taken {
            wall_clock: date.naive_local(),
            offset_minutes: Some(date.offset().local_minus_utc() / 60),
            utc_ms: date.timestamp_millis(),
            source: TakenSource::QuickTimeCreationDate,
        };
    }
    if let Some(date) = found.movie_header
        && plausible(date.naive_utc())
    {
        let utc_ms = date.timestamp_millis();
        return Taken {
            wall_clock: time::local_wall_clock(utc_ms),
            offset_minutes: None,
            utc_ms,
            source: TakenSource::QuickTimeMovieHeader,
        };
    }
    if let Some(from_name) = from_file_name(file_name) {
        let wall_clock = match from_name {
            FromName::DateTime(wall_clock) => wall_clock,
            // The day alone: the modified time's time of day when it falls on that day, else the day's start.
            FromName::Day(day) => {
                let modified = time::local_wall_clock(modified_ms);
                if modified.date() == day {
                    modified
                } else {
                    day.and_time(NaiveTime::MIN)
                }
            }
        };
        return Taken {
            wall_clock,
            offset_minutes: None,
            utc_ms: time::instant_of_local(wall_clock),
            source: TakenSource::FileName,
        };
    }
    Taken {
        wall_clock: time::local_wall_clock(modified_ms),
        offset_minutes: None,
        utc_ms: modified_ms,
        source: TakenSource::FileModified,
    }
}

fn from_exif(date: ExifDate, source: TakenSource) -> Taken {
    let utc_ms = match date.offset_minutes {
        Some(offset) => time::wall_clock_ms(date.wall_clock) - i64::from(offset) * 60_000,
        None => time::instant_of_local(date.wall_clock),
    };
    Taken {
        wall_clock: date.wall_clock,
        offset_minutes: date.offset_minutes,
        utc_ms,
        source,
    }
}

/// An EXIF date from its parts: the date and time (`2024:05:21 14:30:12`, read by `nom-exif`), the offset
/// (`+02:00`) and the sub-seconds (`123`, the digits after the decimal point). `None` for a date no camera took.
pub(crate) fn exif_date(
    wall_clock: NaiveDateTime,
    offset: Option<&str>,
    sub_seconds: Option<&str>,
) -> Option<ExifDate> {
    if !plausible(wall_clock) {
        return None;
    }
    let wall_clock = match sub_seconds.and_then(parse_sub_seconds) {
        Some(ms) => wall_clock.with_nanosecond(ms * 1_000_000).unwrap_or(wall_clock),
        None => wall_clock,
    };
    Some(ExifDate {
        wall_clock,
        offset_minutes: offset.and_then(parse_offset),
    })
}

/// Years a photo or video can be from.
pub(crate) fn plausible(wall_clock: NaiveDateTime) -> bool {
    (1900..=2200).contains(&wall_clock.year())
}

/// `+02:00`, `-05:30`, `+0100`; `None` for anything else, which EXIF writes as `   :  ` when it does not know.
pub(crate) fn parse_offset(text: &str) -> Option<i32> {
    let text = text.trim().trim_end_matches(char::from(0));
    let (sign, rest) = match text.chars().next()? {
        '+' => (1, &text[1..]),
        '-' => (-1, &text[1..]),
        _ => return None,
    };
    let digits: String = rest.chars().filter(|c| *c != ':').collect();
    if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let hours: i32 = digits[..2].parse().ok()?;
    let minutes: i32 = digits[2..].parse().ok()?;
    if hours > 14 || minutes >= 60 {
        return None;
    }
    Some(sign * (hours * 60 + minutes))
}

/// The digits after the decimal point, as milliseconds: `5` is 500, `123456` is 123.
fn parse_sub_seconds(text: &str) -> Option<u32> {
    let digits = text.trim().trim_end_matches(char::from(0)).trim();
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut padded: String = digits.chars().take(3).collect();
    while padded.len() < 3 {
        padded.push('0');
    }
    padded.parse().ok()
}

/// What a file name tells of the date taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FromName {
    DateTime(NaiveDateTime),
    Day(NaiveDate),
}

/// `IMG_20240521_143012`, `PXL_20240521_143012345`, `VID_20240521_143012`, `20240521_143012`,
/// `Screenshot_20240521-143012`: eight digits of the date, `_` or `-`, six of the time and perhaps milliseconds.
static COMPACT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^0-9])((?:19|20)[0-9]{6})[_-]([0-9]{6})([0-9]{3})?(?:[^0-9]|$)").expect("a valid pattern")
});

/// `Screenshot_2024-05-21-14-30-12`, `2024-05-21 14.30.12`, `Screenshot 2024-05-21 at 14.30.12`,
/// `Screenshot 2024-05-21 143012`.
static SEPARATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:^|[^0-9])((?:19|20)[0-9]{2})-([0-9]{2})-([0-9]{2})(?:[ _T-]| at )([0-9]{2})[.:_-]?([0-9]{2})[.:_-]?([0-9]{2})(?:[^0-9]|$)",
    )
    .expect("a valid pattern")
});

/// WhatsApp's `IMG-20240521-WA0001`: the day alone.
static WHATSAPP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^0-9a-z])(?:IMG|VID|AUD|PTT|STK)-((?:19|20)[0-9]{6})-WA[0-9]+").expect("a valid pattern")
});

pub(crate) fn from_file_name(name: &str) -> Option<FromName> {
    if let Some(captures) = COMPACT.captures(name) {
        let day = parse_compact_day(&captures[1]);
        let time_of_day = &captures[2];
        let ms = captures.get(3).map_or(Some(0), |ms| ms.as_str().parse::<u32>().ok());
        if let (Some(day), Some(ms)) = (day, ms)
            && let Some(time_of_day) = parse_time(&time_of_day[..2], &time_of_day[2..4], &time_of_day[4..], ms)
        {
            return Some(FromName::DateTime(day.and_time(time_of_day)));
        }
    }
    if let Some(captures) = SEPARATED.captures(name)
        && let Some(day) = parse_day(&captures[1], &captures[2], &captures[3])
        && let Some(time_of_day) = parse_time(&captures[4], &captures[5], &captures[6], 0)
    {
        return Some(FromName::DateTime(day.and_time(time_of_day)));
    }
    if let Some(captures) = WHATSAPP.captures(name)
        && let Some(day) = parse_compact_day(&captures[1])
    {
        return Some(FromName::Day(day));
    }
    None
}

fn parse_compact_day(digits: &str) -> Option<NaiveDate> {
    parse_day(&digits[..4], &digits[4..6], &digits[6..8])
}

fn parse_day(year: &str, month: &str, day: &str) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?)
}

fn parse_time(hours: &str, minutes: &str, seconds: &str, ms: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_milli_opt(hours.parse().ok()?, minutes.parse().ok()?, seconds.parse().ok()?, ms)
}

/// The source as the database keeps it, by the name the UI knows it by.
pub(crate) fn source_code(source: TakenSource) -> &'static str {
    match source {
        TakenSource::ExifOriginal => "exifOriginal",
        TakenSource::ExifDigitized => "exifDigitized",
        TakenSource::QuickTimeCreationDate => "quickTimeCreationDate",
        TakenSource::QuickTimeMovieHeader => "quickTimeMovieHeader",
        TakenSource::FileName => "fileName",
        TakenSource::FileModified => "fileModified",
        TakenSource::Shoebox => "shoebox",
    }
}

pub(crate) fn source_from_code(code: &str) -> TakenSource {
    match code {
        "exifOriginal" => TakenSource::ExifOriginal,
        "exifDigitized" => TakenSource::ExifDigitized,
        "quickTimeCreationDate" => TakenSource::QuickTimeCreationDate,
        "quickTimeMovieHeader" => TakenSource::QuickTimeMovieHeader,
        "fileName" => TakenSource::FileName,
        "shoebox" => TakenSource::Shoebox,
        _ => TakenSource::FileModified,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").unwrap()
    }

    fn exif(text: &str, offset: Option<&str>) -> Option<ExifDate> {
        exif_date(at(text), offset, None)
    }

    #[test]
    fn exif_original_comes_first_with_its_offset() {
        let found = Found {
            exif_original: exif("2024-05-21T14:30:12", Some("+02:00")),
            exif_digitized: exif("2024-05-22T10:00:00", None),
            movie_header: Some(at("2020-01-01T00:00:00").and_utc()),
            ..Found::default()
        };
        let taken = decide(&found, "IMG_20230101_101010.jpg", 0);
        assert_eq!(taken.source, TakenSource::ExifOriginal);
        assert_eq!(taken.local_text(), "2024-05-21T14:30:12");
        assert_eq!(taken.day_text(), "2024-05-21");
        assert_eq!(taken.offset_minutes, Some(120));
        assert_eq!(taken.utc_ms, at("2024-05-21T12:30:12").and_utc().timestamp_millis());
    }

    #[test]
    fn an_evening_in_new_york_stays_on_its_day() {
        let found = Found {
            exif_original: exif("2024-05-21T22:30:00", Some("-04:00")),
            ..Found::default()
        };
        let taken = decide(&found, "a.jpg", 0);
        assert_eq!(taken.day_text(), "2024-05-21");
        assert_eq!(taken.utc_ms, at("2024-05-22T02:30:00").and_utc().timestamp_millis());
    }

    #[test]
    fn sub_seconds_order_a_burst() {
        let date = exif_date(at("2024-05-21T14:30:12"), None, Some("045")).unwrap();
        assert_eq!(date.wall_clock, at("2024-05-21T14:30:12.045"));
        assert_eq!(
            exif_date(at("2024-05-21T14:30:12"), None, Some("5"))
                .unwrap()
                .wall_clock,
            at("2024-05-21T14:30:12.5")
        );
        let taken = decide(
            &Found {
                exif_original: Some(date),
                ..Found::default()
            },
            "a.jpg",
            0,
        );
        assert_eq!(taken.local_text(), "2024-05-21T14:30:12");
        assert_eq!(taken.local_ms() % 1000, 45);
    }

    #[test]
    fn exif_digitized_when_original_is_missing() {
        let found = Found {
            exif_digitized: exif("2024-05-22T10:00:00", None),
            ..Found::default()
        };
        let taken = decide(&found, "a.jpg", 0);
        assert_eq!(taken.source, TakenSource::ExifDigitized);
        assert_eq!(taken.offset_minutes, None);
        assert_eq!(taken.utc_ms, time::instant_of_local(at("2024-05-22T10:00:00")));
    }

    #[test]
    fn a_date_no_camera_took_is_no_date() {
        assert_eq!(exif_date(at("1601-01-01T00:00:00"), None, None), None);
    }

    #[test]
    fn quicktime_creation_date_keeps_its_zone() {
        let found = Found {
            quicktime_creation_date: crate::bmff::parse_creation_date("2024-05-21T14:30:12+0200"),
            movie_header: Some(at("2024-05-21T12:30:13").and_utc()),
            ..Found::default()
        };
        let taken = decide(&found, "IMG_0001.MOV", 0);
        assert_eq!(taken.source, TakenSource::QuickTimeCreationDate);
        assert_eq!(taken.local_text(), "2024-05-21T14:30:12");
        assert_eq!(taken.offset_minutes, Some(120));
    }

    #[test]
    fn the_movie_header_is_utc_shown_in_the_pcs_zone() {
        let utc = at("2024-05-21T12:30:13").and_utc();
        let found = Found {
            movie_header: Some(utc),
            ..Found::default()
        };
        let taken = decide(&found, "VID_20200101_000000.mp4", 0);
        assert_eq!(taken.source, TakenSource::QuickTimeMovieHeader);
        assert_eq!(taken.utc_ms, utc.timestamp_millis());
        assert_eq!(taken.wall_clock, time::local_wall_clock(utc.timestamp_millis()));
        assert_eq!(taken.offset_minutes, None);
    }

    #[test]
    fn dates_in_file_names() {
        let cases = [
            ("IMG_20240521_143012.jpg", "2024-05-21T14:30:12"),
            ("IMG_20240521_143012_1.jpg", "2024-05-21T14:30:12"),
            ("PXL_20240521_143012345.jpg", "2024-05-21T14:30:12.345"),
            ("PXL_20240521_143012345.MP.jpg", "2024-05-21T14:30:12.345"),
            ("VID_20240521_143012.mp4", "2024-05-21T14:30:12"),
            ("20240521_143012.jpg", "2024-05-21T14:30:12"),
            ("Screenshot_20240521-143012.png", "2024-05-21T14:30:12"),
            ("Screenshot_2024-05-21-14-30-12.png", "2024-05-21T14:30:12"),
            ("2024-05-21 14.30.12.jpg", "2024-05-21T14:30:12"),
            ("Screenshot 2024-05-21 at 14.30.12.png", "2024-05-21T14:30:12"),
            ("Screenshot 2024-05-21 143012.png", "2024-05-21T14:30:12"),
        ];
        for (name, expected) in cases {
            assert_eq!(from_file_name(name), Some(FromName::DateTime(at(expected))), "{name}");
        }
        assert_eq!(
            from_file_name("IMG-20240521-WA0001.jpg"),
            Some(FromName::Day(NaiveDate::from_ymd_opt(2024, 5, 21).unwrap()))
        );
        for name in [
            "IMG_0001.JPG",
            "IMG_20241341_143012.jpg",
            "DSC_12345678_123456.jpg",
            "photo.jpg",
            "120240521_143012.jpg",
        ] {
            assert_eq!(from_file_name(name), None, "{name}");
        }
    }

    #[test]
    fn a_file_name_comes_before_the_modified_time() {
        let taken = decide(&Found::default(), "IMG_20240521_143012.jpg", 0);
        assert_eq!(taken.source, TakenSource::FileName);
        assert_eq!(taken.local_text(), "2024-05-21T14:30:12");
        assert_eq!(taken.utc_ms, time::instant_of_local(at("2024-05-21T14:30:12")));
    }

    #[test]
    fn whatsapp_takes_the_time_of_day_from_the_modified_time_on_its_day() {
        let same_day = time::instant_of_local(at("2024-05-21T18:05:00"));
        let taken = decide(&Found::default(), "IMG-20240521-WA0007.jpg", same_day);
        assert_eq!(taken.local_text(), "2024-05-21T18:05:00");
        let later = time::instant_of_local(at("2025-01-02T09:00:00"));
        let taken = decide(&Found::default(), "IMG-20240521-WA0007.jpg", later);
        assert_eq!(taken.local_text(), "2024-05-21T00:00:00");
        assert_eq!(taken.source, TakenSource::FileName);
    }

    #[test]
    fn the_modified_time_when_nothing_else_tells() {
        let modified = at("2024-05-21T12:30:13").and_utc().timestamp_millis();
        let taken = decide(&Found::default(), "holiday.png", modified);
        assert_eq!(taken.source, TakenSource::FileModified);
        assert_eq!(taken.utc_ms, modified);
        assert_eq!(taken.wall_clock, time::local_wall_clock(modified));
    }

    #[test]
    fn parses_offsets() {
        assert_eq!(parse_offset("+02:00"), Some(120));
        assert_eq!(parse_offset("-05:30"), Some(-330));
        assert_eq!(parse_offset("+0100"), Some(60));
        assert_eq!(parse_offset("   :  "), None);
        assert_eq!(parse_offset(""), None);
        assert_eq!(parse_offset("+25:00"), None);
    }

    #[test]
    fn source_codes_go_both_ways() {
        for source in [
            TakenSource::ExifOriginal,
            TakenSource::ExifDigitized,
            TakenSource::QuickTimeCreationDate,
            TakenSource::QuickTimeMovieHeader,
            TakenSource::FileName,
            TakenSource::FileModified,
            TakenSource::Shoebox,
        ] {
            assert_eq!(source_from_code(source_code(source)), source);
            assert_eq!(serde_json::to_value(source).unwrap(), source_code(source));
        }
    }
}
