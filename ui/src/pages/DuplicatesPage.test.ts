import { describe, expect, it } from "vitest";
import type { DuplicateGroup, DuplicateMember } from "../api/types";
import { bytesToFree, keptOf, resolutionOf } from "./DuplicatesPage";

function member(key: number, sizeBytes: number): DuplicateMember {
  return {
    key,
    itemKind: "photo",
    fileKind: null,
    name: `IMG_${key}.jpg`,
    folderId: 1,
    folder: "C:\\Pictures",
    sizeBytes,
    modifiedAt: "2026-11-01T10:00:00Z",
    addedAt: "2026-11-01T10:00:00Z",
    stamp: 1,
    width: 4000,
    height: 3000,
    durationMs: null,
    format: "JPEG",
    takenLocal: "2026-11-01T11:00:00",
    camera: null,
    details: 1,
    albums: 0,
  };
}

const group: DuplicateGroup = {
  key: 1,
  identical: false,
  keep: 2,
  members: [member(1, 100), member(2, 300), member(3, 50)],
};

describe("the choices on the page Duplicates", () => {
  it("keeps the one suggested until the user chooses", () => {
    expect([...keptOf(group, new Map())]).toEqual([2]);
    expect(resolutionOf(group, new Map())).toEqual({ keep: [2], recycle: [1, 3] });
    expect(bytesToFree([group], new Map())).toBe(150);
  });

  it("keeps what the user chose, and falls back to the one suggested when none of it is left", () => {
    const chosen = new Map([[1, new Set([1, 3])]]);
    expect(resolutionOf(group, chosen)).toEqual({ keep: [1, 3], recycle: [2] });
    expect(bytesToFree([group], chosen)).toBe(300);
    expect([...keptOf(group, new Map([[1, new Set([9])]]))]).toEqual([2]);
  });
});
