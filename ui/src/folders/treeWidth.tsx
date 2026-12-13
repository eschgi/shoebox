// The width of the page Folders' tree, which the line between it and the folder shown sets, as in Explorer: dragged,
// moved with the arrow keys, or fitted to the widest name by a double-click. This PC remembers it; until it is set,
// the tree takes the width of its CSS. A window too small for it narrows the tree for the time being: the CSS keeps the
// folder shown its room (`folders.css`, `.folder-tree[data-sized]`).

import { useCallback, useEffect, useState, type KeyboardEvent, type PointerEvent, type RefObject } from "react";
import { useI18n } from "../i18n/i18n";

/** The narrowest the tree is. */
export const TREE_MIN = 200;
/** The room the folder shown keeps beside the tree. */
export const SHOWN_MIN = 480;
/** How far an arrow key moves the line. */
export const TREE_STEP = 16;

const WIDTH_KEY = "shoebox.folders.treeWidth";

/** The widest the tree may be in a page this wide. */
export function widestTree(pageWidth: number): number {
  return Math.max(TREE_MIN, Math.floor(pageWidth - SHOWN_MIN));
}

/** A width the tree may take in a page this wide. */
export function clampTree(width: number, pageWidth: number): number {
  return Math.min(Math.max(Math.round(width), TREE_MIN), widestTree(pageWidth));
}

/** Where a key moves the line from the tree's width, or null for a key that does not. */
export function keyedTree(key: string, width: number, pageWidth: number): number | null {
  switch (key) {
    case "ArrowLeft":
      return clampTree(width - TREE_STEP, pageWidth);
    case "ArrowRight":
      return clampTree(width + TREE_STEP, pageWidth);
    case "Home":
      return TREE_MIN;
    case "End":
      return widestTree(pageWidth);
    default:
      return null;
  }
}

/**
 * What a double-click on the line makes of the tree: just wide enough for the widest name (`short` is how much wider
 * it has to be for it, less than nothing where there is room to spare), or, where it is set to that already, back to
 * its default width (null).
 */
export function fittedTree(width: number, short: number, pageWidth: number, stored: number | null): number | null {
  const fitted = clampTree(width + short, pageWidth);
  return stored !== null && Math.abs(stored - fitted) <= 1 ? null : fitted;
}

/** The width this PC remembers for the tree, null until one is set. */
function readWidth(): number | null {
  try {
    const stored = Number(localStorage.getItem(WIDTH_KEY));
    return Number.isFinite(stored) && stored >= TREE_MIN ? stored : null;
  } catch {
    return null;
  }
}

/** The tree's width, as set and remembered; null for its default. The second sets it, and remembers it if asked. */
export function useTreeWidth(): [number | null, (width: number | null, remember: boolean) => void] {
  const [width, setWidth] = useState(readWidth);
  const change = useCallback((next: number | null, remember: boolean) => {
    setWidth(next);
    if (!remember) {
      return;
    }
    try {
      if (next === null) {
        localStorage.removeItem(WIDTH_KEY);
      } else {
        localStorage.setItem(WIDTH_KEY, String(next));
      }
    } catch {
      // Not remembered: the tree opens at the width it had before.
    }
  }, []);
  return [width, change];
}

/** How wide the tree is and the page it is in, as laid out. */
function useMeasured(tree: RefObject<HTMLElement | null>): { width: number; page: number } {
  const [measured, setMeasured] = useState({ width: 0, page: 0 });
  useEffect(() => {
    const element = tree.current;
    const page = element?.parentElement;
    if (!element || !page) {
      return;
    }
    const measure = () => setMeasured({ width: element.offsetWidth, page: page.clientWidth });
    measure();
    if (typeof ResizeObserver === "undefined") {
      return;
    }
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    observer.observe(page);
    return () => observer.disconnect();
  }, [tree]);
  return measured;
}

/** How much wider the tree has to be for its widest name: less than nothing where every name has room to spare. */
function shortOf(tree: HTMLElement): number {
  let short = -Infinity;
  for (const name of tree.querySelectorAll<HTMLElement>(".folder-tree-name")) {
    // A name cut off is as wide as it scrolls; one that is not, as wide as its text (it takes the row's room).
    let natural = name.scrollWidth;
    if (natural <= name.clientWidth) {
      const range = document.createRange();
      range.selectNodeContents(name);
      natural = typeof range.getBoundingClientRect === "function" ? Math.ceil(range.getBoundingClientRect().width) : 0;
    }
    short = Math.max(short, natural - name.clientWidth);
  }
  return Number.isFinite(short) ? short : 0;
}

/** The line between the tree and the folder shown: a drag moves it, as do the arrow keys; a double-click fits it. */
export function TreeResizer({
  tree,
  width,
  onWidth,
}: {
  tree: RefObject<HTMLElement | null>;
  width: number | null;
  onWidth(width: number | null, remember: boolean): void;
}) {
  const { t } = useI18n();
  const measured = useMeasured(tree);
  const [dragging, setDragging] = useState(false);
  const pageWidth = () => tree.current?.parentElement?.clientWidth ?? measured.page;
  const shownWidth = () => tree.current?.offsetWidth ?? measured.width;

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) {
      return;
    }
    event.preventDefault();
    const handle = event.currentTarget;
    handle.setPointerCapture(event.pointerId);
    handle.focus({ preventScroll: true });
    const startX = event.clientX;
    const startWidth = shownWidth();
    let last = startWidth;
    setDragging(true);
    const move = (moved: globalThis.PointerEvent) => {
      last = clampTree(startWidth + moved.clientX - startX, pageWidth());
      onWidth(last, false);
    };
    const end = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", end);
      handle.removeEventListener("pointercancel", end);
      setDragging(false);
      if (last !== startWidth) {
        onWidth(last, true);
      }
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", end);
    handle.addEventListener("pointercancel", end);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const next = keyedTree(event.key, shownWidth(), pageWidth());
    if (next !== null) {
      event.preventDefault();
      onWidth(next, true);
    }
  };

  const onDoubleClick = () => {
    const element = tree.current;
    if (element) {
      onWidth(fittedTree(element.offsetWidth, shortOf(element), pageWidth(), width), true);
    }
  };

  return (
    // A window splitter (WAI-ARIA): focusable, with its value, moved by the arrow keys.
    <div
      className="folder-tree-resize"
      role="separator"
      aria-orientation="vertical"
      aria-label={t.resizeFolders}
      aria-valuemin={TREE_MIN}
      aria-valuemax={widestTree(measured.page)}
      aria-valuenow={measured.width || (width ?? TREE_MIN)}
      tabIndex={0}
      data-dragging={dragging || undefined}
      onPointerDown={onPointerDown}
      onDoubleClick={onDoubleClick}
      onKeyDown={onKeyDown}
    />
  );
}
