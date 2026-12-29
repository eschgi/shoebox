import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createMockBackend, type MockBackend } from "./api/mock";
import { App } from "./App";
import { EXPLORER_CLICKS, PHONE_CLICKS } from "./clicks/clicks";

/** The tiles of the page shown: its grid, not the tree beside it. */
function grid() {
  return within(document.getElementById("timeline")!);
}

let backend: MockBackend | null = null;

function start(options: Parameters<typeof createMockBackend>[0] = {}) {
  backend = createMockBackend({ tick: false, ...options });
  render(<App backend={backend} />);
  return backend;
}

/** `Date` on a clock that reads `at` when it is made and goes on at time's own pace, as a copy that takes time needs:
 * fake timers' clock falls behind while the tests keep the thread busy. */
function dateFrom(at: string): DateConstructor {
  const RealDate = Date;
  const shift = RealDate.parse(at) - RealDate.now();
  const now = () => RealDate.now() + shift;
  return new Proxy(RealDate, {
    construct: (target, args, newTarget) => Reflect.construct(target, args.length === 0 ? [now()] : args, newTarget),
    apply: () => new RealDate(now()).toString(),
    get: (target, property, receiver) => (property === "now" ? now : Reflect.get(target, property, receiver)),
  });
}

// The mock dates what arrived from a phone, and some files, from now: on a clock set to the afternoon it was made for,
// each day of the timeline holds the same items and files whatever the day the tests run on.
beforeEach(() => {
  vi.stubGlobal("Date", dateFrom("2026-11-30T16:00:00Z"));
});

afterEach(() => {
  backend?.dispose();
  backend = null;
  vi.unstubAllGlobals();
});

/** A file of the library that is no photo or video, by its name: its id, if it is there. */
async function fileNamed(mock: MockBackend, name: string): Promise<number | undefined> {
  const timeline = await mock.timeline({ sort: "name", order: "asc", show: "everything", album: null, search: null });
  return timeline.groups.flatMap((group) => group.files ?? []).find((file) => file[2] === name)?.[0];
}

