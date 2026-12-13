// Dates, numbers and plurals through Intl, in a locale made of the UI's language and Windows' region (de-CH writes
// 18’207, de-DE 18.207). The core hands over ISO dates and plain numbers; this is where they become text.

export type Language = "en" | "de" | "it";

export const LANGUAGES: readonly Language[] = ["en", "de", "it"];

/** A day `2026-11-28`, or the wall-clock time where an item was taken, `2026-11-28T16:42:07`. */
type LocalDate = string;

export interface Formatter {
  readonly language: Language;
  readonly locale: string;
  /** 18,207 */
  number(value: number): string;
  /** 1.8 with at most the given fraction digits. */
  decimal(value: number, maximumFractionDigits: number, minimumFractionDigits?: number): string;
  plural(value: number): Intl.LDMLPluralRule;
  /** 0.68 → 68% */
  percent(fraction: number): string;
  /** 9.8 MB, in Windows' 1,024 steps. */
  bytes(bytes: number): string;
  meters(value: number): string;
  millimeters(value: number): string;
  seconds(value: number): string;
  /** 0:42, 1:05:12 */
  duration(milliseconds: number): string;
  /** The first letter in capitals, for a heading. */
  capitalize(text: string): string;
  /** Saturday 28 November, as a sentence writes it (Italian: sabato 28 novembre). */
  day(day: LocalDate): string;
  /** The same with the year when it is not the current one. */
  dayInSentence(day: LocalDate, currentYear: number): string;
  /** Saturday 28 November, for a heading. */
  dayHeading(day: LocalDate): string;
  /** November 2026, for a heading. */
  monthHeading(month: string): string;
  /** November 2026, as a sentence writes it (Italian: novembre 2026). */
  month(month: string): string;
  /** 28 November 2026 */
  dateLong(day: LocalDate): string;
  /** 27–28 November 2026 */
  dayRange(first: LocalDate, last: LocalDate): string;
  /** Nov 2026; Jan – Nov 2026; 2023 – 2026 */
  span(first: LocalDate | null, last: LocalDate | null): string | null;
  /** Saturday 28 November 2026 */
  fullDate(local: LocalDate): string;
  /** A wall clock with its day, short: 28 Nov 2026, 16:42 */
  dateTime(local: LocalDate): string;
  /** 16:42 (4:42 PM in en-US) */
  time(local: LocalDate): string;
  /** 16:42:07 */
  timeWithSeconds(local: LocalDate): string;
  /** 16:42 from the minute of the day. */
  minuteOfDay(minute: number): string;
  /** An RFC 3339 instant in this PC's time zone: 28 Nov 2026, 16:42 */
  instant(iso: string): string;
  /** An RFC 3339 instant's time of day in this PC's time zone, with its day unless it is today: 16:42; 27 Nov, 16:42 */
  instantTime(iso: string): string;
  year(year: number): string;
  /** UTC+01:00 */
  utcOffset(minutes: number): string;
  /** The name of a language in this language: German, Deutsch, tedesco. */
  languageName(language: Language): string;
  /** The month names a search should find for a span of days, in this language. */
  monthWords(first: LocalDate, last: LocalDate): string;
  /** 12 photos, 2 videos and 3 files */
  list(parts: readonly string[]): string;
  /** When an instant was, for what arrived: today, 16:42; yesterday, 08:15; Thursday 26 November, 19:10. */
  when(iso: string): string;
  /** The twelve months' names in this language, long (November) and short (Nov), for a search to read. */
  monthNames(): { long: string[]; short: string[] };
  /** The days of the week, short, Monday first: Mon … Sun */
  weekdayNames(): string[];
}

const REGION_DEFAULTS: Record<Language, string> = { en: "GB", de: "DE", it: "IT" };

/** The language's words with the region's formats: `de` on a Swiss PC is `de-CH`. */
export function buildLocale(language: Language, regionLocale: string): string {
  let region: string | undefined;
  try {
    region = new Intl.Locale(regionLocale).maximize().region;
  } catch {
    region = undefined;
  }
  try {
    return new Intl.Locale(language, { region: region ?? REGION_DEFAULTS[language] }).toString();
  } catch {
    return `${language}-${REGION_DEFAULTS[language]}`;
  }
}

/** `Same as Windows`: the first of Windows' display languages that Shoebox speaks, else English. */
export function resolveLanguage(choice: string, uiLanguages: readonly string[]): Language {
  if (choice === "en" || choice === "de" || choice === "it") {
    return choice;
  }
  for (const tag of uiLanguages) {
    const primary = tag.split(/[-_]/)[0]?.toLowerCase();
    if (primary === "en" || primary === "de" || primary === "it") {
      return primary;
    }
  }
  return "en";
}

function parseLocal(value: LocalDate): Date {
  const match = /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2})(?::(\d{2}))?)?/.exec(value);
  if (!match) {
    return new Date(Number.NaN);
  }
  const [, year, month, day, hour, minute, second] = match;
  return new Date(
    Date.UTC(Number(year), Number(month) - 1, Number(day), Number(hour ?? 0), Number(minute ?? 0), Number(second ?? 0)),
  );
}

