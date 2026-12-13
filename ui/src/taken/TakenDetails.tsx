// The date taken in the viewer's details: when, and where that date comes from; Change, which edits it in place with
// the app's own date and time fields; and, after a change, the date before it and Put back.

import { Check, PencilLine } from "lucide-react";
import { useState } from "react";
import type { ItemDetails, KeptReason } from "../api/types";
import { useI18n } from "../i18n/i18n";
import { errorText, useBackend, useToast } from "../state/app";
import { DateField, TimeField } from "./DateField";
import { changed, dayOf, plausible, timeOf, type Day } from "./dates";
import "./taken.css";

export function TakenDetails({ details, onChanged }: { details: ItemDetails; onChanged(): void }) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const toast = useToast();
  const [editing, setEditing] = useState<{ day: Day | null; time: string | null } | null>(null);
  /** Why Shoebox would keep the new date, once known; undefined while it is asked. */
  const [kept, setKept] = useState<KeptReason | null | undefined>(undefined);
  const [busy, setBusy] = useState(false);
  const fail = (error: unknown) => toast.show({ message: errorText(t, error), tone: "error" });

  const startEdit = () => {
    setEditing({ day: dayOf(details.takenLocal), time: timeOf(details.takenLocal) });
    setKept(undefined);
    backend
      .takenPlan([details.id])
      .then(([item]) => setKept(item?.kept ?? null))
      .catch(() => setKept(null));
  };

  const putBack = () => {
    backend
      .putBackTaken([details.id])
      .then((report) => {
        onChanged();
        toast.show(
          report.kept.length > 0
            ? { message: t.takenChange.putBackFailed(1), tone: "error" }
            : { message: t.takenChange.putBackDone(1) },
        );
      })
      .catch(fail);
  };

  // The time is sent only where it was changed, so that the seconds stay.
  const change =
    editing?.day && editing.time
      ? {
          kind: "set" as const,
          date: editing.day,
          time: editing.time === timeOf(details.takenLocal) ? null : editing.time,
        }
      : null;
  const then = change ? changed(change, details.takenLocal) : null;

  const save = () => {
    if (!change || !then || busy) {
      return;
    }
    if (then === details.takenLocal) {
      setEditing(null);
      return;
    }
    setBusy(true);
    backend
      .changeTaken([details.id], change)
      .then((report) => {
        setBusy(false);
        setEditing(null);
        onChanged();
        const keptNote = report.kept.length > 0 ? t.takenChange.keptCount(report.kept.length) : "";
        toast.show({
          message: t.takenChange.moved(1, f.dayInSentence(dayOf(then), new Date().getFullYear()), report.written) + keptNote,
          action: { label: t.takenChange.undo, run: putBack },
        });
      })
      .catch((error: unknown) => {
        setBusy(false);
        fail(error);
      });
  };

  if (editing) {
    return (
      <div className="taken-edit">
        <div className="taken-fields">
          <DateField
            value={editing.day}
            label={t.takenChange.dateTaken}
            onChange={(day) => setEditing((current) => current && { ...current, day })}
          />
          <TimeField
            value={editing.time}
            label={t.takenChange.timeTaken}
            onChange={(time) => setEditing((current) => current && { ...current, time })}
          />
        </div>
        {kept !== undefined && (
          <p className="taken-edit-note">{kept ? t.takenChange.keptBecause[kept] : t.takenChange.writes}</p>
        )}
        <div className="taken-edit-actions">
          <button
            type="button"
            className="btn btn-primary"
            disabled={!then || !plausible(then) || busy}
            onClick={save}
          >
            {t.save}
          </button>
          <button type="button" className="btn btn-ghost" onClick={() => setEditing(null)}>
            {t.cancel}
          </button>
        </div>
      </div>
    );
  }

  const record = details.takenChange;
  return (
    <>
      <p className="details-value">{f.fullDate(details.takenLocal)}</p>
      <p className="details-line">
        {f.timeWithSeconds(details.takenLocal)}
        {details.takenOffsetMinutes !== null && ` · ${f.utcOffset(details.takenOffsetMinutes)}`}
      </p>
      <span className="details-chip">
        {record ? <PencilLine size={13} strokeWidth={2.5} aria-hidden /> : <Check size={13} strokeWidth={2.5} aria-hidden />}
        {t.takenSource[details.takenSource]}
        {record && !record.kept && ` · ${t.takenChange.writtenBy}`}
      </span>
      {record?.kept && <p className="details-before">{t.takenChange.keptBecause[record.kept]}</p>}
      {record && (
        <p className="details-before">
          {t.takenChange.before(f.dateTime(record.beforeLocal))} · {t.takenSource[record.beforeSource]}
        </p>
      )}
      <div className="details-links">
        <button type="button" className="btn btn-link" onClick={startEdit}>
          {t.takenChange.change}
        </button>
        {record && (
          <button type="button" className="btn btn-link" onClick={putBack}>
            {t.takenChange.putBack}
          </button>
        )}
      </div>
    </>
  );
}
