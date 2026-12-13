// The timeline's grid: months, days and their justified rows, then a day's files that are no photo or video as tiles
// of one size, by their kind; or by month each month's rows under its heading; or, sorted by name or size, one grid.
// Only the blocks near the viewport are in the page. The view keeps its place when items arrive, the window is
// resized, the thumbnails change size or the grouping changes: what is at the top stays at the top.

import { Check, Minus, Play } from "lucide-react";
import {
  memo,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
  type PointerEvent,
} from "react";
import type { Circles, FolderNode, GroupBy, TimelineEntry } from "../api/types";
import { useI18n } from "../i18n/i18n";
import {
  cellFor,
  cellPreviewHeight,
  firstBlockBelow,
  layoutTimeline,
  TIMELINE_METRICS,
  visibleBlocks,
  type Block,
  type TimelineLayout,
} from "../layout/justified";
import { useBackend, useLibrary, useNavigation } from "../state/app";
import { groupState, selectedCount, type Selection } from "../state/selection";
import { useDropTarget } from "../folders/drag";
import { useFoldersOnTheWay } from "../folders/transfers";
import { FileTile, FolderTile, ItemCell, noTextSelection, tileEvents, type CellHandlers } from "./Cells";
import { entryAt, fileKey, kindOf, type TimelineModel } from "./model";
import { Scrubber } from "./Scrubber";

const OVERSCAN = 800;
const NO_FOLDERS: readonly FolderNode[] = [];
const NO_KEYS: ReadonlySet<number> = new Set();
/** Where jsdom (and a window not drawn yet) measures nothing. */
const FALLBACK_WIDTH = 1100;
const FALLBACK_HEIGHT = 840;

export interface GridHandlers extends CellHandlers {
  /** A day's or a month's circle, with its items' ids and its files' keys. */
  onToggleGroup(ids: readonly number[]): void;
  /** A press where there is nothing: it clears the selection, as set. */
  onNothing(): void;
}

interface TileProps {
  entry: TimelineEntry;
  day: string | null;
  top: number;
  left: number;
  width: number;
  height: number;
  selected: boolean;
  handlers: GridHandlers;
}

/** A photo or a video in a day's row: a double-click, or Enter, opens it in the viewer. */
const Tile = memo(function Tile({ entry, day, top, left, width, height, selected, handlers }: TileProps) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const [failed, setFailed] = useState(false);
  const [id, , kindCode, durationMs, minuteOfDay, stamp] = entry;
  const kind = kindOf(entry);
  const time = f.minuteOfDay(minuteOfDay);
  return (
    <div
      className="tile"
      data-selected={selected || undefined}
      data-failed={failed || undefined}
      style={{ top, left, width, height }}
    >
      <button
        type="button"
        className="tile-open"
        aria-label={t.itemLabel(kind, day ? f.day(day) : null, time)}
        aria-pressed={selected}
        {...tileEvents(handlers, { key: id })}
      >
        {!failed && (
          <img
            src={backend.thumbnailUrl(id, stamp, "grid")}
            alt=""
            decoding="async"
            draggable={false}
            onError={() => setFailed(true)}
          />
        )}
        {kindCode === 1 && (
          <span className="tile-video">
            <Play size={11} strokeWidth={2.5} fill="currentColor" aria-hidden />
            {f.duration(durationMs)}
          </span>
        )}
      </button>
      <button
        type="button"
        className="tile-check"
        aria-pressed={selected}
        aria-label={selected ? t.deselectItem(kind, time) : t.selectItem(kind, time)}
        onClick={(event: MouseEvent) => handlers.onCircle({ key: id }, event.shiftKey)}
        onMouseDown={noTextSelection}
      >
        <Check size={14} strokeWidth={3} aria-hidden />
      </button>
    </div>
  );
});

