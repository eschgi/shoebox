// The date taken as the dialog and the details change it: wall-clock times as the core keeps them
// (`2026-11-28T16:42:07`), moved and set the way the core does (`core/src/taken/change.rs`), a day typed in the order
// of the language and region, and the days of a month for the app's own calendar.

import type { TakenChange } from "../api/types";

/** `2026-11-28T16:42:07`: a wall clock, read as if it were UTC so that it carries no zone. */
export type Local = string;
/** `2026-11-28`. */
export type Day = string;

const pad = (value: number, length = 2) => String(value).padStart(length, "0");

/** The wall clock as milliseconds, read as UTC. */
export function localMs(local: Local): number {
  const [day = "", time = "00:00:00"] = local.split("T");
  const [year, month, date] = day.split("-").map(Number);
  const [hours = 0, minutes = 0, seconds = 0] = time.split(":").map(Number);
  return Date.UTC(year ?? 1970, (month ?? 1) - 1, date ?? 1, hours, minutes, Math.floor(seconds));
}

/** The wall clock of milliseconds read as UTC, to the second. */
export function localOf(ms: number): Local {
  const date = new Date(ms);
  return (
    `${pad(date.getUTCFullYear(), 4)}-${pad(date.getUTCMonth() + 1)}-${pad(date.getUTCDate())}` +
    `T${pad(date.getUTCHours())}:${pad(date.getUTCMinutes())}:${pad(date.getUTCSeconds())}`
  );
}

export function dayOf(local: Local): Day {
  return local.slice(0, 10);
}

/** `16:42` of a wall clock. */
export function timeOf(local: Local): string {
  return local.slice(11, 16);
}

export function secondsBetween(from: Local, to: Local): number {
  return Math.round((localMs(to) - localMs(from)) / 1000);
}

/** The years a photo or video can be from, as the core takes them. */
export function plausible(local: Local): boolean {
  const year = Number(local.slice(0, 4));
  return year >= 1900 && year <= 2200;
}

/** Where a change puts an item taken at `local`, as the core works it out. */
export function changed(change: TakenChange, local: Local): Local {
  if (change.kind === "shift") {
    return localOf(localMs(local) + change.seconds * 1000);
  }
  const time = change.time === null ? local.slice(11, 19) : change.time.length === 5 ? `${change.time}:00` : change.time;
  return `${change.date}T${time}`;
}

/** A span of seconds in days, hours, minutes and seconds, for the sentence that says how far items move. */
export function spanOf(seconds: number): { days: number; hours: number; minutes: number; seconds: number } {
  const total = Math.abs(seconds);
  return {
    days: Math.floor(total / 86_400),
    hours: Math.floor((total % 86_400) / 3600),
    minutes: Math.floor((total % 3600) / 60),
    seconds: total % 60,
  };
}

/** A time typed as `16:42`, `16.42`, `1642` or `9:5`: `16:42`, or null. */
export function parseTime(text: string): string | null {
  const trimmed = text.trim();
  const match = /^(\d{1,2})[:.]?(\d{2})$/.exec(trimmed) ?? /^(\d{1,2})[:.](\d)$/.exec(trimmed);
  if (!match) {
    return null;
  }
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  return hours < 24 && minutes < 60 ? `${pad(hours)}:${pad(minutes)}` : null;
}

/** How the region writes a day in digits: the order of its parts and what stands between them (`28/11/2026`). */
export interface DayPattern {
  order: readonly ("day" | "month" | "year")[];
  separator: string;
}

export function dayPattern(locale: string): DayPattern {
  const parts = new Intl.DateTimeFormat(locale, {
    timeZone: "UTC",
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  }).formatToParts(new Date(Date.UTC(2026, 10, 28)));
  const order = parts
    .map((part) => part.type)
    .filter((type): type is "day" | "month" | "year" => type === "day" || type === "month" || type === "year");
  const separator = parts.find((part) => part.type === "literal")?.value.trim() || "/";
  return order.length === 3 ? { order, separator } : { order: ["day", "month", "year"], separator: "/" };
}

/** A day written as the region writes it in digits. */
export function writeDay(day: Day, pattern: DayPattern): string {
  const [year, month, date] = day.split("-");
  const parts = { day: date ?? "", month: month ?? "", year: year ?? "" };
  return pattern.order.map((part) => parts[part]).join(pattern.separator);
}

/** A day typed in the region's order, with any separator: `28/11/2026`, `28.11.2026`, `28 11 2026`; null when it is
 *  none. */
export function readDay(text: string, pattern: DayPattern): Day | null {
  const numbers = text.trim().split(/[^0-9]+/).filter(Boolean);
  if (numbers.length !== 3) {
    return null;
  }
  const value = { day: 0, month: 0, year: 0 };
  pattern.order.forEach((part, index) => {
    value[part] = Number(numbers[index]);
  });
  if (String(numbers[pattern.order.indexOf("year")]).length !== 4) {
    return null;
  }
  const date = new Date(Date.UTC(value.year, value.month - 1, value.day));
  if (date.getUTCFullYear() !== value.year || date.getUTCMonth() !== value.month - 1 || date.getUTCDate() !== value.day) {
    return null;
  }
  return `${pad(value.year, 4)}-${pad(value.month)}-${pad(value.day)}`;
}

/** The six weeks a month's page shows, Monday first: each day, and whether it is of the month. */
export function monthGrid(year: number, month: number): { day: Day; inMonth: boolean }[] {
  const first = new Date(Date.UTC(year, month, 1));
  const back = (first.getUTCDay() + 6) % 7;
  const days: { day: Day; inMonth: boolean }[] = [];
  for (let index = 0; index < 42; index += 1) {
    const date = new Date(Date.UTC(year, month, 1 - back + index));
    days.push({
      day: `${pad(date.getUTCFullYear(), 4)}-${pad(date.getUTCMonth() + 1)}-${pad(date.getUTCDate())}`,
      inMonth: date.getUTCMonth() === month,
    });
  }
  return days;
}

/** Today on this PC's clock. */
export function today(): Day {
  const now = new Date();
  return `${pad(now.getFullYear(), 4)}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}