function monthsBetween(first: Date, last: Date): number {
  return (last.getUTCFullYear() - first.getUTCFullYear()) * 12 + last.getUTCMonth() - first.getUTCMonth();
}

/** The start of an instant's day on this PC's clock, in ms. */
function startOfDay(moment: Date): number {
  return new Date(moment.getFullYear(), moment.getMonth(), moment.getDate()).getTime();
}

export function createFormatter(language: Language, locale: string): Formatter {
  const utc = { timeZone: "UTC" } as const;
  const numberFormat = new Intl.NumberFormat(locale);
  const pluralRules = new Intl.PluralRules(locale);
  const percentFormat = new Intl.NumberFormat(locale, { style: "percent", maximumFractionDigits: 0 });
  const decimalFormats = new Map<string, Intl.NumberFormat>();
  const unitFormats = new Map<string, Intl.NumberFormat>();
  const dayFormat = new Intl.DateTimeFormat(locale, { ...utc, weekday: "long", day: "numeric", month: "long" });
  const dayYearFormat = new Intl.DateTimeFormat(locale, {
    ...utc,
    weekday: "long",
    day: "numeric",
    month: "long",
    year: "numeric",
  });
  const monthFormat = new Intl.DateTimeFormat(locale, { ...utc, month: "long", year: "numeric" });
  const monthNameFormat = new Intl.DateTimeFormat(locale, { ...utc, month: "long" });
  const monthShortNameFormat = new Intl.DateTimeFormat(locale, { ...utc, month: "short" });
  const shortMonthFormat = new Intl.DateTimeFormat(locale, { ...utc, month: "short", year: "numeric" });
  const yearFormat = new Intl.DateTimeFormat(locale, { ...utc, year: "numeric" });
  const dateLongFormat = new Intl.DateTimeFormat(locale, { ...utc, day: "numeric", month: "long", year: "numeric" });
  const fullDateFormat = new Intl.DateTimeFormat(locale, { ...utc, dateStyle: "full" });
  const timeFormat = new Intl.DateTimeFormat(locale, { ...utc, timeStyle: "short" });
  const dateTimeFormat = new Intl.DateTimeFormat(locale, { ...utc, dateStyle: "medium", timeStyle: "short" });
  const timeSecondsFormat = new Intl.DateTimeFormat(locale, { ...utc, timeStyle: "medium" });
  const instantFormat = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" });
  const clockFormat = new Intl.DateTimeFormat(locale, { timeStyle: "short" });
  const dayClockFormat = new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });
  const twoDigits = new Intl.NumberFormat(locale, { minimumIntegerDigits: 2, useGrouping: false });
  const languageNames = new Intl.DisplayNames([locale], { type: "language" });
  const listFormat = new Intl.ListFormat(locale, { type: "conjunction" });
  const relativeDays = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  const localDayFormat = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long" });
  const localDayYearFormat = new Intl.DateTimeFormat(locale, {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: "numeric",
  });

  const capitalize = (text: string) => (text ? text.charAt(0).toLocaleUpperCase(locale) + text.slice(1) : text);

  const decimal = (value: number, maximumFractionDigits: number, minimumFractionDigits = 0) => {
    const key = `${minimumFractionDigits}:${maximumFractionDigits}`;
    let format = decimalFormats.get(key);
    if (!format) {
      format = new Intl.NumberFormat(locale, { minimumFractionDigits, maximumFractionDigits });
      decimalFormats.set(key, format);
    }
    return format.format(value);
  };

  const unit = (value: number, name: string, maximumFractionDigits: number) => {
    const key = `${name}:${maximumFractionDigits}`;
    let format = unitFormats.get(key);
    if (!format) {
      format = new Intl.NumberFormat(locale, { style: "unit", unit: name, maximumFractionDigits });
      unitFormats.set(key, format);
    }
    return format.format(value);
  };

  return {
    language,
    locale,
    number: (value) => numberFormat.format(value),
    decimal,
    plural: (value) => pluralRules.select(value),
    percent: (fraction) => percentFormat.format(fraction),
    bytes: (bytes) => {
      const units = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"] as const;
      let value = bytes;
      let index = 0;
      while (value >= 1024 && index < units.length - 1) {
        value /= 1024;
        index += 1;
      }
      return unit(value, units[index]!, index === 0 || value >= 100 ? 0 : 1);
    },
    meters: (value) => unit(value, "meter", 0),
    millimeters: (value) => unit(value, "millimeter", 1),
    seconds: (value) => unit(value, "second", 1),
    duration: (milliseconds) => {
      const total = Math.max(0, Math.round(milliseconds / 1000));
      const hours = Math.floor(total / 3600);
      const minutes = Math.floor((total % 3600) / 60);
      const seconds = total % 60;
      const tail = `${twoDigits.format(seconds)}`;
      return hours > 0 ? `${hours}:${twoDigits.format(minutes)}:${tail}` : `${minutes}:${tail}`;
    },
    capitalize,
    day: (day) => dayFormat.format(parseLocal(day)),
    dayInSentence: (day, currentYear) => {
      const date = parseLocal(day);
      return date.getUTCFullYear() === currentYear ? dayFormat.format(date) : dayYearFormat.format(date);
    },
    dayHeading: (day) => capitalize(dayFormat.format(parseLocal(day))),
    monthHeading: (month) => capitalize(monthFormat.format(parseLocal(`${month.slice(0, 7)}-01`))),
    month: (month) => monthFormat.format(parseLocal(`${month.slice(0, 7)}-01`)),
    dateLong: (day) => dateLongFormat.format(parseLocal(day)),
    dayRange: (first, last) => {
      const [from, to] = first <= last ? [first, last] : [last, first];
      return from === to
        ? dateLongFormat.format(parseLocal(from))
        : dateLongFormat.formatRange(parseLocal(from), parseLocal(to));
    },
    span: (first, last) => {
      if (!first && !last) {
        return null;
      }
      const from = parseLocal((first ?? last)!);
      const to = parseLocal((last ?? first)!);
      const [start, end] = from <= to ? [from, to] : [to, from];
      const months = monthsBetween(start, end);
      if (months === 0) {
        return shortMonthFormat.format(start);
      }
      if (months < 12) {
        return shortMonthFormat.formatRange(start, end);
      }
      return start.getUTCFullYear() === end.getUTCFullYear()
        ? yearFormat.format(start)
        : yearFormat.formatRange(start, end);
    },
    fullDate: (local) => capitalize(fullDateFormat.format(parseLocal(local))),
    dateTime: (local) => dateTimeFormat.format(parseLocal(local)),
    time: (local) => timeFormat.format(parseLocal(local)),
    timeWithSeconds: (local) => timeSecondsFormat.format(parseLocal(local)),
    minuteOfDay: (minute) => timeFormat.format(new Date(Date.UTC(2000, 0, 1, Math.floor(minute / 60), minute % 60))),
    instant: (iso) => {
      const date = new Date(iso);
      return Number.isNaN(date.getTime()) ? iso : instantFormat.format(date);
    },
    instantTime: (iso) => {
      const date = new Date(iso);
      if (Number.isNaN(date.getTime())) {
        return iso;
      }
      return date.toDateString() === new Date().toDateString() ? clockFormat.format(date) : dayClockFormat.format(date);
    },
    year: (year) => yearFormat.format(new Date(Date.UTC(year, 6, 1))),
    utcOffset: (minutes) => {
      const sign = minutes < 0 ? "−" : "+";
      const absolute = Math.abs(minutes);
      return `UTC${sign}${twoDigits.format(Math.floor(absolute / 60))}:${twoDigits.format(absolute % 60)}`;
    },
    languageName: (code) => capitalize(languageNames.of(code) ?? code),
    list: (parts) => listFormat.format(parts),
    when: (iso) => {
      const date = new Date(iso);
      if (Number.isNaN(date.getTime())) {
        return iso;
      }
      const days = Math.round((startOfDay(date) - startOfDay(new Date())) / 86_400_000);
      const day =
        days === 0 || days === -1
          ? relativeDays.format(days, "day")
          : date.getFullYear() === new Date().getFullYear()
            ? localDayFormat.format(date)
            : localDayYearFormat.format(date);
      return `${day}, ${clockFormat.format(date)}`;
    },
    weekdayNames: () => {
      const weekday = new Intl.DateTimeFormat(locale, { ...utc, weekday: "short" });
      // 23 November 2026 is a Monday.
      return Array.from({ length: 7 }, (_, index) => weekday.format(new Date(Date.UTC(2026, 10, 23 + index))));
    },
    monthNames: () => {
      const long: string[] = [];
      const short: string[] = [];
      for (let month = 0; month < 12; month += 1) {
        const date = new Date(Date.UTC(2026, month, 1));
        long.push(monthNameFormat.format(date));
        short.push(monthShortNameFormat.format(date));
      }
      return { long, short };
    },
    monthWords: (first, last) => {
      const [from, to] = first <= last ? [parseLocal(first), parseLocal(last)] : [parseLocal(last), parseLocal(first)];
      const words = new Set<string>();
      const months = monthsBetween(from, to);
      for (let year = from.getUTCFullYear(); year <= to.getUTCFullYear(); year += 1) {
        words.add(String(year));
      }
      if (months <= 36) {
        for (let index = 0; index <= months; index += 1) {
          const date = new Date(Date.UTC(from.getUTCFullYear(), from.getUTCMonth() + index, 1));
          words.add(monthFormat.format(date));
          words.add(shortMonthFormat.format(date));
          words.add(monthNameFormat.format(date));
          words.add(monthShortNameFormat.format(date));
        }
      }
      return [...words].join(" · ").replaceAll(".", "");
    },
  };
}