/** A day's or a month's circle: empty, a dash when part of it is selected, a tick when all of it is. */
function GroupCheck({
  ids,
  selection,
  selectLabel,
  deselectLabel,
  onToggle,
}: {
  ids: readonly number[];
  selection: Selection;
  selectLabel: string;
  deselectLabel: string;
  onToggle(ids: readonly number[]): void;
}) {
  const state = groupState(selection, ids);
  return (
    <button
      type="button"
      className="daycheck"
      data-state={state}
      aria-pressed={state === "all" ? true : state === "some" ? "mixed" : false}
      aria-label={state === "all" ? deselectLabel : selectLabel}
      onClick={() => onToggle(ids)}
    >
      <span className="daycheck-ring">
        {state === "all" && <Check size={14} strokeWidth={3} aria-hidden />}
        {state === "some" && <Minus size={14} strokeWidth={3} aria-hidden />}
      </span>
    </button>
  );
}

/** What a day's or a month's heading says it holds: its items, and its files where it holds some. */
function useGroupWords(ids: readonly number[], fileCount: number, selection: Selection, sentence: string) {
  const { t } = useI18n();
  const itemCount = ids.length - fileCount;
  const selected = selectedCount(selection, ids);
  return fileCount > 0
    ? {
        count: t.groupCountWithFiles(itemCount, fileCount, selected),
        select: t.selectGroup(ids.length, sentence),
        deselect: t.deselectGroup(ids.length, sentence),
      }
    : null;
}

function DayHeader({
  day,
  ids,
  fileCount,
  top,
  height,
  selection,
  onToggle,
}: {
  day: string;
  ids: readonly number[];
  fileCount: number;
  top: number;
  height: number;
  selection: Selection;
  onToggle(ids: readonly number[]): void;
}) {
  const { t, f } = useI18n();
  const daySentence = f.day(day);
  const withFiles = useGroupWords(ids, fileCount, selection, daySentence);
  return (
    <div className="day" style={{ top, height }}>
      <GroupCheck
        ids={ids}
        selection={selection}
        selectLabel={withFiles?.select ?? t.selectDay(ids.length, daySentence)}
        deselectLabel={withFiles?.deselect ?? t.deselectDay(ids.length, daySentence)}
        onToggle={onToggle}
      />
      <h3>{f.dayHeading(day)}</h3>
      <span className="day-count">{withFiles?.count ?? t.groupCount(ids.length, selectedCount(selection, ids))}</span>
    </div>
  );
}

/** A month's heading when the timeline is grouped by month: its circle selects the whole month, as a day's does. */
function MonthHeader({
  month,
  ids,
  fileCount,
  top,
  height,
  selection,
  onToggle,
}: {
  month: string;
  ids: readonly number[];
  fileCount: number;
  top: number;
  height: number;
  selection: Selection;
  onToggle(ids: readonly number[]): void;
}) {
  const { t, f } = useI18n();
  const monthSentence = f.month(month);
  const withFiles = useGroupWords(ids, fileCount, selection, monthSentence);
  return (
    <div className="month" data-selectable="" style={{ top, height }}>
      <GroupCheck
        ids={ids}
        selection={selection}
        selectLabel={withFiles?.select ?? t.selectMonth(ids.length, monthSentence)}
        deselectLabel={withFiles?.deselect ?? t.deselectMonth(ids.length, monthSentence)}
        onToggle={onToggle}
      />
      <h2>{f.monthHeading(month)}</h2>
      <span className="day-count">{withFiles?.count ?? t.groupCount(ids.length, selectedCount(selection, ids))}</span>
    </div>
  );
}

/** The first item or file a block shows, by its key in a selection; null for a heading or the subfolders. */
function firstKeyOf(block: Block, model: TimelineModel): number | null {
  if (block.kind === "row") {
    return model.order[block.tiles[0]!.index] ?? null;
  }
  if (block.kind === "cells") {
    const cell = block.cells[0];
    if (cell?.item !== null && cell?.item !== undefined) {
      return model.order[cell.item] ?? null;
    }
    if (cell?.file) {
      const file = model.timeline.groups[cell.file[0]]?.files?.[cell.file[1]];
      return file ? fileKey(file[0]) : null;
    }
  }
  return null;
}

