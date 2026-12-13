import { describe, expect, it } from "vitest";
import { clampTree, fittedTree, keyedTree, SHOWN_MIN, TREE_MIN, TREE_STEP, widestTree } from "./treeWidth";

describe("the tree's width", () => {
  it("leaves the folder shown its room, and is never narrower than its least", () => {
    expect(widestTree(1040)).toBe(1040 - SHOWN_MIN);
    expect(widestTree(600)).toBe(TREE_MIN);
    expect(clampTree(120, 1040)).toBe(TREE_MIN);
    expect(clampTree(333.6, 1040)).toBe(334);
    expect(clampTree(900, 1040)).toBe(560);
  });

  it("moves by a step with the arrow keys, to its ends with Home and End", () => {
    expect(keyedTree("ArrowRight", 264, 1040)).toBe(264 + TREE_STEP);
    expect(keyedTree("ArrowLeft", 264, 1040)).toBe(264 - TREE_STEP);
    expect(keyedTree("ArrowLeft", 205, 1040)).toBe(TREE_MIN);
    expect(keyedTree("ArrowRight", 555, 1040)).toBe(560);
    expect(keyedTree("Home", 400, 1040)).toBe(TREE_MIN);
    expect(keyedTree("End", 264, 1040)).toBe(560);
    expect(keyedTree("ArrowUp", 264, 1040)).toBeNull();
  });

  it("fits the widest name on a double-click, and goes back to its default on the next", () => {
    // A name cut by 140 px: wide enough for it.
    expect(fittedTree(264, 140, 1040, null)).toBe(404);
    // Fitted already: back to the default.
    expect(fittedTree(404, 0, 1040, 404)).toBeNull();
    // Dragged wider than the names need: narrowed to them.
    expect(fittedTree(500, -96, 1040, 500)).toBe(404);
    // Never wider than the folder shown allows, nor narrower than the least.
    expect(fittedTree(264, 900, 1040, null)).toBe(560);
    expect(fittedTree(264, -200, 1040, null)).toBe(TREE_MIN);
  });
});
