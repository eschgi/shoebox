// Settings › Clicks and selection: a preset (As in Explorer, As on a phone, or one's own), every choice behind it, and
// Try it, four tiles that do what is set. They go through the same events and the same decision as every tile of
// Shoebox (`tileEvents` in `timeline/Cells.tsx`, `clicks/clicks.ts`), so what they do is what the timeline does.

import { Check, Folder } from "lucide-react";
import { useState, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";
import { canDragOut } from "../api/backend";
import type { ClickPreset, ClickSettings } from "../api/types";
import {
  choose,
  CLICK_PRESETS,
  clickAct,
  HOLD_MS,
  holdAct,
  menuAct,
  spaceAct,
  type MenuWay,
  type TileKind,
} from "../clicks/clicks";
import { holdPress } from "../clicks/press";
import { FileKindIcon } from "../files/kinds";
import { useI18n } from "../i18n/i18n";
import { useSettings, useSystem } from "../state/app";
import { tileEvents, type CellHandlers, type Pressed } from "../timeline/Cells";
import { fileKey, isFileKey } from "../timeline/model";

type Choice = Exclude<keyof ClickSettings, "preset">;

/** Try it's four tiles, by their keys as a selection holds them: two photos, a file and a folder. */
const ALPS = 1;
const LAKE = 2;
const TICKETS = fileKey(3);
const TRIPS = 4;

function tileOf(pressed: Pressed): number {
  return "folder" in pressed ? pressed.folder : pressed.key;
}

function kindOf(pressed: Pressed): TileKind {
  return "folder" in pressed ? "folder" : isFileKey(pressed.key) ? "file" : "item";
}

/** How a menu was asked for, in Try it's words. */
function menuWay(way: MenuWay): "touchHold" | "key" | "rightClick" {
  return way === "touch" ? "touchHold" : way === "key" ? "key" : "rightClick";
}

/** A sample photo, drawn: the app fetches nothing, not even a picture for its settings. */
function Landscape({ lake }: { lake: boolean }) {
  return (
    <svg viewBox="0 0 120 80" preserveAspectRatio="xMidYMid slice" aria-hidden>
      <defs>
        <linearGradient id={lake ? "try-sky-lake" : "try-sky-alps"} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={lake ? "#f6c28b" : "#7fb2e5"} />
          <stop offset="1" stopColor={lake ? "#f7e3c4" : "#d6e8f7"} />
        </linearGradient>
      </defs>
      <rect width="120" height="80" fill={`url(#${lake ? "try-sky-lake" : "try-sky-alps"})`} />
      {lake ? (
        <>
          <circle cx="86" cy="30" r="9" fill="#fff4dc" />
          <path d="M0 46 L22 34 L40 42 L62 28 L84 40 L104 32 L120 40 V52 H0 Z" fill="#5d7a6a" />
          <rect y="50" width="120" height="30" fill="#4f8fb3" />
          <path d="M10 58 H40 M60 64 H96 M24 70 H54" stroke="#cfe6f2" strokeWidth="1.5" strokeLinecap="round" />
        </>
      ) : (
        <>
          <path d="M0 62 L30 22 L46 40 L66 12 L92 46 L106 32 L120 48 V80 H0 Z" fill="#5f6f86" />
          <path d="M30 22 L38 33 L33 31 L27 35 Z M66 12 L76 26 L69 24 L62 29 L58 23 Z" fill="#f5f8fc" />
          <path d="M0 70 C30 60 60 74 120 62 V80 H0 Z" fill="#5d8a55" />
        </>
      )}
    </svg>
  );
}

/** Four tiles that do what is set, and a line that says what happened. */
function TryIt({ clicks }: { clicks: ClickSettings }) {
  const { t } = useI18n();
  const [picked, setPicked] = useState<ReadonlySet<number>>(() => new Set());
  const [anchor, setAnchor] = useState<number | null>(null);
  const [note, setNote] = useState("");
  const tiles = [
    { tile: ALPS, pressed: { key: ALPS }, name: t.tryNames.alps },
    { tile: LAKE, pressed: { key: LAKE }, name: t.tryNames.lake },
    { tile: TICKETS, pressed: { key: TICKETS }, name: t.tryNames.tickets },
    { tile: TRIPS, pressed: { folder: TRIPS }, name: t.tryNames.trips },
  ] as const;
  const nameOf = (pressed: Pressed) => tiles.find((each) => each.tile === tileOf(pressed))?.name ?? "";
  const say = (way: keyof typeof t.tryWays, what: string) => setNote(`${t.tryWays[way]}: ${what}`);
  const opens = (pressed: Pressed) => {
    const kind = kindOf(pressed);
    const name = nameOf(pressed);
    return kind === "folder" ? t.tryDid.opensFolder(name) : kind === "file" ? t.tryDid.opensFile(name) : t.tryDid.opensPhoto(name);
  };
  const flip = (pressed: Pressed, way: keyof typeof t.tryWays) => {
    const tile = tileOf(pressed);
    const next = new Set(picked);
    const had = next.delete(tile);
    if (!had) {
      next.add(tile);
    }
    setPicked(next);
    setAnchor(tile);
    say(way, had ? t.tryDid.tookAway(nameOf(pressed)) : t.tryDid.added(nameOf(pressed)));
  };
  const only = (pressed: Pressed, way: keyof typeof t.tryWays) => {
    const tile = tileOf(pressed);
    setPicked(new Set([tile]));
    setAnchor(tile);
    say(way, picked.size > 0 ? t.tryDid.selectedOnly(nameOf(pressed)) : t.tryDid.selected(nameOf(pressed)));
  };
  const range = (pressed: Pressed, way: keyof typeof t.tryWays) => {
    const order = tiles.map((each) => each.tile);
    const from = anchor === null || picked.size === 0 ? -1 : order.indexOf(anchor);
    if (from < 0) {
      flip(pressed, way);
      return;
    }
    const to = order.indexOf(tileOf(pressed));
    setPicked(new Set([...picked, ...order.slice(Math.min(from, to), Math.max(from, to) + 1)]));
    say(way, t.tryDid.range);
  };
  const handlers: CellHandlers = {
    onPress: (event, pressed) => {
      const held = holdAct(clicks);
      if (held) {
        holdPress(event, HOLD_MS[clicks.holdTime], () =>
          held === "toggle" ? flip(pressed, "hold") : say("hold", t.tryDid.menu),
        );
      }
    },
    onClickTile: (pressed, click) => {
      const act = click.keyboard ? spaceAct(click) : clickAct(clicks, kindOf(pressed), click, picked.size > 0);
      const way = click.keyboard
        ? "key"
        : click.ctrl
          ? "ctrlClick"
          : click.shift
            ? "shiftClick"
            : click.touch
              ? "tap"
              : "click";
      if (act === "open") {
        say(way, opens(pressed));
      } else if (act === "toggle") {
        flip(pressed, way);
      } else if (act === "range") {
        range(pressed, way);
      } else {
        only(pressed, way);
      }
    },
    onOpenTile: (pressed) => say("doubleClick", opens(pressed)),
    onCircle: (pressed, shift) => (shift ? range(pressed, "circle") : flip(pressed, "circle")),
    onTileMenu: (pressed, _at, way) => {
      if (menuAct(clicks, way) === "toggle") {
        flip(pressed, menuWay(way));
      } else {
        say(menuWay(way), t.tryDid.menu);
      }
    },
    onShowFile: () => undefined,
  };
  const nothing = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.target !== event.currentTarget || event.button !== 0) {
      return;
    }
    if (clicks.emptyClickClears) {
      setPicked(new Set());
      say("nothing", t.tryDid.cleared);
    } else {
      say("nothing", t.tryDid.kept);
    }
  };

  return (
    <>
      <div
        className="try-tiles"
        data-circles={clicks.circles}
        data-selecting={picked.size > 0 || undefined}
        onPointerDown={nothing}
      >
        {tiles.map(({ tile, pressed, name }) => {
          const on = picked.has(tile);
          return (
            <div key={tile} className="try-tile" data-selected={on || undefined}>
              <button type="button" className="try-open" aria-pressed={on} title={name} {...tileEvents(handlers, pressed)}>
                <span className="try-preview" data-kind={kindOf(pressed)}>
                  {tile === ALPS || tile === LAKE ? (
                    <Landscape lake={tile === LAKE} />
                  ) : tile === TICKETS ? (
                    <FileKindIcon name={name} kind="pdf" size={30} />
                  ) : (
                    <Folder size={30} strokeWidth={1.4} aria-hidden />
                  )}
                </span>
                <span className="try-name">{name}</span>
              </button>
              <button
                type="button"
                className="try-check"
                aria-pressed={on}
                aria-label={on ? t.deselectFile(name) : t.selectFile(name)}
                title={on ? t.deselectFile(name) : t.selectFile(name)}
                onClick={(event) => handlers.onCircle(pressed, event.shiftKey)}
              >
                <Check size={12} strokeWidth={3} aria-hidden />
              </button>
            </div>
          );
        })}
      </div>
      <p className="try-note" role="status">
        {note}
      </p>
    </>
  );
}

