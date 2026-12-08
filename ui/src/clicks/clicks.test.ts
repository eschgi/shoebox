import { describe, expect, it } from "vitest";
import {
  choose,
  clickAct,
  dragAct,
  dropAct,
  EXPLORER_CLICKS,
  holdAct,
  keyChanging,
  menuAct,
  NO_KEYS,
  outAct,
  PHONE_CLICKS,
  spaceAct,
  type ClickKeys,
} from "./clicks";
import type { DragKeys } from "../api/backend";

const plain: ClickKeys = { ctrl: false, shift: false, touch: false };

/** These keys held while dragging, the rest not. */
function keys(held: Partial<DragKeys>): DragKeys {
  return { ...NO_KEYS, ...held };
}

describe("clickAct", () => {
  it("selects with one click and leaves opening to the double-click, as in Explorer", () => {
    for (const kind of ["item", "file", "folder"] as const) {
      expect(clickAct(EXPLORER_CLICKS, kind, plain, false)).toBe("only");
      expect(clickAct(EXPLORER_CLICKS, kind, plain, true)).toBe("only");
    }
  });

  it("opens with one click, and adds one more once something is selected, as on a phone", () => {
    expect(clickAct(PHONE_CLICKS, "item", plain, false)).toBe("open");
    expect(clickAct(PHONE_CLICKS, "folder", plain, false)).toBe("open");
    expect(clickAct(PHONE_CLICKS, "file", plain, true)).toBe("toggle");
  });

  it("goes by the kind of tile: photos may open while files and folders select", () => {
    const own = { ...EXPLORER_CLICKS, preset: "own" as const, photoClick: "open" as const };
    expect(clickAct(own, "item", plain, false)).toBe("open");
    expect(clickAct(own, "file", plain, false)).toBe("only");
    expect(clickAct(own, "folder", plain, false)).toBe("only");
  });

  it("still opens while something is selected, when set so", () => {
    const own = { ...PHONE_CLICKS, preset: "own" as const, whileSelected: "open" as const, fileClick: "select" as const };
    expect(clickAct(own, "item", plain, true)).toBe("open");
    expect(clickAct(own, "file", plain, true)).toBe("only");
  });

  it("keeps Ctrl and Shift as they are, whatever is set", () => {
    for (const clicks of [EXPLORER_CLICKS, PHONE_CLICKS]) {
      expect(clickAct(clicks, "item", { ...plain, ctrl: true }, false)).toBe("toggle");
      expect(clickAct(clicks, "folder", { ...plain, shift: true }, true)).toBe("range");
    }
  });

  it("takes a tap as set for the touchscreen, not for the mouse", () => {
    const own = { ...EXPLORER_CLICKS, preset: "own" as const, tap: "open" as const };
    expect(clickAct(own, "item", { ...plain, touch: true }, false)).toBe("open");
    expect(clickAct(own, "item", plain, false)).toBe("only");
    expect(clickAct(PHONE_CLICKS, "file", { ...plain, touch: true }, true)).toBe("toggle");
  });
});

