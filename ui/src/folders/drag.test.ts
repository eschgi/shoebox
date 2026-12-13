import { describe, expect, it } from "vitest";
import type { FolderNode } from "../api/types";
import { verdictOf, type DragPayload } from "./drag";
import { folderTree } from "./tree";

const node = (id: number, name: string, parentId: number | null): FolderNode => ({
  id,
  libraryFolderId: 1,
  parentId,
  name,
  path: name,
  items: 0,
  files: 0,
  firstDay: null,
  lastDay: null,
  coverItemId: null,
  coverStamp: null,
});

// Pictures › Trips › Rome, and Pictures › Garden.
const tree = folderTree([node(1, "Pictures", null), node(2, "Trips", 1), node(3, "Rome", 2), node(4, "Garden", 1)]);
const folder = (id: number) => tree.byId.get(id)!;
const dragged = (selection: DragPayload["selection"], from: number): DragPayload => ({
  selection,
  count: 1,
  name: null,
  previews: [],
  from: [from],
});

describe("what a drop onto a folder does", () => {
  it("moves, copies or asks, as set", () => {
    const trips = dragged({ folders: [2] }, 1);
    expect(verdictOf(trips, folder(4), tree, "move")).toBe("move");
    expect(verdictOf(trips, folder(4), tree, "copy")).toBe("copy");
    expect(verdictOf(trips, folder(4), tree, "ask")).toBe("ask");
  });

  it("puts a folder neither into itself nor below it", () => {
    const trips = dragged({ folders: [2] }, 1);
    expect(verdictOf(trips, folder(2), tree, "move")).toBe("itself");
    expect(verdictOf(trips, folder(3), tree, "copy")).toBe("itself");
    expect(verdictOf(trips, folder(3), tree, "ask")).toBe("itself");
  });

  it("does nothing where it already is, but a copy goes there numbered", () => {
    const photos = dragged({ items: [7, 8] }, 3);
    expect(verdictOf(photos, folder(3), tree, "move")).toBe("here");
    expect(verdictOf(photos, folder(3), tree, "ask")).toBe("here");
    expect(verdictOf(photos, folder(3), tree, "copy")).toBe("copy");
  });
});