/** A row of choices: its words, and a segmented control or a switch. */
function Row({ choice, children }: { choice: Choice; children: ReactNode }) {
  const { t } = useI18n();
  const words = t.clickRows[choice];
  return (
    <div className="clicks-row">
      <div className="clicks-row-text">
        <span className="clicks-row-label">{words.label}</span>
        <span className="clicks-row-detail">{words.detail}</span>
      </div>
      {children}
    </div>
  );
}

export function ClicksCard() {
  const { t, f } = useI18n();
  const { settings, update } = useSettings();
  const dragsOut = canDragOut(useSystem().platform);
  const clicks = settings.clicks;
  const set = <K extends Choice>(key: K, value: ClickSettings[K]) => update({ clicks: choose(clicks, key, value) });
  const pickPreset = (preset: ClickPreset) =>
    update({ clicks: preset === "own" ? { ...clicks, preset: "own" } : CLICK_PRESETS[preset] });
  const o = t.clickOptions;
  const segments = <K extends Choice>(key: K, options: readonly (readonly [ClickSettings[K], string])[]) => (
    <Row choice={key}>
      <div className="segmented clicks-segmented" role="group" aria-label={t.clickRows[key].label}>
        {options.map(([value, label]) => (
          <button key={String(value)} type="button" aria-pressed={clicks[key] === value} onClick={() => set(key, value)}>
            {label}
          </button>
        ))}
      </div>
    </Row>
  );
  const selectOrOpen = [
    ["select", o.selectIt],
    ["open", o.openIt],
  ] as const;

  // In a line, what is set: which kinds one click opens, what a press held does, what a click does then.
  const opening = (
    [
      ["photos", clicks.photoClick],
      ["files", clicks.fileClick],
      ["folders", clicks.folderClick],
    ] as const
  )
    .filter(([, click]) => click === "open")
    .map(([kind]) => kind);
  const summary = [
    t.clicksOpen(f.list(opening.map((kind) => t.clickKinds[kind])), opening.length),
    clicks.pressAndHold === "nothing" ? null : t.clicksHold[clicks.pressAndHold],
    clicks.whileSelected === "only" ? null : t.clicksThen[clicks.whileSelected],
  ]
    .filter((part): part is string => part !== null)
    .join(" · ");

  return (
    <section className="settings-card clicks-card" aria-labelledby="clicks-title">
      <div className="clicks-head">
        <h2 id="clicks-title">{t.clicksTitle}</h2>
        <p className="settings-note">{t.clicksNote}</p>
      </div>
      <div className="clicks-columns">
        <div className="clicks-side">
          <div className="clicks-presets" role="radiogroup" aria-label={t.clicksTitle}>
            {(["explorer", "phone", "own"] as const).map((preset) => (
              <button
                key={preset}
                type="button"
                role="radio"
                aria-checked={clicks.preset === preset}
                className="clicks-preset"
                onClick={() => pickPreset(preset)}
              >
                <span className="radio" aria-hidden />
                <span className="clicks-preset-name">{t.clickPresets[preset]}</span>
                <span className="clicks-preset-detail">{t.clickPresetDetails[preset]}</span>
              </button>
            ))}
          </div>
          <div className="try-it">
            <div className="try-head">
              <h3>{t.tryIt}</h3>
              <span className="try-summary">{summary}</span>
            </div>
            <TryIt key={JSON.stringify(clicks)} clicks={clicks} />
          </div>
        </div>
        <div className="clicks-choices">
          <h3 className="clicks-group">{t.clickGroups.clicking}</h3>
          {segments("photoClick", selectOrOpen)}
          {segments("fileClick", selectOrOpen)}
          {segments("folderClick", selectOrOpen)}
          {segments("whileSelected", [
            ["only", o.selectOnly],
            ["add", o.addOrTakeAway],
            ["open", o.stillOpens],
          ])}
          {segments("pressAndHold", [
            ["select", o.selectIt],
            ["menu", o.openMenu],
            ["nothing", o.nothing],
          ])}
          {clicks.pressAndHold !== "nothing" &&
            segments("holdTime", [
              ["short", o.short],
              ["normal", o.normal],
              ["long", o.long],
            ])}
          {segments("rightClick", [
            ["menu", o.openMenu],
            ["select", o.selectIt],
          ])}
          {segments("circles", [
            ["hover", o.underPointer],
            ["always", o.always],
            ["never", o.never],
          ])}
          <Row choice="emptyClickClears">
            <button
              type="button"
              role="switch"
              aria-checked={clicks.emptyClickClears}
              aria-label={t.clickRows.emptyClickClears.label}
              className="switch"
              onClick={() => set("emptyClickClears", !clicks.emptyClickClears)}
            />
          </Row>
          <h3 className="clicks-group">{t.clickGroups.dragging}</h3>
          {segments("drag", [
            ["move", o.moves],
            ["copy", o.copies],
            ["ask", o.askEachTime],
          ])}
          {segments("fromExplorer", [
            ["copy", o.copyIn],
            ["move", o.moveIn],
            ["ask", o.askEachTime],
          ])}
          {dragsOut &&
            segments("toExplorer", [
              ["copy", o.copyThere],
              ["move", o.moveThere],
            ])}
          {segments("dragKey", [
            ["ctrlShift", o.ctrlShift],
            ["ctrl", o.ctrl],
            ["shift", o.shift],
            ["alt", o.alt],
          ])}
          <h3 className="clicks-group">{t.clickGroups.touch}</h3>
          {segments("tap", selectOrOpen)}
          {segments("touchHold", [
            ["select", o.selectIt],
            ["menu", o.openMenu],
          ])}
          <p className="clicks-fixed">{t.clicksFixed}</p>
        </div>
      </div>
    </section>
  );
}