describe("the other ways", () => {
  it("selects with Space, one more with Ctrl and a range with Shift", () => {
    expect(spaceAct({ ctrl: false, shift: false })).toBe("only");
    expect(spaceAct({ ctrl: true, shift: false })).toBe("toggle");
    expect(spaceAct({ ctrl: false, shift: true })).toBe("range");
  });

  it("opens the menu or selects with the right button and a finger held, and always the menu by the keyboard", () => {
    expect(menuAct(EXPLORER_CLICKS, "right")).toBe("menu");
    expect(menuAct(EXPLORER_CLICKS, "touch")).toBe("menu");
    expect(menuAct(PHONE_CLICKS, "touch")).toBe("toggle");
    const own = { ...EXPLORER_CLICKS, preset: "own" as const, rightClick: "select" as const };
    expect(menuAct(own, "right")).toBe("toggle");
    expect(menuAct(own, "key")).toBe("menu");
  });

  it("does nothing with the mouse held unless set to", () => {
    expect(holdAct(EXPLORER_CLICKS)).toBeNull();
    expect(holdAct(PHONE_CLICKS)).toBe("toggle");
    expect(holdAct({ ...EXPLORER_CLICKS, pressAndHold: "menu" })).toBe("menu");
  });

  it("drags as set, Ctrl copying and Shift moving whatever is set", () => {
    expect(dragAct(EXPLORER_CLICKS, NO_KEYS)).toBe("move");
    const copying = { ...EXPLORER_CLICKS, drag: "copy" as const };
    expect(dragAct(copying, NO_KEYS)).toBe("copy");
    expect(dragAct(copying, keys({ shift: true }))).toBe("move");
    const asking = { ...EXPLORER_CLICKS, drag: "ask" as const };
    expect(dragAct(asking, NO_KEYS)).toBe("ask");
    expect(dragAct(asking, keys({ ctrl: true }))).toBe("copy");
    // Alt means nothing unless it is the key set.
    expect(dragAct(EXPLORER_CLICKS, keys({ alt: true }))).toBe("move");
  });

  it("lets the one key set do the other of what is set, for every drag", () => {
    const alt = { ...EXPLORER_CLICKS, dragKey: "alt" as const };
    expect(dragAct(alt, keys({ alt: true }))).toBe("copy");
    // Ctrl and Shift then change nothing.
    expect(dragAct(alt, keys({ ctrl: true }))).toBe("move");
    expect(dragAct(alt, keys({ shift: true }))).toBe("move");
    expect(dragAct({ ...alt, drag: "ask" }, keys({ alt: true }))).toBe("ask");
    const shift = { ...EXPLORER_CLICKS, dragKey: "shift" as const, fromExplorer: "move" as const };
    expect(dropAct(shift, NO_KEYS)).toBe("move");
    expect(dropAct(shift, keys({ shift: true }))).toBe("copy");
    expect(keyChanging("move", "shift", keys({ shift: true }))).toBe("shift");
    expect(keyChanging("ask", "shift", keys({ shift: true }))).toBeNull();
    expect(keyChanging("copy", "ctrlShift", keys({ ctrl: true }))).toBeNull();
    expect(keyChanging("copy", "ctrlShift", keys({ shift: true }))).toBe("shift");
  });

  it("moves into Explorer unless set to copy, and the key held as it leaves the window changes it", () => {
    expect(outAct(EXPLORER_CLICKS, NO_KEYS)).toBe("move");
    expect(outAct(EXPLORER_CLICKS, keys({ ctrl: true }))).toBe("copy");
    expect(dropAct(EXPLORER_CLICKS, NO_KEYS)).toBe("move");
    const copying = { ...EXPLORER_CLICKS, toExplorer: "copy" as const };
    expect(outAct(copying, NO_KEYS)).toBe("copy");
    expect(outAct(copying, keys({ shift: true }))).toBe("move");
    expect(outAct({ ...copying, dragKey: "ctrl" }, keys({ ctrl: true }))).toBe("move");
    expect(outAct({ ...copying, dragKey: "alt" }, keys({ shift: true }))).toBe("copy");
  });
});

describe("choose", () => {
  it("makes any change the user's own, and a change back the preset again", () => {
    const own = choose(EXPLORER_CLICKS, "circles", "always");
    expect(own.preset).toBe("own");
    expect(own.circles).toBe("always");
    expect(choose(own, "circles", "hover").preset).toBe("explorer");
    let phone = EXPLORER_CLICKS;
    for (const key of ["photoClick", "fileClick", "folderClick", "tap"] as const) {
      phone = choose(phone, key, "open");
    }
    phone = choose(phone, "whileSelected", "add");
    phone = choose(phone, "pressAndHold", "select");
    expect(choose(phone, "touchHold", "select")).toEqual(PHONE_CLICKS);
  });
});
