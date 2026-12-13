// Change the date taken of one item or many (`docs/ui.md`, *Changing the date taken*): shift them all, anchored on when
// the first of them was really taken, or give them one day, each keeping its time of day or all one time. The dialog
// shows the first rows as they are and as they will be, says which files take the new date and which Shoebox keeps
// it for, and after the change offers Undo, which puts the dates back.

import { ArrowRight, FileText, Info } from "lucide-react";
import { useEffect, useEffectEvent, useState } from "react";
import type { KeptReason, TakenChange, TakenPlanItem } from "../api/types";
import { Dialog } from "../components/Dialog";
import type { Dictionary } from "../i18n/en";
import type { Formatter } from "../i18n/format";
import { useI18n } from "../i18n/i18n";
import { errorText, useBackend, useToast } from "../state/app";
import { DateField, TimeField } from "./DateField";
import { changed, dayOf, plausible, secondsBetween, spanOf, timeOf, type Day } from "./dates";
import "./taken.css";

/** How far a shift moves items, in words: `1 day, 2 hours and 3 minutes later`. */
export function spanWords(seconds: number, t: Dictionary, f: Formatter): string {
  const span = spanOf(seconds);
  const parts = [
    span.days > 0 ? t.takenChange.days(span.days) : null,
    span.hours > 0 ? t.takenChange.hours(span.hours) : null,
    span.minutes > 0 ? t.takenChange.minutes(span.minutes) : null,
    span.seconds > 0 ? t.takenChange.seconds(span.seconds) : null,
  ].filter((part): part is string => part !== null);
  const words = f.list(parts);
  return seconds > 0 ? t.takenChange.later(words) : t.takenChange.earlier(words);
}

/** The sentences that say which items' dates Shoebox keeps, a reason at a time. */
export function keptSentences(items: readonly TakenPlanItem[], t: Dictionary, f: Formatter): string[] {
  const reasons = new Map<KeptReason, string[]>();
  for (const item of items) {
    if (item.kept) {
      reasons.set(item.kept, [...(reasons.get(item.kept) ?? []), item.fileName]);
    }
  }
  // Up to three are named; more are counted.
  return [...reasons].map(([reason, names]) =>
    t.takenChange.kept[reason](
      names.length <= 3 ? f.list(names) : t.takenChange.manyOfThem(names.length),
      names.length,
    ),
  );
}

/** What the dialog makes of what is typed: the change, or null while it is none. */
function changeOf(
  first: TakenPlanItem,
  mode: "shift" | "set",
  shift: { day: Day | null; time: string | null },
  set: { day: Day | null; time: string | null; keepTimes: boolean },
): TakenChange | null {
  if (mode === "shift") {
    if (!shift.day || !shift.time) {
      return null;
    }
    // The first item's seconds stay where only its minutes were typed.
    const target = `${shift.day}T${shift.time}:${first.takenLocal.slice(17, 19)}`;
    return { kind: "shift", seconds: secondsBetween(first.takenLocal, target) };
  }
  if (!set.day || (!set.keepTimes && !set.time)) {
    return null;
  }
  return { kind: "set", date: set.day, time: set.keepTimes ? null : set.time };
}

