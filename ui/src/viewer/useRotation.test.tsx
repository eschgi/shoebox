import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createMockBackend, type MockBackend } from "../api/mock";
import { App } from "../App";

let backend: MockBackend | null = null;
const sizes = {
  clientWidth: Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientWidth"),
  clientHeight: Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientHeight"),
};

beforeEach(() => {
  // jsdom lays nothing out: the viewer's stage gets a size, so that the photo is in the page.
  for (const [name, size] of [
    ["clientWidth", 1200],
    ["clientHeight", 800],
  ] as const) {
    Object.defineProperty(HTMLElement.prototype, name, {
      configurable: true,
      get(this: HTMLElement) {
        return this.classList.contains("viewer-fit") ? size : 0;
      },
    });
  }
});

afterEach(() => {
  for (const [name, descriptor] of Object.entries(sizes)) {
    if (descriptor) {
      Object.defineProperty(HTMLElement.prototype, name, descriptor);
    }
  }
  backend?.dispose();
  backend = null;
});

/** The app on the mock with its photos alone, the first of them, 6,000 × 4,500, open in the viewer. */
async function openFirstPhoto() {
  const user = userEvent.setup();
  const mock = createMockBackend({ tick: false, settings: { show: "photos" } });
  backend = mock;
  const [first] = (await mock.timeline({ sort: "taken", order: "desc", show: "photos", album: null })).groups[0]!.items;
  render(<App backend={mock} />);
  const photos = await screen.findAllByRole("button", { name: /^Photo of / });
  await user.dblClick(photos[0]!);
  const details = await screen.findByRole("complementary", { name: "Details" });
  await within(details).findByText(/6,000 × 4,500/);
  return { user, mock, id: first![0], details };
}

const photo = () => document.querySelector<HTMLElement>(".viewer-photo")!;
const media = () => document.querySelector<HTMLElement>(".viewer-media")!;
const preview = () => document.querySelector<HTMLImageElement>(".viewer-preview")!;

describe("rotating in the viewer", () => {
  it("turns the photo at once, and then shows the turned file", async () => {
    const { user, mock, id, details } = await openFirstPhoto();
    const rotate = vi.spyOn(mock, "rotate");
    expect(media().style.width).toBe("1066.4px");
    const before = preview().src;

    await user.click(screen.getByRole("button", { name: "Rotate right" }));
    // On the screen the picture it was, turned and as high as the stage; the file is turned meanwhile.
    expect(photo().style.transform).toMatch(/^rotate\(90deg\) scale\(0\.75/);
    expect(preview().src).toBe(before);
    expect(rotate).toHaveBeenCalledExactlyOnceWith([id], 1);

    expect(await within(details).findByText(/4,500 × 6,000/)).toBeInTheDocument();
    await waitFor(() => expect(photo().style.transform).toBe(""));
    expect(preview().src).not.toBe(before);
    expect(media().style.height).toBe("800px");
    expect((await mock.itemDetails(id)).width).toBe(4500);
  });

  it("turns with R and Shift+R, several presses written as one", async () => {
    const { user, mock, id } = await openFirstPhoto();
    const rotate = vi.spyOn(mock, "rotate");
    await user.keyboard("rrr");
    expect(photo().style.transform).toMatch(/^rotate\(270deg\)/);
    await waitFor(() => expect(photo().style.transform).toBe(""));
    expect(rotate.mock.calls).toEqual([
      [[id], 1],
      [[id], 2],
    ]);

    await user.keyboard("{Shift>}R{/Shift}");
    expect(photo().style.transform).toMatch(/^rotate\(-90deg\)/);
    expect(rotate).toHaveBeenLastCalledWith([id], -1);
    await waitFor(() => expect(photo().style.transform).toBe(""));
    expect(await mock.itemDetails(id)).toMatchObject({ width: 6000, height: 4500 });
  });

  it("says when Shoebox keeps the rotation, and turns the photo back when it cannot be turned", async () => {
    const { user, mock, details } = await openFirstPhoto();
    const itemDetails = mock.itemDetails.bind(mock);
    vi.spyOn(mock, "rotate").mockResolvedValueOnce({ rotated: 1, kept: 1, missing: 0 });
    vi.spyOn(mock, "itemDetails").mockImplementation(async (id) => ({ ...(await itemDetails(id)), rotationKept: true }));
    await user.click(screen.getByRole("button", { name: "Rotate left" }));
    const kept = "Shoebox keeps the rotation for itself: the file can’t take it";
    expect(await within(details).findByText(kept)).toBeInTheDocument();
    await waitFor(() => expect(screen.getAllByText(kept)).toHaveLength(2));

    vi.spyOn(mock, "rotate").mockResolvedValueOnce({ rotated: 0, kept: 0, missing: 1 });
    await user.click(screen.getByRole("button", { name: "Rotate left" }));
    expect(await screen.findByText("Not rotated: its file isn’t there now")).toBeInTheDocument();
    await waitFor(() => expect(photo().style.transform).toBe(""));

    vi.spyOn(mock, "rotate").mockRejectedValueOnce({ code: "io", detail: "" });
    await user.click(screen.getByRole("button", { name: "Rotate left" }));
    expect(await screen.findByText("A file or folder could not be read or written.")).toBeInTheDocument();
    await waitFor(() => expect(photo().style.transform).toBe(""));
  });
});