/** The block that shows an item or a file, by its key in a selection. */
function blockOfKey(layout: TimelineLayout, model: TimelineModel, key: number): Block | null {
  const place = model.position.get(key);
  const file = model.fileAt.get(key);
  for (const block of layout.blocks) {
    if (block.kind === "row" && place !== undefined) {
      if (place >= block.tiles[0]!.index && place <= block.tiles[block.tiles.length - 1]!.index) {
        return block;
      }
    } else if (block.kind === "cells") {
      const found = block.cells.some((cell) =>
        place !== undefined
          ? cell.item === place
          : file !== undefined && cell.file !== null && cell.file[0] === file[0] && cell.file[1] === file[1],
      );
      if (found) {
        return block;
      }
    }
  }
  return null;
}

export function TimelineGrid({
  model,
  rowHeight,
  groupBy,
  selection,
  memoryKey,
  handlers,
  folders = NO_FOLDERS,
  folderSelection = NO_KEYS,
  whereOf = null,
  circles,
}: {
  model: TimelineModel;
  rowHeight: number;
  /** Days or months, while the sort is by a date. */
  groupBy: GroupBy;
  selection: Selection;
  /** Where the view's place is kept while the user is elsewhere. */
  memoryKey: string;
  handlers: GridHandlers;
  /** On the page Folders, the folder's subfolders, above everything, and those selected. */
  folders?: readonly FolderNode[];
  folderSelection?: ReadonlySet<number>;
  /** Where a file is, by its folder's id, below its tile; null where the page shows one folder. */
  whereOf?: ((folderId: number) => string) | null;
  /** When the circle on each tile shows. */
  circles: Circles;
}) {
  const { scrollMemory } = useNavigation();
  const { t } = useI18n();
  const scroller = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLDivElement>(null);
  const [viewport, setViewport] = useState({ width: 0, height: 0 });
  const [scrollTop, setScrollTop] = useState(0);
  const anchor = useRef<{ key: number; offset: number } | null>(scrollMemory.get(memoryKey) ?? null);
  const frame = useRef(0);
  const grouped = model.timeline.grouped;
  const grouping = grouped ? groupBy : null;

  useLayoutEffect(() => {
    const element = scroller.current;
    const area = canvas.current;
    if (!element || !area) {
      return undefined;
    }
    const measure = () =>
      setViewport({ width: area.clientWidth || FALLBACK_WIDTH, height: element.clientHeight || FALLBACK_HEIGHT });
    measure();
    if (typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    observer.observe(area);
    return () => observer.disconnect();
  }, []);

  const showsWhere = whereOf !== null;
  const cell = useMemo(() => cellFor(rowHeight, showsWhere), [rowHeight, showsWhere]);
  const layout = useMemo(
    () =>
      layoutTimeline(model.timeline.groups, {
        width: viewport.width,
        rowHeight,
        gap: TIMELINE_METRICS.gap,
        groupBy: grouping,
        monthHeight: TIMELINE_METRICS.monthHeight,
        dayHeight: TIMELINE_METRICS.dayHeight,
        dayGap: TIMELINE_METRICS.dayGap,
        cell,
        folderCount: folders.length,
      }),
    [model, viewport.width, rowHeight, grouping, cell, folders.length],
  );
  const previewHeight = cellPreviewHeight(rowHeight);

  // By month, each month's items and files for its circle, by the place of its first group.
  const monthIds = useMemo(() => {
    const ids = new Map<number, { ids: readonly number[]; fileCount: number }>();
    if (grouping === "month") {
      for (const block of layout.blocks) {
        if (block.kind === "month") {
          const all: number[] = [];
          let fileCount = 0;
          for (let group = block.groupFrom; group < block.groupTo; group += 1) {
            all.push(...model.groupIds[group]!);
            fileCount += model.timeline.groups[group]!.files?.length ?? 0;
          }
          ids.set(block.groupFrom, { ids: all, fileCount });
        }
      }
    }
    return ids;
  }, [layout, model, grouping]);

  const layoutRef = useRef(layout);
  const modelRef = useRef(model);
  useLayoutEffect(() => {
    layoutRef.current = layout;
    modelRef.current = model;
  });

  const recordAnchor = useCallback((top: number) => {
    const current = layoutRef.current;
    if (top <= 0) {
      anchor.current = null;
      return;
    }
    for (let index = firstBlockBelow(current.blocks, top); index < current.blocks.length; index += 1) {
      const block = current.blocks[index]!;
      const key = firstKeyOf(block, modelRef.current);
      if (key !== null) {
        anchor.current = { key, offset: block.top - top };
        return;
      }
    }
  }, []);

  // A new layout keeps what is at the top where it was.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (!element || layout.width <= 0) {
      return;
    }
    const kept = anchor.current;
    if (kept) {
      const block = blockOfKey(layout, model, kept.key);
      if (block) {
        element.scrollTop = Math.max(0, block.top - kept.offset);
      }
    }
    setScrollTop(element.scrollTop);
  }, [layout, model]);

  useEffect(
    () => () => {
      cancelAnimationFrame(frame.current);
      if (anchor.current) {
        scrollMemory.set(memoryKey, anchor.current);
      } else {
        scrollMemory.delete(memoryKey);
      }
    },
    [memoryKey, scrollMemory],
  );

  const onScroll = () => {
    cancelAnimationFrame(frame.current);
    frame.current = requestAnimationFrame(() => {
      const element = scroller.current;
      if (element) {
        setScrollTop(element.scrollTop);
        recordAnchor(element.scrollTop);
      }
    });
  };

  const scrollTo = useCallback((y: number) => {
    const element = scroller.current;
    if (element) {
      element.scrollTop = y;
      setScrollTop(element.scrollTop);
      recordAnchor(element.scrollTop);
    }
  }, [recordAnchor]);

  const blocks = visibleBlocks(layout, scrollTop - OVERSCAN, scrollTop + (viewport.height || FALLBACK_HEIGHT) + OVERSCAN);
  const selecting = selection.size > 0 || folderSelection.size > 0;
  // On the page Folders: the folder under what is dragged, and those on their way to another drive.
  const dropTarget = useDropTarget();
  const onItsWay = useFoldersOnTheWay();
  // How many folders each subfolder holds, which its tile tells where it holds nothing else of its own.
  const { tree } = useLibrary();
  const foldersIn = useMemo(() => {
    const counts = new Map<number, number>();
    if (folders.length > 0) {
      for (const node of tree) {
        if (node.parentId !== null) {
          counts.set(node.parentId, (counts.get(node.parentId) ?? 0) + 1);
        }
      }
    }
    return counts;
  }, [tree, folders.length]);
  // A press where there is nothing clears the selection, as in Explorer, when set so; not one on the scroll bar.
  const clearOnNothing = (event: PointerEvent<HTMLDivElement>) => {
    const element = event.currentTarget;
    const scrollBar = element.offsetWidth - element.clientWidth;
    const onScrollBar = scrollBar > 0 && event.clientX > element.getBoundingClientRect().right - scrollBar;
    if (event.target === element && event.button === 0 && !onScrollBar) {
      handlers.onNothing();
    }
  };

  return (
    <div
      className="timeline-body"
      data-grouped={grouped || undefined}
      data-selecting={selecting || undefined}
      data-circles={circles}
    >
      <div className="timeline-scroll" id="timeline" ref={scroller} onScroll={onScroll} onPointerDown={clearOnNothing}>
        <div className="timeline-canvas" ref={canvas} style={{ height: layout.height }} onPointerDown={clearOnNothing}>
          {blocks.map((block) => {
            if (block.kind === "month") {
              const month = monthIds.get(block.groupFrom);
              return grouping === "month" ? (
                <MonthHeader
                  key={`m${block.month}`}
                  month={block.month}
                  ids={month?.ids ?? []}
                  fileCount={month?.fileCount ?? 0}
                  top={block.top}
                  height={block.height}
                  selection={selection}
                  onToggle={handlers.onToggleGroup}
                />
              ) : (
                <MonthHeading key={`m${block.month}`} month={block.month} top={block.top} height={block.height} />
              );
            }
            if (block.kind === "day") {
              const group = model.timeline.groups[block.group]!;
              return (
                <DayHeader
                  key={`d${group.day!}`}
                  day={group.day!}
                  ids={model.groupIds[block.group]!}
                  fileCount={group.files?.length ?? 0}
                  top={block.top}
                  height={block.height}
                  selection={selection}
                  onToggle={handlers.onToggleGroup}
                />
              );
            }
            if (block.kind === "subtitle") {
              return (
                <h3 key={`s${block.top}`} className="part-title" style={{ top: block.top, height: block.height }}>
                  {t.parts[block.part]}
                </h3>
              );
            }
            if (block.kind === "folders") {
              return block.folders.map((box) => {
                const folder = folders[box.index];
                return folder ? (
                  <FolderTile
                    key={`folder${folder.id}`}
                    folder={folder}
                    drop={
                      dropTarget?.place === "tile" && dropTarget.id === folder.id
                        ? dropTarget.ok
                          ? "ok"
                          : "no"
                        : undefined
                    }
                    onItsWay={onItsWay.get(folder.id)}
                    folderCount={foldersIn.get(folder.id) ?? 0}
                    top={block.top}
                    left={box.left}
                    width={box.width}
                    height={block.height}
                    previewHeight={previewHeight}
                    selected={folderSelection.has(folder.id)}
                    selecting={selecting}
                    handlers={handlers}
                  />
                ) : null;
              });
            }
            if (block.kind === "cells") {
              return block.cells.map((box) => {
                if (box.file) {
                  const file = model.timeline.groups[box.file[0]]?.files?.[box.file[1]];
                  if (!file) {
                    return null;
                  }
                  return (
                    <FileTile
                      key={`f${file[0]}`}
                      file={file}
                      timed={grouped}
                      where={whereOf ? whereOf(file[6]) : null}
                      top={block.top}
                      left={box.left}
                      width={box.width}
                      height={block.height}
                      previewHeight={previewHeight}
                      selected={selection.has(fileKey(file[0]))}
                      selecting={selecting}
                      handlers={handlers}
                    />
                  );
                }
                const entry = box.item === null ? undefined : entryAt(model, box.item);
                if (!entry || box.item === null) {
                  return null;
                }
                const groupIndex = model.groupOf[box.item]!;
                const facts = model.timeline.groups[groupIndex]?.itemFacts?.[box.item - model.groupStart[groupIndex]!];
                return (
                  <ItemCell
                    key={entry[0]}
                    entry={entry}
                    name={facts?.[0] ?? ""}
                    sizeBytes={facts?.[1] ?? 0}
                    top={block.top}
                    left={box.left}
                    width={box.width}
                    height={block.height}
                    previewHeight={previewHeight}
                    selected={selection.has(entry[0])}
                    selecting={selecting}
                    handlers={handlers}
                  />
                );
              });
            }
            return block.tiles.map((tile) => {
              const entry = entryAt(model, tile.index);
              if (!entry) {
                return null;
              }
              return (
                <Tile
                  key={entry[0]}
                  entry={entry}
                  day={model.timeline.groups[model.groupOf[tile.index]!]?.day ?? null}
                  top={block.top}
                  left={tile.left}
                  width={tile.width}
                  height={block.height}
                  selected={selection.has(entry[0])}
                  handlers={handlers}
                />
              );
            });
          })}
        </div>
      </div>
      {grouped && layout.height > 0 && (
        <Scrubber
          layout={layout}
          scrollTop={scrollTop}
          viewportHeight={viewport.height || FALLBACK_HEIGHT}
          onScrollTo={scrollTo}
        />
      )}
    </div>
  );
}

function MonthHeading({ month, top, height }: { month: string; top: number; height: number }) {
  const { f } = useI18n();
  return (
    <h2 className="month" style={{ top, height }}>
      {f.monthHeading(month)}
    </h2>
  );
}