export function TakenDialog({
  itemIds,
  onClose,
  onDone,
}: {
  itemIds: readonly number[];
  onClose(): void;
  /** After the change, and after it is undone. */
  onDone?(): void;
}) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const toast = useToast();
  const [plan, setPlan] = useState<TakenPlanItem[] | null>(null);
  const [mode, setMode] = useState<"shift" | "set">("shift");
  const [shift, setShift] = useState<{ day: Day | null; time: string | null }>({ day: null, time: null });
  const [set, setSet] = useState<{ day: Day | null; time: string | null; keepTimes: boolean }>({
    day: null,
    time: null,
    keepTimes: true,
  });
  const [busy, setBusy] = useState(false);

  const failed = useEffectEvent((error: unknown) => {
    toast.show({ message: errorText(t, error), tone: "error" });
    onClose();
  });
  useEffect(() => {
    let current = true;
    backend
      .takenPlan([...itemIds])
      .then((items) => {
        if (!current) {
          return;
        }
        const sorted = [...items].sort((a, b) => a.takenLocal.localeCompare(b.takenLocal) || a.id - b.id);
        const first = sorted[0];
        setPlan(sorted);
        if (first) {
          setShift({ day: dayOf(first.takenLocal), time: timeOf(first.takenLocal) });
          setSet({ day: dayOf(first.takenLocal), time: timeOf(first.takenLocal), keepTimes: true });
        }
      })
      .catch((error: unknown) => {
        if (current) {
          failed(error);
        }
      });
    return () => {
      current = false;
    };
  }, [backend, itemIds]);

  const first = plan?.[0];
  const last = plan?.[plan.length - 1];
  const change = first ? changeOf(first, mode, shift, set) : null;
  const rows = plan && change ? plan.map((item) => ({ item, after: changed(change, item.takenLocal) })) : [];
  const valid = rows.length > 0 && rows.every((row) => plausible(row.after));
  const moving = rows.filter((row) => row.after !== row.item.takenLocal).length;
  const writing = plan?.filter((item) => item.kept === null).length ?? 0;

  const confirm = () => {
    if (!change || !valid || moving === 0 || busy || !first) {
      return;
    }
    setBusy(true);
    const ids = [...itemIds];
    const landsOn = dayOf(changed(change, first.takenLocal));
    backend
      .changeTaken(ids, change)
      .then((report) => {
        onDone?.();
        onClose();
        const kept = report.kept.length > 0 ? t.takenChange.keptCount(report.kept.length) : "";
        toast.show({
          message:
            t.takenChange.moved(report.changed, f.dayInSentence(landsOn, new Date().getFullYear()), report.written) + kept,
          action: {
            label: t.takenChange.undo,
            run: () => {
              backend
                .putBackTaken(ids)
                .then((back) => {
                  onDone?.();
                  toast.show(
                    back.kept.length > 0
                      ? { message: t.takenChange.putBackFailed(back.kept.length), tone: "error" }
                      : { message: t.takenChange.putBackDone(back.changed) },
                  );
                })
                .catch((error: unknown) => toast.show({ message: errorText(t, error), tone: "error" }));
            },
          },
        });
      })
      .catch((error: unknown) => {
        setBusy(false);
        toast.show({ message: errorText(t, error), tone: "error" });
      });
  };

  const shiftBy = change?.kind === "shift" ? change.seconds : 0;
  const shown = rows.slice(0, 4);
  return (
    <Dialog title={t.takenChange.title} onCancel={onClose} wide>
      {plan && first && last && (
        <div className="taken-dialog">
          <p className="taken-summary">
            {t.takenChange.summary(plan.length, f.dayRange(dayOf(first.takenLocal), dayOf(last.takenLocal)))}
          </p>
          <div className="segmented" role="group" aria-label={t.takenChange.modes}>
            <button type="button" aria-pressed={mode === "shift"} onClick={() => setMode("shift")}>
              {t.takenChange.shift}
            </button>
            <button type="button" aria-pressed={mode === "set"} onClick={() => setMode("set")}>
              {t.takenChange.set}
            </button>
          </div>

          {mode === "shift" ? (
            <div className="taken-section">
              <div className="taken-first">
                <span className="taken-first-name">{t.takenChange.firstOne(first.fileName)}</span>
                <span className="taken-first-now">{t.takenChange.now(f.dateTime(first.takenLocal))}</span>
              </div>
              <div className="taken-fields">
                <div className="taken-field taken-field-grow">
                  <span>{t.takenChange.reallyTaken}</span>
                  <DateField
                    value={shift.day}
                    label={t.takenChange.dateOfFirst}
                    onChange={(day) => setShift((current) => ({ ...current, day }))}
                  />
                </div>
                <div className="taken-field">
                  <span>{t.takenChange.at}</span>
                  <TimeField
                    value={shift.time}
                    label={t.takenChange.timeOfFirst}
                    onChange={(time) => setShift((current) => ({ ...current, time }))}
                  />
                </div>
              </div>
              <p className="taken-sentence">
                {change && shiftBy !== 0
                  ? t.takenChange.moves(plan.length, spanWords(shiftBy, t, f))
                  : change
                    ? t.takenChange.nothingMoves
                    : null}
              </p>
            </div>
          ) : (
            <div className="taken-section">
              <div className="taken-fields">
                <div className="taken-field taken-field-grow">
                  <span>{t.takenChange.date}</span>
                  <DateField
                    value={set.day}
                    label={t.takenChange.date}
                    onChange={(day) => setSet((current) => ({ ...current, day }))}
                  />
                </div>
                <div className="taken-field">
                  <span>{t.takenChange.time}</span>
                  <TimeField
                    value={set.time}
                    label={t.takenChange.time}
                    disabled={set.keepTimes}
                    onChange={(time) => setSet((current) => ({ ...current, time }))}
                  />
                </div>
              </div>
              <label className="dialog-option">
                <input
                  type="checkbox"
                  checked={set.keepTimes}
                  onChange={(event) => setSet((current) => ({ ...current, keepTimes: event.target.checked }))}
                />
                {t.takenChange.keepTimes}
              </label>
            </div>
          )}

          {shown.length > 0 && (
            <div className="taken-preview" role="table" aria-label={t.takenChange.title}>
              <div className="taken-row taken-row-head" role="row">
                <span role="columnheader">{t.takenChange.item}</span>
                <span role="columnheader">{t.takenChange.nowColumn}</span>
                <span aria-hidden />
                <span role="columnheader">{t.takenChange.thenColumn}</span>
              </div>
              {shown.map(({ item, after }) => (
                <div key={item.id} className="taken-row" role="row">
                  <span role="cell" className="taken-name" title={item.fileName}>
                    {item.fileName}
                  </span>
                  <span role="cell" className="taken-now">
                    {f.dateTime(item.takenLocal)}
                  </span>
                  <ArrowRight size={14} strokeWidth={2} aria-hidden className="taken-arrow" />
                  <span role="cell" className="taken-then" data-invalid={!plausible(after) || undefined}>
                    {plausible(after) ? f.dateTime(after) : t.takenChange.invalidDay}
                  </span>
                </div>
              ))}
              {rows.length > shown.length && (
                <div className="taken-more">
                  {mode === "shift"
                    ? t.takenChange.moreShifted(rows.length - shown.length)
                    : t.takenChange.moreSet(rows.length - shown.length)}
                </div>
              )}
            </div>
          )}

          <div className="taken-notes">
            {writing > 0 && (
              <p>
                <FileText size={15} strokeWidth={2} aria-hidden />
                <span>{t.takenChange.written(writing)}</span>
              </p>
            )}
            {keptSentences(plan, t, f).map((sentence) => (
              <p key={sentence}>
                <Info size={15} strokeWidth={2} aria-hidden />
                <span>{sentence}</span>
              </p>
            ))}
          </div>
        </div>
      )}
      <div className="dialog-actions">
        <button type="button" className="btn btn-ghost" onClick={onClose}>
          {t.cancel}
        </button>
        <button
          type="button"
          className="btn btn-primary"
          data-confirm
          disabled={!valid || moving === 0 || busy}
          onClick={confirm}
        >
          {t.takenChange.confirm(Math.max(moving, 1))}
        </button>
      </div>
    </Dialog>
  );
}
