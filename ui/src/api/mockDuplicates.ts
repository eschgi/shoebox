// Duplicates in the mock: the stand-in photos are shared by many items, so items showing the same one stand for
// photos that look alike, the first such pair for copies the same byte for byte, and two PDFs for files that are.
// The setting decides how many of the look-alikes show, as a looser distance finds more in the app.

import type { MockItem } from "./mockLibrary";
import type { MockFile } from "./mockFiles";
import type { DuplicateGroup, DuplicateMember, SimilarDuplicates } from "./types";

/** How many groups of look-alikes each setting shows. */
const LOOK_ALIKES: Record<SimilarDuplicates, number> = { off: 0, strict: 2, normal: 4, loose: 6 };

export interface MockDuplicateSource {
  items: readonly MockItem[];
  files: readonly MockFile[];
  similar: SimilarDuplicates;
  /** Pairs kept both of, as `smaller|larger` keys. */
  dismissed: ReadonlySet<string>;
  folderOfItem(item: MockItem): { id: number; path: string };
  folderIdOfFile(file: MockFile): number;
  albumsOf(itemId: number): number;
}

export function pairKey(a: number, b: number): string {
  return `${Math.min(a, b)}|${Math.max(a, b)}`;
}

function itemMember(source: MockDuplicateSource, item: MockItem, copyOf?: MockItem): DuplicateMember {
  const folder = source.folderOfItem(item);
  const like = copyOf ?? item;
  return {
    key: item.id,
    itemKind: item.kind,
    fileKind: null,
    // A copy the same byte for byte has the original's type.
    name: copyOf ? item.fileName.replace(/\.[^.]+$/, /\.[^.]+$/.exec(copyOf.fileName)?.[0] ?? "") : item.fileName,
    folderId: folder.id,
    folder: folder.path,
    sizeBytes: like.sizeBytes,
    modifiedAt: item.modifiedAt,
    addedAt: item.addedAt,
    stamp: item.stamp,
    width: like.width,
    height: like.height,
    durationMs: item.kind === "video" ? item.durationMs : null,
    format: like.format,
    takenLocal: item.takenLocal,
    camera: item.camera ? [item.camera.make, item.camera.model].filter(Boolean).join(" ") : null,
    details: item.camera ? 7 : 1,
    albums: source.albumsOf(item.id),
  };
}

function fileMember(source: MockDuplicateSource, file: MockFile, copyOf: MockFile): DuplicateMember {
  return {
    key: -file.id,
    itemKind: null,
    fileKind: file.kind,
    name: file.name,
    folderId: source.folderIdOfFile(file),
    folder: file.folderPath,
    sizeBytes: copyOf.sizeBytes,
    modifiedAt: file.modifiedAt,
    addedAt: file.addedAt,
    stamp: file.stamp,
    width: null,
    height: null,
    durationMs: null,
    format: null,
    takenLocal: null,
    camera: null,
    details: 0,
    albums: 0,
  };
}

/** The one to keep, as the core suggests it: the most pixels, the largest, the most details, the one found first. */
export function suggestKeep(members: readonly DuplicateMember[]): number {
  const ranked = [...members].sort(
    (a, b) =>
      (b.width ?? 0) * (b.height ?? 0) - (a.width ?? 0) * (a.height ?? 0) ||
      b.sizeBytes - a.sizeBytes ||
      b.details - a.details ||
      a.addedAt.localeCompare(b.addedAt) ||
      Math.abs(a.key) - Math.abs(b.key),
  );
  return ranked[0]?.key ?? 0;
}

/** Whether no two of the members were kept both of. */
function allDismissed(members: readonly DuplicateMember[], dismissed: ReadonlySet<string>): boolean {
  return members.every((a, index) => members.slice(index + 1).every((b) => dismissed.has(pairKey(a.key, b.key))));
}

export function mockDuplicates(source: MockDuplicateSource): DuplicateGroup[] {
  const groups: { members: DuplicateMember[]; identical: boolean; when: string }[] = [];
  const byPhoto = new Map<string, MockItem[]>();
  for (const item of [...source.items].sort((a, b) => b.takenLocal.localeCompare(a.takenLocal))) {
    const key = `${item.kind}|${item.photo}`;
    byPhoto.set(key, [...(byPhoto.get(key) ?? []), item]);
  }
  const alike = [...byPhoto.values()].filter((items) => items.length > 1);
  // The first pair: copies the same byte for byte; then as many look-alikes as the setting finds.
  const [copies, ...others] = alike;
  if (copies) {
    const [original, copy] = copies;
    groups.push({
      members: [itemMember(source, original!), itemMember(source, copy!, original)],
      identical: true,
      when: original!.takenLocal,
    });
  }
  for (const items of others.slice(0, LOOK_ALIKES[source.similar])) {
    const members = items.slice(0, 3).map((item) => itemMember(source, item));
    groups.push({ members, identical: false, when: items[0]!.takenLocal });
  }
  const pdfs = source.files.filter((file) => file.kind === "pdf");
  if (pdfs.length > 1) {
    const [first, second] = pdfs;
    groups.push({
      members: [fileMember(source, first!, first!), fileMember(source, second!, first!)],
      identical: true,
      when: first!.modifiedAt,
    });
  }
  return groups
    .filter((group) => !allDismissed(group.members, source.dismissed))
    .sort((a, b) => b.when.localeCompare(a.when))
    .map(({ members, identical }) => ({
      key: Math.min(...members.map((member) => member.key)),
      identical,
      keep: suggestKeep(members),
      members,
    }));
}