describe("the timeline", () => {
  it("shows the library by day, and a day's circle selects the whole day", async () => {
    const user = userEvent.setup();
    start();
    expect(await screen.findByRole("heading", { level: 1, name: "Timeline" })).toBeInTheDocument();
    expect(await screen.findByRole("heading", { name: "November 2026" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Saturday 28 November" })).toBeInTheDocument();

    const day = screen.getByRole("button", { name: "Select all 9 items of Saturday 28 November" });
    await user.click(day);

    expect(screen.getByText("9 selected")).toBeInTheDocument();
    expect(screen.getByText(/^from Saturday 28 November/)).toBeInTheDocument();
    expect(screen.getByText("9 items · 9 selected")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Add to album/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Deselect all 9 items of Saturday 28 November" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    await user.click(screen.getByRole("button", { name: "Clear the selection" }));
    expect(screen.queryByText("9 selected")).not.toBeInTheDocument();
  });

  it("selects with a click as in Explorer, and opens with a double-click or Enter", async () => {
    const user = userEvent.setup();
    start();
    const tiles = await screen.findAllByRole("button", { name: /^(Photo|Video) of / });
    // A click selects the tile alone, Ctrl one more.
    await user.click(tiles[0]!);
    expect(screen.getByText("1 selected")).toBeInTheDocument();
    await user.click(tiles[1]!);
    expect(screen.getByText("1 selected")).toBeInTheDocument();
    expect(tiles[0]).toHaveAttribute("aria-pressed", "false");
    expect(tiles[1]).toHaveAttribute("aria-pressed", "true");
    await user.keyboard("{Control>}");
    await user.click(tiles[2]!);
    await user.keyboard("{/Control}");
    expect(screen.getByText("2 selected")).toBeInTheDocument();
    // A press where there is nothing clears it.
    await user.pointer({ keys: "[MouseLeft]", target: document.getElementById("timeline")! });
    expect(screen.queryByText("2 selected")).not.toBeInTheDocument();

    // Enter opens the tile that has the focus, and so does a double-click.
    tiles[3]!.focus();
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("button", { name: "Open in the default app" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Open in the default app" })).not.toBeInTheDocument());
    await user.dblClick(tiles[4]!);
    expect(await screen.findByRole("button", { name: "Open in the default app" })).toBeInTheDocument();
  });

  it("selects an item by its circle and a range with Shift", async () => {
    const user = userEvent.setup();
    start();
    const checks = await screen.findAllByRole("button", { name: /^Select the (photo|video) of / });
    await user.click(checks[0]!);
    expect(screen.getByText("1 selected")).toBeInTheDocument();
    await user.keyboard("{Shift>}");
    await user.click(checks[3]!);
    await user.keyboard("{/Shift}");
    expect(screen.getByText("4 selected")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Select all 9 items of Saturday 28 November" })).toHaveAttribute(
      "aria-pressed",
      "mixed",
    );
  });

  it("adds the selection to a new album named after the day", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Select all 9 items of Saturday 28 November" }));
    await user.click(screen.getByRole("button", { name: /Add to album/ }));
    const picker = screen.getByRole("dialog", { name: "Add to album" });
    expect(within(picker).getByText("Add 9 items to")).toBeInTheDocument();
    await user.click(within(picker).getByRole("option", { name: /^New album/ }));
    expect(await screen.findByText("Added 9 items to 28 November 2026")).toBeInTheDocument();
    expect(screen.queryByText("9 selected")).not.toBeInTheDocument();
  });

  it("groups by month from the sort menu, and a month's circle selects the whole month", async () => {
    const user = userEvent.setup();
    const mock = start();
    const shown = await mock.timeline({ sort: "taken", order: "desc", show: "all", album: null });
    const november = shown.groups
      .filter((group) => group.day?.startsWith("2026-11"))
      .reduce((sum, group) => sum + group.items.length, 0);
    expect(shown.groups.filter((group) => group.day?.startsWith("2026-11")).length).toBeGreaterThan(1);

    await user.click(await screen.findByRole("button", { name: "Sort: Date taken, Newest first" }));
    await user.click(screen.getByRole("menuitemradio", { name: "Month" }));

    const month = await screen.findByRole("button", { name: `Select all ${november} items of November 2026` });
    expect(screen.getByRole("heading", { name: "November 2026" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Saturday 28 November" })).not.toBeInTheDocument();
    expect((await mock.settings()).groupBy).toBe("month");

    await user.click(month);
    expect(screen.getByText(`${november} selected`)).toBeInTheDocument();
    expect(screen.getByText("from November 2026")).toBeInTheDocument();
    expect(screen.getByText(`${november} items · ${november} selected`)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Add to album/ }));
    const picker = screen.getByRole("dialog", { name: "Add to album" });
    await user.click(within(picker).getByRole("option", { name: /^New album/ }));
    expect(await screen.findByText(`Added ${november} items to November 2026`)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Sort: Date taken, Newest first" }));
    await user.click(screen.getByRole("menuitemradio", { name: "Day" }));
    expect(await screen.findByRole("heading", { name: "Saturday 28 November" })).toBeInTheDocument();
  });

  it("groups only while sorted by a date", async () => {
    const user = userEvent.setup();
    start({ settings: { groupBy: "month", sort: "name", order: "asc" } });
    await user.click(await screen.findByRole("button", { name: "Sort: Name, A to Z" }));
    expect(screen.getByRole("menuitemradio", { name: "Month" })).toBeDisabled();
    expect(screen.getByRole("menuitemradio", { name: "Month" })).toHaveAttribute("aria-checked", "true");
    expect(screen.queryByRole("heading", { name: "November 2026" })).not.toBeInTheDocument();
  });
});

describe("clicks", () => {
  it("opens Shoebox's menu with a right-click, for the tile or for all that is selected", async () => {
    const user = userEvent.setup();
    start();
    const tiles = await screen.findAllByRole("button", { name: /^(Photo|Video) of / });
    await user.pointer({ keys: "[MouseRight]", target: tiles[0]! });
    const menu = await screen.findByRole("menu");
    expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
      "OpenEnter",
      "Slideshow from here",
      "Open in the default app",
      "Add to album",
      "Show in Folders",
      "Show in Explorer",
      "Rotate left",
      "Rotate right",
      "Change the date taken…",
      "Copy to…",
      "Move to…",
      "Rename…F2",
      "Copy pathCtrl+Shift+C",
      "Move to the Recycle BinDel",
    ]);
    // The right-click selected the tile, as in Explorer.
    expect(screen.getByText("1 selected")).toBeInTheDocument();
    await user.click(within(menu).getByRole("menuitem", { name: /^Rename/ }));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(await screen.findByRole("dialog", { name: "Rename" })).toBeInTheDocument();
    await user.keyboard("{Escape}");

    // On one of several selected, it is for all of them; Esc closes it and keeps them.
    await user.keyboard("{Control>}");
    await user.click(tiles[1]!);
    await user.keyboard("{/Control}");
    await user.pointer({ keys: "[MouseRight]", target: tiles[1]! });
    const several = await screen.findByRole("menu", { name: "2 selected" });
    expect(within(several).getByRole("menuitem", { name: "Slideshow of these" })).toBeInTheDocument();
    expect(within(several).queryByRole("menuitem", { name: /^Rename/ })).not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(screen.getByText("2 selected")).toBeInTheDocument();
  });

  it("renames with F2 and copies the path with Ctrl+Shift+C", async () => {
    const user = userEvent.setup();
    start();
    const tiles = await screen.findAllByRole("button", { name: /^(Photo|Video) of / });
    await user.click(tiles[0]!);
    await user.keyboard("{F2}");
    expect(await screen.findByRole("dialog", { name: "Rename" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.keyboard("{Control>}{Shift>}C{/Shift}{/Control}");
    expect(await screen.findByText("Copied the path")).toBeInTheDocument();
    // The item's own path, as the backend gives it.
    expect(await navigator.clipboard.readText()).toMatch(/^[A-Z]:\\.+\\[^\\]+\.\w+$/);
  });

  it("goes as on a phone when set so: a click opens, a press held selects, and then a click adds", async () => {
    const user = userEvent.setup();
    start({ settings: { clicks: PHONE_CLICKS } });
    const tiles = await screen.findAllByRole("button", { name: /^(Photo|Video) of / });
    await user.click(tiles[0]!);
    expect(await screen.findByRole("button", { name: "Open in the default app" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Open in the default app" })).not.toBeInTheDocument());

    await user.pointer({ keys: "[MouseLeft>]", target: tiles[1]! });
    await act(() => new Promise((resolve) => setTimeout(resolve, 650)));
    await user.pointer({ keys: "[/MouseLeft]", target: tiles[1]! });
    expect(screen.getByText("1 selected")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open in the default app" })).not.toBeInTheDocument();
    await user.click(tiles[2]!);
    expect(screen.getByText("2 selected")).toBeInTheDocument();
    await user.click(tiles[1]!);
    expect(screen.getByText("1 selected")).toBeInTheDocument();
  });

  it("is set in Settings, where Try it does what is set", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await user.click(await screen.findByRole("tab", { name: "Clicks and selection" }));
    const card = (await screen.findByRole("heading", { name: "Clicks and selection" })).closest("section")!;
    const inCard = within(card as HTMLElement);
    expect(inCard.getByRole("radio", { name: /^As in Explorer/ })).toHaveAttribute("aria-checked", "true");
    await user.click(inCard.getByRole("button", { name: "Alps.jpg" }));
    expect(inCard.getByRole("status")).toHaveTextContent("Click: selected Alps.jpg");
    await user.dblClick(inCard.getByRole("button", { name: "Tickets.pdf" }));
    expect(inCard.getByRole("status")).toHaveTextContent("Double-click: Tickets.pdf opens in its own program");

    await user.click(inCard.getByRole("radio", { name: /^As on a phone/ }));
    expect(inCard.getByRole("radio", { name: /^As on a phone/ })).toHaveAttribute("aria-checked", "true");
    await user.click(inCard.getByRole("button", { name: "Trips" }));
    expect(inCard.getByRole("status")).toHaveTextContent("Click: the folder Trips opens");

    // Any choice of one's own makes the preset My own.
    const rightClick = inCard.getByRole("group", { name: "Right-click" });
    await user.click(within(rightClick).getByRole("button", { name: "Selects it" }));
    expect(inCard.getByRole("radio", { name: /^My own/ })).toHaveAttribute("aria-checked", "true");
    await user.pointer({ keys: "[MouseRight]", target: inCard.getByRole("button", { name: "Lake.jpg" }) });
    expect(inCard.getByRole("status")).toHaveTextContent("Right-click: added Lake.jpg");
    expect(inCard.queryByRole("group", { name: "How long to hold" })).toBeInTheDocument();
    await waitFor(async () => expect((await mock.settings()).clicks).toEqual({ ...PHONE_CLICKS, preset: "own", rightClick: "select" }));
  });

  it("asks what a drop does when set to, and moves in what Explorer drops when set to", async () => {
    const user = userEvent.setup();
    const mock = start({ settings: { clicks: { ...EXPLORER_CLICKS, preset: "own", drag: "ask", fromExplorer: "move" } } });
    await user.click(await screen.findByRole("button", { name: "Folders" }));
    const tree = await screen.findByRole("navigation", { name: "Folders" });
    await user.click(within(tree).getByRole("button", { name: /^Pictures/ }));
    expect(await screen.findByRole("heading", { level: 1, name: "Pictures" })).toBeInTheDocument();
    const row = (name: string) =>
      within(tree)
        .getByRole("button", { name: new RegExp(`^${name}`) })
        .closest<HTMLElement>(".folder-tree-row")!;
    const before = document.elementFromPoint;
    let under: Element | null = null;
    document.elementFromPoint = () => under;
    try {
      const tile = grid().getByRole("button", { name: /^Saved Pictures/ });
      under = row("Videos");
      await user.pointer([
        { keys: "[MouseLeft>]", target: tile, coords: { clientX: 10, clientY: 10 } },
        { target: row("Videos"), coords: { clientX: 60, clientY: 40 } },
        { keys: "[/MouseLeft]", target: row("Videos"), coords: { clientX: 60, clientY: 40 } },
      ]);
      const asking = await screen.findByRole("menu", { name: "Saved Pictures into Videos" });
      expect(within(asking).getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
        "Move here",
        "Copy here",
        "Cancel",
      ]);
      await user.click(within(asking).getByRole("menuitem", { name: "Copy here" }));
      expect(await screen.findByText("Copied 1 folder to C:\\Users\\Anna\\Videos")).toBeInTheDocument();
      expect(grid().getByRole("button", { name: /^Saved Pictures/ })).toBeInTheDocument();

      under = row("Screenshots");
      act(() => mock.explorerDrop([{ name: "Packing list.txt", sizeBytes: 120 }], { x: 5, y: 5 }));
      expect(
        await screen.findByText("Moved what you dropped to C:\\Users\\Anna\\Pictures\\Screenshots"),
      ).toBeInTheDocument();
    } finally {
      document.elementFromPoint = before;
    }
  });

  it("offers a folder's menu in the tree, by a right-click or its ⋯", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Folders" }));
    const tree = await screen.findByRole("navigation", { name: "Folders" });
    await user.pointer({ keys: "[MouseRight]", target: within(tree).getByRole("button", { name: /^Screenshots/ }) });
    const menu = await screen.findByRole("menu", { name: "Screenshots" });
    expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
      "OpenEnter",
      "New folder in it",
      "Show in Explorer",
      "Copy to…",
      "Move to…",
      "Rename…F2",
      "Copy pathCtrl+Shift+C",
      "Move to the Recycle BinDel",
    ]);
    await user.click(within(menu).getByRole("menuitem", { name: "New folder in it" }));
    expect(await screen.findByRole("dialog", { name: "New folder in Screenshots" })).toBeInTheDocument();
    await user.keyboard("{Escape}");

    await user.click(within(tree).getByRole("button", { name: "More for Pictures" }));
    const root = await screen.findByRole("menu", { name: "Pictures" });
    expect(within(root).getByRole("menuitem", { name: "Remove from the library…" })).toBeInTheDocument();
    expect(within(root).queryByRole("menuitem", { name: "Move to…" })).not.toBeInTheDocument();
  });
});

describe("the date taken", () => {
  it("shifts a day's items by a day, says so, and Undo puts them back", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Select all 9 items of Saturday 28 November" }));
    await user.click(screen.getByRole("button", { name: "More" }));
    await user.click(screen.getByRole("menuitem", { name: "Change the date taken…" }));

    const dialog = await screen.findByRole("dialog", { name: "Change the date taken" });
    const field = await within(dialog).findByRole("textbox", { name: "Date the first was taken" });
    expect(field).toHaveValue("28/11/2026");
    await user.clear(field);
    await user.type(field, "29/11/2026");
    expect(within(dialog).getByText("Each of the 9 moves 1 day later, and they stay as far apart as they were.")).toBeInTheDocument();
    expect(within(dialog).getByText("and 5 more, each moved the same")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Change 9 dates" }));

    expect(await screen.findByText("Moved 9 items to Sunday 29 November · written into 9 files")).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.queryByRole("heading", { name: "Saturday 28 November" })).not.toBeInTheDocument(),
    );
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(await screen.findByText("Put 9 dates back")).toBeInTheDocument();
    // The timeline reloads at most once in 1.2 s (`itemsChanged` in src/state/app.tsx).
    expect(
      await screen.findByRole("heading", { name: "Saturday 28 November" }, { timeout: 3000 }),
    ).toBeInTheDocument();
  });

  it("gives them one day on the app's own calendar, each keeping its time", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Select all 9 items of Saturday 28 November" }));
    await user.click(screen.getByRole("button", { name: "More" }));
    await user.click(screen.getByRole("menuitem", { name: "Change the date taken…" }));
    const dialog = await screen.findByRole("dialog", { name: "Change the date taken" });
    await user.click(await within(dialog).findByRole("button", { name: "Give them one date" }));
    expect(within(dialog).getByRole("textbox", { name: "Time" })).toBeDisabled();
    await user.click(within(dialog).getByRole("button", { name: "Choose on a calendar" }));
    await user.click(within(dialog).getByRole("button", { name: "Previous month" }));
    await user.click(within(dialog).getByRole("button", { name: "Tuesday, 13 October 2026" }));
    expect(within(dialog).getByRole("textbox", { name: "Date" })).toHaveValue("13/10/2026");
    await user.click(within(dialog).getByRole("button", { name: "Change 9 dates" }));
    expect(await screen.findByText("Moved 9 items to Tuesday 13 October · written into 9 files")).toBeInTheDocument();
  });

  it("changes one item's date in the viewer's details, and puts it back", async () => {
    const user = userEvent.setup();
    start();
    const tiles = await screen.findAllByRole("button", { name: /^(Photo|Video) of / });
    await user.dblClick(tiles[0]!);
    const details = await screen.findByRole("complementary", { name: "Details" });
    await user.click(await within(details).findByRole("button", { name: "Change" }));
    const field = within(details).getByRole("textbox", { name: "Date taken" });
    await user.clear(field);
    await user.type(field, "01/01/2020");
    expect(await within(details).findByText("Shoebox writes it into the file. Its date modified becomes today.")).toBeInTheDocument();
    await user.click(within(details).getByRole("button", { name: "Save" }));

    expect(await within(details).findByText("Wednesday, 1 January 2020")).toBeInTheDocument();
    expect(within(details).getByText(/^Before: 28 Nov 2026/)).toBeInTheDocument();
    await user.click(within(details).getByRole("button", { name: "Put back" }));
    await waitFor(() => expect(within(details).queryByText("Wednesday, 1 January 2020")).not.toBeInTheDocument());
    expect(within(details).queryByRole("button", { name: "Put back" })).not.toBeInTheDocument();
  });
});

describe("rotating", () => {
  it("rotates the photos selected, leaves a video among them, and keeps them selected", async () => {
    const user = userEvent.setup();
    const mock = start();
    const day = (await mock.timeline({ sort: "taken", order: "desc", show: "all", album: null })).groups[0]!.items;
    const before = await Promise.all(day.map(([id]) => mock.itemDetails(id)));
    expect(before.filter((item) => item.kind === "photo")).toHaveLength(8);

    await user.click(await screen.findByRole("button", { name: "Select all 9 items of Saturday 28 November" }));
    await user.click(screen.getByRole("button", { name: "More" }));
    await user.click(screen.getByRole("menuitem", { name: "Rotate left" }));

    expect(await screen.findByText("Rotated 8 photos")).toBeInTheDocument();
    expect(screen.getByText("9 selected")).toBeInTheDocument();
    for (const { id, kind, width, height } of before) {
      const turned = kind === "photo" ? { width: height, height: width } : { width, height };
      expect(await mock.itemDetails(id)).toMatchObject(turned);
    }
  });

  it("offers nothing to rotate for a video", async () => {
    const user = userEvent.setup();
    start({ settings: { show: "videos" } });
    const [video] = await screen.findAllByRole("button", { name: /^Video of / });
    await user.pointer({ keys: "[MouseRight]", target: video! });
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Change the date taken…" })).toBeInTheDocument();
    expect(within(menu).queryByRole("menuitem", { name: /^Rotate/ })).not.toBeInTheDocument();
  });
});

describe("moving", () => {
  it("moves the selection into a folder, says where, and that they are there already", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Select all 9 items of Saturday 28 November" }));
    await user.click(screen.getByRole("button", { name: "Move to…" }));
    // The library's folders to choose from, or any other through the system's picker.
    const dialog = await screen.findByRole("dialog", { name: "Move 9 items to" });
    expect(within(dialog).getByRole("radio", { name: /^Camera Roll/ })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Another folder…" }));
    expect(await screen.findByText("Moved 9 items to C:\\Users\\Anna\\Pictures\\Sorted")).toBeInTheDocument();
    expect(screen.queryByText("9 selected")).not.toBeInTheDocument();
    // Still in the library: the folder they are in now is an album of its own.
    const albums = await mock.albums();
    expect(albums.folders.find((album) => album.name === "Sorted")?.itemCount).toBe(9);

    await user.click(await screen.findByRole("button", { name: "Select all 9 items of Saturday 28 November" }));
    await user.click(screen.getByRole("button", { name: "Move to…" }));
    const again = await screen.findByRole("dialog", { name: "Move 9 items to" });
    await user.click(within(again).getByRole("radio", { name: /^Sorted/ }));
    await user.click(within(again).getByRole("button", { name: "Move here" }));
    expect(await screen.findByText("Already in C:\\Users\\Anna\\Pictures\\Sorted")).toBeInTheDocument();
  });

  it("copies into a folder chosen in the library's tree", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Select all 9 items of Saturday 28 November" }));
    await user.click(screen.getByRole("button", { name: "Copy to…" }));
    const dialog = await screen.findByRole("dialog", { name: "Copy 9 items to" });
    expect(within(dialog).getByRole("button", { name: "Copy here" })).toBeDisabled();
    await user.click(within(dialog).getByRole("radio", { name: /^Camera Roll/ }));
    await user.click(within(dialog).getByRole("button", { name: "Copy here" }));
    expect(await screen.findByText("Copied 9 items to C:\\Users\\Anna\\Pictures\\Camera Roll")).toBeInTheDocument();
  });
});

describe("settings", () => {
  it("shows its tabs one at a time, goes through them with the arrow keys and opens on the one it was left on", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    const tabs = screen.getByRole("tablist", { name: "Settings" });
    expect(within(tabs).getAllByRole("tab").map((tab) => tab.textContent)).toEqual([
      "General",
      "Library",
      "Clicks and selection",
      "From phone",
      "Appearance",
      "Storage",
    ]);
    expect(screen.getByRole("tab", { name: "General" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("tabpanel", { name: "General" })).toHaveTextContent("Language");
    expect(screen.queryByRole("heading", { name: "Reading the folders" })).not.toBeInTheDocument();

    // Right goes to the next tab and shows it; End to the last.
    screen.getByRole("tab", { name: "General" }).focus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("tab", { name: "Library" })).toHaveFocus();
    expect(screen.getByRole("heading", { name: "Reading the folders" })).toBeInTheDocument();
    await user.keyboard("{End}");
    expect(screen.getByRole("tab", { name: "Storage" })).toHaveAttribute("aria-selected", "true");
    expect(await screen.findByRole("heading", { name: "Converted videos" })).toBeInTheDocument();

    // Elsewhere and back, Settings shows the tab it was left on.
    await user.click(screen.getByRole("button", { name: /^Timeline/ }));
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    expect(await screen.findByRole("tab", { name: "Storage" })).toHaveAttribute("aria-selected", "true");
  });

  it("switches the language at once", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Settings" })).toBeInTheDocument();

    await user.click(screen.getByRole("radio", { name: /^Deutsch/ }));

    expect(await screen.findByRole("heading", { level: 1, name: "Einstellungen" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Zeitachse/ })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /^Deutsch/ })).toHaveAttribute("aria-checked", "true");
    expect(document.documentElement.lang).toBe("de");

    await user.click(screen.getByRole("button", { name: /Zeitachse/ }));
    expect(await screen.findByRole("heading", { name: "Samstag, 28. November" })).toBeInTheDocument();
  });

  it("paints the theme chosen and tells the title bar", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await user.click(await screen.findByRole("tab", { name: "Appearance" }));
    await user.click(screen.getByRole("radio", { name: "Paper" }));
    expect(document.documentElement.dataset.theme).toBe("light");
    await screen.findByRole("radio", { name: "Paper", checked: true });
    expect(mock.windowTheme).toBe("light");
  });

  it("lets the title bar follow Windows while the theme is Same as Windows", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await user.click(await screen.findByRole("tab", { name: "Appearance" }));
    await user.click(screen.getByRole("radio", { name: "Paper" }));
    await screen.findByRole("radio", { name: "Paper", checked: true });
    await user.click(screen.getByRole("radio", { name: "Same as Windows" }));
    await screen.findByRole("radio", { name: "Same as Windows", checked: true });
    expect(mock.windowTheme).toBeNull();
  });
});

