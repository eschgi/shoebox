// How a click, a press and a drag on a tile go, as Settings › Clicks and selection says: one pure decision that every
// tile of every page and the settings' Try it share. Whatever is set, a double-click opens, Ctrl + click adds one or
// takes it away, Shift + click selects all between, Enter opens what has the focus and Space selects it.

import type { DragKeys } from "../api/backend";
import type { ClickPreset, ClickSettings, DragKey, HoldTime } from "../api/types";

/** As in Explorer, the default: one click selects, a double-click opens, a right-click opens Shoebox's menu. */
export const EXPLORER_CLICKS: ClickSettings = {
  preset: "explorer",
  photoClick: "select",
  fileClick: "select",
  folderClick: "select",
  whileSelected: "only",
  pressAndHold: "nothing",
  holdTime: "normal",
  rightClick: "menu",
  circles: "hover",
  emptyClickClears: true,
  drag: "move",
  fromExplorer: "move",
  toExplorer: "move",
  dragKey: "ctrlShift",
  tap: "select",
  touchHold: "menu",
};

/** As on a phone: one click opens; press and hold selects, and then a click adds one more. */
export const PHONE_CLICKS: ClickSettings = {
  ...EXPLORER_CLICKS,
  preset: "phone",
  photoClick: "open",
  fileClick: "open",
  folderClick: "open",
  whileSelected: "add",
  pressAndHold: "select",
  tap: "open",
  touchHold: "select",
};

export const CLICK_PRESETS: Record<Exclude<ClickPreset, "own">, ClickSettings> = {
  explorer: EXPLORER_CLICKS,
  phone: PHONE_CLICKS,
};

/** Every choice behind a preset, in the order Settings shows them. */
export const CLICK_CHOICES = [
  "photoClick",
  "fileClick",
  "folderClick",
  "whileSelected",
  "pressAndHold",
  "holdTime",
  "rightClick",
  "circles",
  "emptyClickClears",
  "drag",
  "fromExplorer",
  "toExplorer",
  "dragKey",
  "tap",
  "touchHold",
] as const satisfies readonly (keyof ClickSettings)[];

/** The choices changed by one, and the preset they now are: a preset's own when every choice is its, else the user's. */
export function choose<K extends (typeof CLICK_CHOICES)[number]>(
  clicks: ClickSettings,
  key: K,
  value: ClickSettings[K],
): ClickSettings {
  const next = { ...clicks, [key]: value };
  const same = (preset: ClickSettings) => CLICK_CHOICES.every((choice) => preset[choice] === next[choice]);
  return { ...next, preset: same(EXPLORER_CLICKS) ? "explorer" : same(PHONE_CLICKS) ? "phone" : "own" };
}

/** How long a press is held before it counts, in milliseconds. */
export const HOLD_MS: Record<HoldTime, number> = { short: 300, normal: 500, long: 800 };

/** What a tile shows: a photo or a video, another file, or a folder. */
export type TileKind = "item" | "file" | "folder";

/** What a click on a tile does: opens it, or selects it alone, one more or one less, or all from the last one to it. */
export type ClickAct = "open" | "only" | "toggle" | "range";

/** A click: the keys held, and whether a finger or a pen made it rather than the mouse. */
export interface ClickKeys {
  ctrl: boolean;
  shift: boolean;
  touch: boolean;
}

/** What one click (or a tap) on a tile does, with something selected or not. */
export function clickAct(clicks: ClickSettings, kind: TileKind, keys: ClickKeys, selecting: boolean): ClickAct {
  if (keys.ctrl) {
    return "toggle";
  }
  if (keys.shift) {
    return "range";
  }
  if (selecting && clicks.whileSelected !== "open") {
    return clicks.whileSelected === "add" ? "toggle" : "only";
  }
  const one = keys.touch
    ? clicks.tap
    : kind === "item"
      ? clicks.photoClick
      : kind === "file"
        ? clicks.fileClick
        : clicks.folderClick;
  return one === "open" ? "open" : "only";
}

/** What Space does on the tile that has the focus: it selects, with Ctrl one more or one less, with Shift a range. */
export function spaceAct(keys: { ctrl: boolean; shift: boolean }): ClickAct {
  return keys.ctrl ? "toggle" : keys.shift ? "range" : "only";
}

/** What a tile's menu was asked for with: the right mouse button, a finger or a pen held, or the keyboard. */
export type MenuWay = "right" | "touch" | "key";

/** What asking for a tile's menu does: Shoebox's menu, or the tile selected (one more or one less), as set. */
export function menuAct(clicks: ClickSettings, way: MenuWay): "menu" | "toggle" {
  if (way === "right") {
    return clicks.rightClick === "select" ? "toggle" : "menu";
  }
  if (way === "touch") {
    return clicks.touchHold === "select" ? "toggle" : "menu";
  }
  return "menu";
}

/** What the mouse held down on a tile does once held long enough; null when it does nothing. */
export function holdAct(clicks: ClickSettings): "menu" | "toggle" | null {
  return clicks.pressAndHold === "nothing" ? null : clicks.pressAndHold === "select" ? "toggle" : "menu";
}

export const NO_KEYS: DragKeys = { ctrl: false, shift: false, alt: false };

/** What a drag set to move, copy or ask does with these keys held, by the key that changes it: as in Explorer Ctrl
 * copies and Shift moves, whatever is set; else the one key set does the other of what is set, and asking stays
 * asking. */
export function keyedAct(mode: "move" | "copy" | "ask", key: DragKey, keys: DragKeys): "move" | "copy" | "ask" {
  if (key === "ctrlShift") {
    return keys.ctrl ? "copy" : keys.shift ? "move" : mode;
  }
  if (keys[key] && mode !== "ask") {
    return mode === "move" ? "copy" : "move";
  }
  return mode;
}

/** Which key held changes what a drag set to `mode` does now; null when none does. */
export function keyChanging(mode: "move" | "copy" | "ask", key: DragKey, keys: DragKeys): "ctrl" | "shift" | "alt" | null {
  if (key !== "ctrlShift") {
    return keys[key] && mode !== "ask" ? key : null;
  }
  if (keys.ctrl) {
    return mode === "copy" ? null : "ctrl";
  }
  if (keys.shift) {
    return mode === "move" ? null : "shift";
  }
  return null;
}

/** What a drag onto a folder of Shoebox does. */
export function dragAct(clicks: ClickSettings, keys: DragKeys): "move" | "copy" | "ask" {
  return keyedAct(clicks.drag, clicks.dragKey, keys);
}

/** What files and folders dropped from Explorer onto a folder of Shoebox do. */
export function dropAct(clicks: ClickSettings, keys: DragKeys): "move" | "copy" | "ask" {
  return keyedAct(clicks.fromExplorer, clicks.dragKey, keys);
}

/** What a drag out of the window into Explorer does, decided as it leaves the window: Explorer copies or moves. */
export function outAct(clicks: ClickSettings, keys: DragKeys): "move" | "copy" {
  return keyedAct(clicks.toExplorer, clicks.dragKey, keys) === "move" ? "move" : "copy";
}
