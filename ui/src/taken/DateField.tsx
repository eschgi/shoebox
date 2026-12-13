// The app's own date and time fields (`docs/ui.md`: no picker the browser draws): a day typed in the region's order or
// chosen on a calendar of Shoebox's, Monday first, whose heading turns to the months of the year; and a time typed as
// 16:42.

import { CalendarDays, ChevronLeft, ChevronRight } from "lucide-react";
import { useMemo, useState } from "react";
import { Popover } from "../components/Popover";
import { useI18n } from "../i18n/i18n";
import { dayPattern, monthGrid, parseTime, readDay, today, writeDay, type Day } from "./dates";
import "./taken.css";

/** The months of a year, or a month's days. */
type View = { year: number; month: number; months: boolean };

function viewOf(day: Day | null): View {
  const shown = day ?? today();
  return { year: Number(shown.slice(0, 4)), month: Number(shown.slice(5, 7)) - 1, months: false };
}

export function Calendar({ value, onPick }: { value: Day | null; onPick(day: Day): void }) {
  const { t, f, locale } = useI18n();
  const [view, setView] = useState<View>(() => viewOf(value));
  const pattern = useMemo(() => dayPattern(locale), [locale]);
  const now = today();
  const step = (by: number) =>
    setView((current) =>
      current.months
        ? { ...current, year: current.year + by }
        : {
            ...current,
            year: current.year + Math.floor((current.month + by) / 12),
            month: (((current.month + by) % 12) + 12) % 12,
          },
    );
  const heading = view.months
    ? f.year(view.year)
    : f.monthHeading(`${String(view.year).padStart(4, "0")}-${String(view.month + 1).padStart(2, "0")}`);
  return (
    <div className="calendar">
      <div className="calendar-head">
        <button
          type="button"
          className="icon-btn icon-btn-sm"
          aria-label={view.months ? t.calendar.previousYear : t.calendar.previousMonth}
          title={view.months ? t.calendar.previousYear : t.calendar.previousMonth}
          onClick={() => step(-1)}
        >
          <ChevronLeft size={16} strokeWidth={2} aria-hidden />
        </button>
        <button
          type="button"
          className="calendar-heading"
          aria-label={view.months ? heading : `${heading} · ${t.calendar.chooseMonth}`}
          onClick={() => setView((current) => ({ ...current, months: !current.months }))}
        >
          {heading}
        </button>
        <button
          type="button"
          className="icon-btn icon-btn-sm"
          aria-label={view.months ? t.calendar.nextYear : t.calendar.nextMonth}
          title={view.months ? t.calendar.nextYear : t.calendar.nextMonth}
          onClick={() => step(1)}
        >
          <ChevronRight size={16} strokeWidth={2} aria-hidden />
        </button>
      </div>
      {view.months ? (
        <div className="calendar-months">
          {f.monthNames().short.map((name, month) => (
            <button
              key={name}
              type="button"
              className="calendar-month"
              aria-pressed={value !== null && Number(value.slice(0, 4)) === view.year && Number(value.slice(5, 7)) === month + 1}
              onClick={() => setView({ year: view.year, month, months: false })}
            >
              {name}
            </button>
          ))}
        </div>
      ) : (
        <div className="calendar-days" role="grid">
          {f.weekdayNames().map((name) => (
            <span key={name} className="calendar-weekday" aria-hidden>
              {name}
            </span>
          ))}
          {monthGrid(view.year, view.month).map(({ day, inMonth }) => (
            <button
              key={day}
              type="button"
              className="calendar-day"
              data-outside={!inMonth || undefined}
              data-today={day === now || undefined}
              aria-pressed={day === value}
              aria-label={f.fullDate(day)}
              onClick={() => onPick(day)}
            >
              {f.number(Number(day.slice(8, 10)))}
            </button>
          ))}
        </div>
      )}
      <div className="calendar-foot">
        <button type="button" className="btn btn-link" onClick={() => onPick(now)}>
          {t.calendar.today}
        </button>
        <span>{t.calendar.typeIt(writeDay("2026-11-28", pattern))}</span>
      </div>
    </div>
  );
}

/** A day: typed, or chosen on the calendar. `onChange` gets null while the text is no day. */
export function DateField({
  value,
  onChange,
  label,
}: {
  value: Day | null;
  onChange(day: Day | null): void;
  label: string;
}) {
  const { t, locale } = useI18n();
  const pattern = useMemo(() => dayPattern(locale), [locale]);
  const [text, setText] = useState(value ? writeDay(value, pattern) : "");
  const [open, setOpen] = useState(false);
  const [touched, setTouched] = useState(false);

  // A day given from outside (a reset) shows as typed, while the text that gave it stays as it was typed.
  const [given, setGiven] = useState(value);
  if (value !== given) {
    setGiven(value);
    if (value !== null && readDay(text, pattern) !== value) {
      setText(writeDay(value, pattern));
    }
  }

  const invalid = touched && readDay(text, pattern) === null;
  return (
    <Popover
      open={open}
      onClose={() => setOpen(false)}
      align="start"
      label={label}
      className="calendar-popover"
      trigger={
        <div className="field date-field" data-invalid={invalid || undefined}>
          <input
            type="text"
            inputMode="numeric"
            aria-label={label}
            aria-invalid={invalid || undefined}
            title={invalid ? t.takenChange.invalidDay : undefined}
            value={text}
            onChange={(event) => {
              setText(event.target.value);
              onChange(readDay(event.target.value, pattern));
            }}
            onBlur={() => setTouched(true)}
          />
          <button
            type="button"
            className="icon-btn icon-btn-sm"
            aria-label={t.calendar.open}
            title={t.calendar.open}
            aria-expanded={open}
            onClick={() => setOpen((shown) => !shown)}
          >
            <CalendarDays size={16} strokeWidth={2} aria-hidden />
          </button>
        </div>
      }
    >
      <Calendar
        value={value}
        onPick={(day) => {
          setText(writeDay(day, pattern));
          setTouched(false);
          onChange(day);
          setOpen(false);
        }}
      />
    </Popover>
  );
}

/** A time of day, typed as 16:42. `onChange` gets null while the text is no time. */
export function TimeField({
  value,
  onChange,
  label,
  disabled,
}: {
  value: string | null;
  onChange(time: string | null): void;
  label: string;
  disabled?: boolean;
}) {
  const { t } = useI18n();
  const [text, setText] = useState(value ?? "");
  const [touched, setTouched] = useState(false);
  const [given, setGiven] = useState(value);
  if (value !== given) {
    setGiven(value);
    if (value !== null && parseTime(text) !== value) {
      setText(value);
    }
  }
  const invalid = !disabled && touched && parseTime(text) === null;
  return (
    <div className="field time-field" data-invalid={invalid || undefined} data-disabled={disabled || undefined}>
      <input
        type="text"
        inputMode="numeric"
        aria-label={label}
        aria-invalid={invalid || undefined}
        title={invalid ? t.takenChange.invalidTime : undefined}
        disabled={disabled}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          onChange(parseTime(event.target.value));
        }}
        onBlur={() => {
          setTouched(true);
          const time = parseTime(text);
          if (time) {
            setText(time);
          }
        }}
      />
    </div>
  );
}