/** The cards of the page Duplicates, one for each group. */
function groupCards() {
  return document.querySelectorAll<HTMLElement>(".duplicate-group");
}

describe("duplicates", () => {
  it("shows the groups, the one suggested kept, and finds more look-alikes when set looser", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Duplicates" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Duplicates" })).toBeInTheDocument();
    await waitFor(() => expect(groupCards().length).toBe(6));
    expect(screen.getByText(/^6 groups · .+ to free$/)).toBeInTheDocument();
    expect(screen.getAllByText("Same byte for byte")).toHaveLength(2);
    expect(screen.getAllByText("Look alike")).toHaveLength(4);
    // In each group one is kept, the one suggested.
    for (const card of groupCards()) {
      const kept = within(card).getAllByRole("button", { pressed: true, name: /^Keep / });
      expect(kept).toHaveLength(1);
      expect(within(kept[0]!).getByText("Suggested")).toBeInTheDocument();
    }

    await user.click(screen.getByRole("button", { name: "Strict" }));
    expect(screen.getByText(/as a messenger sends them/)).toBeInTheDocument();
    await waitFor(() => expect(groupCards().length).toBe(4));
    expect((await mock.settings()).similarDuplicates).toBe("strict");
    await user.click(screen.getByRole("button", { name: "Off" }));
    await waitFor(() => expect(groupCards().length).toBe(2));
  });

  it("keeps all of a group, moves the others of one to the Recycle Bin, and resolves the rest after asking", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Duplicates" }));
    await waitFor(() => expect(groupCards().length).toBe(6));

    await user.click(within(groupCards()[0]!).getByRole("button", { name: "Keep all" }));
    expect(await screen.findByText("Kept all of them: they won’t be shown together again.")).toBeInTheDocument();
    await waitFor(() => expect(groupCards().length).toBe(5));

    // A click turns a tile from one to the other; the last one kept stays kept.
    const card = groupCards()[0]!;
    const going = within(card).getAllByRole("button", { pressed: false, name: / goes to the Recycle Bin/ });
    const kept = within(card).getByRole("button", { pressed: true, name: /^Keep / });
    await user.click(kept);
    expect(kept).toHaveAttribute("aria-pressed", "true");
    await user.click(going[0]!);
    expect(going[0]).toHaveAttribute("aria-pressed", "true");
    await user.click(going[0]!);
    expect(going[0]).toHaveAttribute("aria-pressed", "false");
    const move = within(card).getByRole("button", { name: /^Move \d+ to the Recycle Bin$/ });
    const label = going[0]!.getAttribute("aria-label")!;
    await user.click(move);
    expect(await screen.findByText(/^Moved \d+ to the Recycle Bin$/)).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("button", { name: label })).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Resolve all…" }));
    const dialog = screen.getByRole("dialog", { name: /^Move \d+ duplicates to the Recycle Bin\?$/ });
    const count = /\d+/.exec(within(dialog).getByRole("heading").textContent!)![0];
    const recycled = (await mock.duplicates()).groups.flatMap((group) =>
      group.members.filter((member) => member.key !== group.keep).map((member) => member.key),
    );
    expect(recycled).toHaveLength(Number(count));
    await user.click(within(dialog).getByRole("button", { name: "Move to the Recycle Bin" }));
    expect(await screen.findByText(`Moved ${count} to the Recycle Bin`)).toBeInTheDocument();
    // All but the one suggested of each group went; the mock's next look-alikes may show.
    const left = new Set((await mock.duplicates()).groups.flatMap((group) => group.members.map((member) => member.key)));
    expect(recycled.filter((key) => left.has(key))).toEqual([]);
  });
});

describe("from phone", () => {
  it("asks to turn receiving on, then shows the code, what a phone sends and the week's deliveries", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "From phone" }));
    expect(await screen.findByRole("heading", { level: 1, name: "From phone" })).toBeInTheDocument();
    expect(await screen.findByRole("heading", { name: "Send from your phone to this PC" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Receive from the phone" })).toHaveAttribute("aria-checked", "false");
    // The week's deliveries, the files a phone chose at once.
    expect(screen.getByText("· 12 photos, 2 videos and 3 files")).toBeInTheDocument();
    expect(screen.getByText("· 3 files")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Turn on receiving" }));
    // While a phone sends, the code folds into one line.
    expect(await screen.findByText("Receiving on")).toBeInTheDocument();
    expect(screen.getByText("iPhone is sending 6 files")).toBeInTheDocument();
    expect(screen.getByText(/^2 of 6 · /)).toBeInTheDocument();
    expect(screen.getAllByText("Concert tickets.pdf").length).toBeGreaterThan(0);
    expect(screen.getByText("Files go to Downloads › From phone and show up in Folders. The phone’s page has to stay open until it is done.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show the code" }));
    expect(screen.getByRole("img", { name: "Code that opens Shoebox’s page on the phone" })).toBeInTheDocument();
    expect(screen.getByText("Home")).toBeInTheDocument();
    expect(screen.getByText("192.168.1.23:27330")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Phone can’t connect?" }));
    const help = screen.getByRole("dialog", { name: "If the phone can’t connect" });
    expect(within(help).getByText("One network for both")).toBeInTheDocument();
    expect(within(help).getByText("192.168.1.23:27330")).toBeInTheDocument();
    await user.click(within(help).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    await user.click(screen.getByRole("switch", { name: "Receive from the phone" }));
    expect(await screen.findByRole("heading", { name: "Send from your phone to this PC" })).toBeInTheDocument();
  });

  it("lists a program a phone sent as any other file, and a file deleted leaves the list", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "From phone" }));
    // A program is in the files folder as soon as it arrives, and opens from the list as any other file.
    await user.click(await screen.findByRole("button", { name: /setup\.exe/ }));
    expect(mock.filesOpened.length).toBe(1);
    expect(await fileNamed(mock, "setup.exe")).toBeDefined();
    expect(screen.queryByText(/waits for you|Keep…/)).not.toBeInTheDocument();

    // A file deleted leaves its delivery, and a delivery with nothing left leaves the list.
    await user.click(screen.getByRole("button", { name: /Boarding pass\.pdf/ }));
    expect(mock.filesOpened.length).toBe(2);
    await mock.moveToRecycleBin({ files: [(await fileNamed(mock, "Boarding pass.pdf"))!] });
    await waitFor(() => expect(screen.queryByRole("button", { name: /Boarding pass\.pdf/ })).not.toBeInTheDocument());
    expect(screen.getByText("· 12 photos, 2 videos and 2 files")).toBeInTheDocument();
    const android = await Promise.all(["setup.exe", "Scan_0012.pdf", "Contacts.vcf"].map((name) => fileNamed(mock, name)));
    await mock.moveToRecycleBin({ files: android.map((id) => id!) });
    await waitFor(() => expect(screen.queryByRole("button", { name: /setup\.exe/ })).not.toBeInTheDocument());
    expect(screen.queryByText("· 3 files")).not.toBeInTheDocument();
    expect(screen.getByText("· 12 photos, 2 videos and 2 files")).toBeInTheDocument();
  });

  it("says the phone's hotspot is public, and in German", async () => {
    const user = userEvent.setup();
    start({ language: "de", receive: { on: true, network: "hotspot" } });
    await user.click(await screen.findByRole("button", { name: "Vom Handy" }));
    expect(await screen.findByText("Empfang an")).toBeInTheDocument();
    expect(screen.getByText("iPhone sendet 6 Dateien")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Code zeigen" }));
    expect(screen.getByText("Anna’s iPhone")).toBeInTheDocument();
    expect(screen.getByText("WLAN · Windows behandelt es als öffentlich")).toBeInTheDocument();
    expect(screen.getByText("Empfängt", { selector: ".receive-chip" })).toBeInTheDocument();
  });

  it("sets a password in Settings, which the page then mentions", async () => {
    const user = userEvent.setup();
    start({ receive: { on: true } });
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await user.click(await screen.findByRole("tab", { name: "From phone" }));
    expect(await screen.findByRole("group", { name: "Everything else" })).toHaveTextContent(
      "C:\\Users\\Anna\\Downloads\\From phone",
    );
    const ask = await screen.findByRole("switch", { name: "Ask for a password" });
    expect(ask).toHaveAttribute("aria-checked", "false");
    await user.click(ask);
    const field = screen.getByPlaceholderText("Password");
    expect(field).toHaveAttribute("type", "password");
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
    await user.type(field, "girasole-27");
    await user.click(screen.getByRole("button", { name: "Show" }));
    expect(field).toHaveAttribute("type", "text");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Phones now give this password once.")).toBeInTheDocument();
    expect(screen.getByText("A password is set. Type a new one to change it.")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /^From phone/ }));
    await user.click(await screen.findByRole("button", { name: "Show the code" }));
    expect(screen.getByText("The phone asks for the password once.")).toBeInTheDocument();
  });

  it("says once that closing leaves Shoebox in the notification area", async () => {
    const user = userEvent.setup();
    const mock = start();
    await screen.findByRole("heading", { level: 1, name: "Timeline" });
    mock.requestClose();
    const hint = await screen.findByRole("dialog", { name: "Shoebox stays in the notification area" });
    await user.click(within(hint).getByRole("button", { name: "OK" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await expect.poll(() => mock.windowHidden).toBe(true);
    expect((await mock.settings()).closeHintShown).toBe(true);
    expect(mock.quitCalled).toBe(false);
    expect((await mock.startupState()).enabled).toBe(false);
  });

  it("offers once, unticked, to start with Windows when the window first closes", async () => {
    const user = userEvent.setup();
    const mock = start();
    await screen.findByRole("heading", { level: 1, name: "Timeline" });
    mock.requestClose();
    const hint = await screen.findByRole("dialog", { name: "Shoebox stays in the notification area" });
    const option = await within(hint).findByRole("checkbox", { name: "Also start Shoebox with Windows" });
    expect(option).not.toBeChecked();
    await user.click(option);
    await user.click(within(hint).getByRole("button", { name: "OK" }));
    await expect.poll(() => mock.windowHidden).toBe(true);
    expect((await mock.startupState()).enabled).toBe(true);
  });

  it("starts with Windows from Settings, and only where Shoebox can", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    const startWithWindows = await screen.findByRole("switch", { name: "Start with Windows" });
    expect(startWithWindows).toHaveAttribute("aria-checked", "false");
    await user.click(startWithWindows);
    await expect.poll(() => startWithWindows.getAttribute("aria-checked")).toBe("true");
    expect((await mock.startupState()).enabled).toBe(true);
  });

  it("offers no start with Windows to a portable Shoebox", async () => {
    const user = userEvent.setup();
    const mock = start({ startup: { available: false } });
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await screen.findByRole("switch", { name: "Stay in the notification area" });
    expect(screen.queryByRole("switch", { name: "Start with Windows" })).not.toBeInTheDocument();
    mock.requestClose();
    const hint = await screen.findByRole("dialog", { name: "Shoebox stays in the notification area" });
    expect(within(hint).queryByRole("checkbox")).not.toBeInTheDocument();
  });
});

describe("files and folders", () => {
  it("shows every file by its kind under Show, a day's files beside its photos", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Show: Photos and videos" }));
    const menu = screen.getByRole("menu", { name: "Show" });
    expect(within(menu).getByRole("menuitemradio", { name: /^Photos and videos/ })).toHaveAttribute("aria-checked", "true");
    await user.click(within(menu).getByRole("menuitemradio", { name: /^Everything/ }));
    // The weekend: its photos and videos, then its document and its recording, each under its kind.
    expect(await screen.findByText("9 items, 2 files")).toBeInTheDocument();
    expect(screen.getAllByText("Documents").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Audio").length).toBeGreaterThan(0);

    await user.click(screen.getByRole("button", { name: "Show: Everything" }));
    await user.click(screen.getByRole("menuitemradio", { name: /^Audio/ }));
    expect(await screen.findByRole("button", { name: "Select At the summit.m4a" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Select Contacts.vcf" })).not.toBeInTheDocument();
  });

  it("renames a file, keeping its ending, and opens it with a double-click", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Show: Photos and videos" }));
    await user.click(screen.getByRole("menuitemradio", { name: /^Documents/ }));
    await user.click(await screen.findByRole("button", { name: "Select Hut booking.pdf" }));
    expect(screen.getByText("1 selected")).toBeInTheDocument();
    // A file is no item: it goes to no album and plays in no slideshow.
    expect(screen.queryByRole("button", { name: /Add to album/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Rename…" }));
    const dialog = screen.getByRole("dialog", { name: "Rename" });
    expect(within(dialog).getByText(".pdf")).toBeInTheDocument();
    const field = within(dialog).getByRole("textbox", { name: "New name" });
    await user.clear(field);
    await user.type(field, "Hut: night?");
    expect(within(dialog).getByRole("button", { name: "Rename" })).toBeDisabled();
    await user.clear(field);
    await user.type(field, "Hut for two");
    await user.click(within(dialog).getByRole("button", { name: "Rename" }));
    expect(await screen.findByText("Renamed it Hut for two.pdf")).toBeInTheDocument();
    expect(await fileNamed(mock, "Hut for two.pdf")).toBeDefined();

    await user.dblClick(await screen.findByRole("button", { name: /^Hut for two\.pdf/ }));
    expect(mock.filesOpened).toContain("Hut for two.pdf");
  });

  it("shows a file in Folders, selected, and moves it to the Recycle Bin after asking", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Show: Photos and videos" }));
    await user.click(screen.getByRole("menuitemradio", { name: /^Everything/ }));
    const where = await screen.findAllByRole("button", { name: "Show in Folders: From phone" });
    await user.click(where[0]!);
    expect(await screen.findByRole("navigation", { name: "Folders" })).toBeInTheDocument();
    expect(await screen.findByText("1 selected")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear the selection" }));

    await user.click(await screen.findByRole("button", { name: "Select Contacts.vcf" }));
    await user.click(screen.getByRole("button", { name: "Move to the Recycle Bin" }));
    const dialog = screen.getByRole("dialog", { name: "Move this file to the Recycle Bin?" });
    await user.click(within(dialog).getByRole("button", { name: "Move to the Recycle Bin" }));
    expect(await screen.findByText("Moved 1 file to the Recycle Bin")).toBeInTheDocument();
    expect(await fileNamed(mock, "Contacts.vcf")).toBeUndefined();
  });

  it("moves a folder dragged onto another, and moves in what Explorer drops onto one", async () => {
    const user = userEvent.setup();
    const mock = start();
    await user.click(await screen.findByRole("button", { name: "Folders" }));
    const tree = await screen.findByRole("navigation", { name: "Folders" });
    await user.click(within(tree).getByRole("button", { name: /^Pictures/ }));
    expect(await screen.findByRole("heading", { level: 1, name: "Pictures" })).toBeInTheDocument();
    const row = (name: string) =>
      within(tree)
        .getByRole("button", { name: new RegExp(`^${name}`) })
        .closest<HTMLElement>(".folder-tree-row")!;
    // jsdom lays nothing out: the pointer is over what elementFromPoint says.
    const before = document.elementFromPoint;
    let under: Element | null = null;
    document.elementFromPoint = () => under;
    try {
      const tile = grid().getByRole("button", { name: /^Saved Pictures/ });
      under = row("Videos");
      await user.pointer([
        { keys: "[MouseLeft>]", target: tile, coords: { clientX: 10, clientY: 10 } },
        { target: row("Videos"), coords: { clientX: 60, clientY: 40 } },
        { keys: "[/MouseLeft]", target: row("Videos"), coords: { clientX: 60, clientY: 40 } },
      ]);
      expect(await screen.findByText("Moved 1 folder to C:\\Users\\Anna\\Videos")).toBeInTheDocument();
      await waitFor(() => expect(grid().queryByRole("button", { name: /^Saved Pictures/ })).not.toBeInTheDocument());

      under = row("Screenshots");
      act(() => mock.explorerDrop([{ name: "Packing list.txt", sizeBytes: 120 }], { x: 5, y: 5 }));
      expect(
        await screen.findByText("Moved what you dropped to C:\\Users\\Anna\\Pictures\\Screenshots"),
      ).toBeInTheDocument();
    } finally {
      document.elementFromPoint = before;
    }
  });

  it("shows a long move to another drive as it goes, and Stop leaves the folder whole", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Folders" }));
    const tree = await screen.findByRole("navigation", { name: "Folders" });
    await user.click(within(tree).getByRole("button", { name: /^Pictures/ }));
    await user.click(await grid().findByRole("button", { name: /^Camera Roll/ }));
    await user.click(screen.getByRole("button", { name: "Move to…" }));
    const dialog = screen.getByRole("dialog");
    await user.click(within(dialog).getByRole("radio", { name: /^Photos/ }));
    await user.click(within(dialog).getByRole("button", { name: "Move here" }));
    const card = await screen.findByRole("region", { name: "Moving Camera Roll to Photos" }, { timeout: 3000 });
    expect(within(card).getByRole("progressbar")).toBeInTheDocument();
    await user.click(within(card).getByRole("button", { name: "Stop" }));
    expect(await screen.findByText("Stopped: the folder is where it was, whole")).toBeInTheDocument();
    expect(grid().getByRole("button", { name: /^Camera Roll/ })).toBeInTheDocument();
  });

  it("goes through the library's folders, makes one and opens it", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Folders" }));
    const tree = await screen.findByRole("navigation", { name: "Folders" });
    await user.click(within(tree).getByRole("button", { name: /^Pictures/ }));
    expect(await screen.findByRole("heading", { level: 1, name: "Pictures" })).toBeInTheDocument();
    // A subfolder shows its newest item, as its album does, and the span of its dates taken.
    const cameraRoll = grid().getByRole("button", { name: /^Camera Roll/ });
    expect(cameraRoll.querySelector("img")).not.toBeNull();
    expect(within(cameraRoll).getByText(/^963 items · /)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "New folder" }));
    const dialog = screen.getByRole("dialog", { name: "New folder in Pictures" });
    await user.clear(within(dialog).getByRole("textbox", { name: "Name" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Trips");
    await user.click(within(dialog).getByRole("button", { name: "Create" }));
    expect(await screen.findByText("Made the folder Trips")).toBeInTheDocument();
    // A click selects a subfolder, a double-click opens it.
    const trips = await grid().findByRole("button", { name: /^Trips/ });
    // Nothing in it: the folder's icon, no cover.
    expect(trips.querySelector("img")).toBeNull();
    expect(within(trips).getByText("Empty")).toBeInTheDocument();
    await user.click(trips);
    expect(screen.getByText("1 selected")).toBeInTheDocument();
    expect(trips).toHaveAttribute("aria-pressed", "true");
    await user.dblClick(trips);
    expect(await screen.findByRole("heading", { level: 1, name: "Trips" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Nothing in this folder" })).toBeInTheDocument();
    // Its way back up.
    await user.click(within(screen.getByRole("navigation", { name: "Where" })).getByRole("button", { name: "Pictures" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Pictures" })).toBeInTheDocument();
  });

  it("moves the line beside the tree with the keyboard, and remembers it", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: "Folders" }));
    const tree = await screen.findByRole("navigation", { name: "Folders" });
    expect(tree).not.toHaveAttribute("data-sized");
    const line = within(tree).getByRole("separator", { name: "Resize the folders" });
    line.focus();
    // jsdom lays nothing out: End takes it as wide as an empty page allows, the least.
    await user.keyboard("{End}");
    expect(tree).toHaveAttribute("data-sized");
    expect(tree.style.getPropertyValue("--folder-tree-width")).toBe("200px");
    expect(localStorage.getItem("shoebox.folders.treeWidth")).toBe("200");
  });
});

describe("dragging with Explorer", () => {
  it("drags out of the window into Explorer from the timeline, as set and as the key held says", async () => {
    const user = userEvent.setup();
    const mock = start({ settings: { clicks: { ...EXPLORER_CLICKS, preset: "own", toExplorer: "move", dragKey: "alt" } } });
    const tiles = await screen.findAllByRole("button", { name: /^(Photo|Video) of / });
    // Out of the window it goes on as Windows' own drag: moved, as set.
    await user.pointer([
      { keys: "[MouseLeft>]", target: tiles[0]!, coords: { clientX: 10, clientY: 10 } },
      { target: tiles[0]!, coords: { clientX: 60, clientY: 40 } },
      { target: tiles[0]!, coords: { clientX: -5, clientY: 40 } },
      { keys: "[/MouseLeft]", target: tiles[0]!, coords: { clientX: -5, clientY: 40 } },
    ]);
    await waitFor(() => expect(mock.draggedOut).toHaveLength(1));
    expect(mock.draggedOut[0]!.moving).toBe(true);
    expect(mock.draggedOut[0]!.selection.items).toHaveLength(1);
    expect(screen.getByText("1 selected")).toBeInTheDocument();

    // Alt, the key set, held as it leaves the window: copied.
    await user.keyboard("{Alt>}");
    await user.pointer([
      { keys: "[MouseLeft>]", target: tiles[1]!, coords: { clientX: 10, clientY: 10 } },
      { target: tiles[1]!, coords: { clientX: 60, clientY: 40 } },
      { target: tiles[1]!, coords: { clientX: 60, clientY: -3 } },
      { keys: "[/MouseLeft]", target: tiles[1]!, coords: { clientX: 60, clientY: -3 } },
    ]);
    await user.keyboard("{/Alt}");
    await waitFor(() => expect(mock.draggedOut).toHaveLength(2));
    expect(mock.draggedOut[1]!.moving).toBe(false);
  });

  it("takes a drop from Explorer on the timeline into the library folder a menu asks for", async () => {
    const user = userEvent.setup();
    const mock = start();
    await screen.findAllByRole("button", { name: /^(Photo|Video) of / });
    // Moved, as by default; Ctrl held copies it.
    act(() => mock.explorerDrop([{ name: "Packing list.txt", sizeBytes: 120 }], { x: 5, y: 5 }, { ctrl: true }));
    const menu = await screen.findByRole("menu", { name: "Into which folder?" });
    expect(within(menu).getAllByRole("menuitem").at(-1)!.textContent).toBe("Cancel");
    await user.click(within(menu).getByRole("menuitem", { name: "Pictures" }));
    expect(await screen.findByText("Copied what you dropped to C:\\Users\\Anna\\Pictures")).toBeInTheDocument();

    act(() => mock.explorerDrop([{ name: "Budget.xlsx", sizeBytes: 300 }], { x: 5, y: 5 }));
    await user.click(
      within(await screen.findByRole("menu", { name: "Into which folder?" })).getByRole("menuitem", { name: "Pictures" }),
    );
    expect(await screen.findByText("Moved what you dropped to C:\\Users\\Anna\\Pictures")).toBeInTheDocument();
  });

  it("opens Folders when a drag from the timeline rests on it in the sidebar", async () => {
    const user = userEvent.setup();
    start();
    const tiles = await screen.findAllByRole("button", { name: /^(Photo|Video) of / });
    const folders = screen.getByRole("button", { name: "Folders" });
    const before = document.elementFromPoint;
    document.elementFromPoint = () => folders;
    try {
      await user.pointer([
        { keys: "[MouseLeft>]", target: tiles[0]!, coords: { clientX: 300, clientY: 300 } },
        { target: folders, coords: { clientX: 40, clientY: 200 } },
      ]);
      expect(await screen.findByText("Hold here to open Folders")).toBeInTheDocument();
      expect(await screen.findByRole("navigation", { name: "Folders" }, { timeout: 2000 })).toBeInTheDocument();
      await user.pointer({ keys: "[/MouseLeft]", target: folders, coords: { clientX: 40, clientY: 200 } });
    } finally {
      document.elementFromPoint = before;
    }
  });
});

describe("search", () => {
  it("finds albums, photos and files in the window, and all of them on a page", async () => {
    const user = userEvent.setup();
    start();
    await screen.findByRole("heading", { level: 1, name: "Timeline" });
    await user.keyboard("{Control>}k{/Control}");
    const palette = await screen.findByRole("dialog", { name: "Search" });
    expect(await within(palette).findByText("Go to")).toBeInTheDocument();
    await user.type(within(palette).getByRole("combobox"), "alps");
    expect(await within(palette).findByText("Albums")).toBeInTheDocument();
    expect(await within(palette).findByRole("button", { name: /Alps hut tour\.gpx/ })).toBeInTheDocument();
    expect(within(palette).getByRole("radio", { name: /^Files/ })).toBeInTheDocument();

    await user.keyboard("{Control>}{Enter}{/Control}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(await screen.findByRole("heading", { level: 1, name: /“alps”/ })).toBeInTheDocument();
    // The track in the files folder, and the booking and the recording in the weekend's folder.
    expect(await screen.findByRole("heading", { name: /^Files · 3/ })).toBeInTheDocument();
    expect((await screen.findAllByRole("button", { name: /^Select all \d+ items of / })).length).toBeGreaterThan(0);
    expect((await backend!.settings()).recentSearches).toEqual(["alps"]);
  });

  it("adds a filter read from the words with Tab", async () => {
    const user = userEvent.setup();
    start();
    await user.click(await screen.findByRole("button", { name: /^Search/ }));
    const palette = await screen.findByRole("dialog", { name: "Search" });
    await user.type(within(palette).getByRole("combobox"), "pdf");
    expect(await within(palette).findByText("Only PDF files")).toBeInTheDocument();
    await user.keyboard("{Tab}");
    expect(within(palette).getByRole("button", { name: "Remove the filter PDF" })).toBeInTheDocument();
    expect(within(palette).getByRole("combobox")).toHaveValue("");
    expect(await within(palette).findByText("Files", { selector: "h3" })).toBeInTheDocument();
    await user.keyboard("{Backspace}");
    expect(within(palette).queryByRole("button", { name: "Remove the filter PDF" })).not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});

describe("the first start", () => {
  it("offers Windows' folders, counted, in Windows' language", async () => {
    start({ firstRun: true, language: "it" });
    expect(await screen.findByRole("heading", { name: "Benvenuto in Shoebox" })).toBeInTheDocument();
    expect(screen.getByText("Immagini")).toBeInTheDocument();
    expect(await screen.findByText("1011 file")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Inizia" })).toBeEnabled();
  });
});
