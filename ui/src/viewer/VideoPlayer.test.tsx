import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createMockBackend, type MockBackend } from "../api/mock";
import { App } from "../App";

// jsdom draws no frames: a JPEG's first and last bytes stand in for one.
vi.mock("./frame", () => ({
  captureFrame: vi.fn<(source: string, seconds: number) => Promise<Uint8Array>>(() =>
    Promise.resolve(new Uint8Array([0xff, 0xd8, 0xff, 0xd9])),
  ),
}));

let backend: MockBackend | null = null;
let canPlayType: typeof HTMLMediaElement.prototype.canPlayType;
const sizes = {
  clientWidth: Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientWidth"),
  clientHeight: Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientHeight"),
};

beforeEach(() => {
  // As WebView2 answers on a PC whose graphics card decodes no HEVC.
  canPlayType = HTMLMediaElement.prototype.canPlayType;
  HTMLMediaElement.prototype.canPlayType = (type: string) =>
    !type.includes("hvc1") && /vp9|avc1|opus|mp4a/.test(type) ? "probably" : "";
  // jsdom lays nothing out: the viewer's stage gets the size of a window, so that the video is in the page.
  for (const [name, size] of [
    ["clientWidth", 1280],
    ["clientHeight", 720],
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
  HTMLMediaElement.prototype.canPlayType = canPlayType;
  for (const [name, descriptor] of Object.entries(sizes)) {
    if (descriptor) {
      Object.defineProperty(HTMLElement.prototype, name, descriptor);
    }
  }
  backend?.dispose();
  backend = null;
});

/** The app on the mock with its videos alone in the timeline, the first of them open in the viewer. */
async function openFirstVideo() {
  const user = userEvent.setup();
  backend = createMockBackend({ tick: false, videoStepMs: 5, settings: { show: "videos" } });
  render(<App backend={backend} />);
  const videos = await screen.findAllByRole("button", { name: /^Video of / });
  await user.dblClick(videos[0]!);
  await screen.findByRole("dialog", { name: "C101210.MP4" });
  return user;
}

/** Moves on through the viewer's items until one shows what is looked for. */
async function moveOnUntil(user: ReturnType<typeof userEvent.setup>, found: () => HTMLElement | null) {
  for (let step = 0; step < 120; step += 1) {
    const element = found();
    if (element) {
      return element;
    }
    await user.keyboard("{ArrowRight}");
  }
  throw new Error("not found among the videos");
}

describe("the video player", () => {
  it("plays a video the window plays as it is, with its controls and keys", async () => {
    const user = await openFirstVideo();
    const track = await screen.findByRole("slider", { name: "Position" });
    expect(track).toHaveAttribute("aria-valuemax", "12");
    const time = screen.getByRole("button", { name: "Show the time left" });
    expect(time).toHaveTextContent("0:00 / 0:12");

    // Ten seconds on, then the time left.
    await user.click(screen.getByRole("button", { name: "Forward 10 seconds" }));
    expect(time).toHaveTextContent("0:10 / 0:12");
    await user.click(time);
    expect(screen.getByRole("button", { name: "Show the time played" })).toHaveTextContent("−0:02");
    await user.keyboard("j");
    expect(screen.getByRole("button", { name: "Show the time played" })).toHaveTextContent("−0:12");

    // The speed, from its menu and by its keys.
    await user.click(screen.getByRole("button", { name: "Speed" }));
    await user.click(screen.getByRole("menuitemradio", { name: "1.5×" }));
    expect(screen.getByRole("button", { name: "Speed" })).toHaveTextContent("1.5×");
    await user.keyboard(">");
    expect(screen.getByRole("button", { name: "Speed" })).toHaveTextContent("2×");
    await user.keyboard("<<<");
    expect(screen.getByRole("button", { name: "Speed" })).toHaveTextContent("1×");

    // Repeat, by its button and by R, which rotates a photo: a video offers no rotation.
    expect(screen.queryByRole("button", { name: "Rotate right" })).not.toBeInTheDocument();
    const repeat = screen.getByRole("button", { name: "Repeat" });
    await user.click(repeat);
    expect(repeat).toHaveAttribute("aria-pressed", "true");
    await user.keyboard("r");
    expect(repeat).toHaveAttribute("aria-pressed", "false");

    // The volume, kept as a setting; muted, the slider shows none.
    const volume = screen.getByRole("slider", { name: "Volume" });
    expect(volume).toHaveAttribute("aria-valuenow", "100");
    await user.keyboard("{ArrowDown}{ArrowDown}");
    expect(volume).toHaveAttribute("aria-valuenow", "80");
    await user.keyboard("m");
    expect(volume).toHaveAttribute("aria-valuenow", "0");
    expect(screen.getByRole("button", { name: "Unmute" })).toBeInTheDocument();
    await waitFor(async () => expect(await backend!.settings()).toMatchObject({ videoVolume: 80, videoMuted: true }));

    // The keys, from ? and its button.
    await user.keyboard("?");
    const keys = await screen.findByRole("dialog", { name: "Keyboard shortcuts" });
    expect(within(keys).getByText("Play or pause")).toBeInTheDocument();
    expect(within(keys).getByText("10 seconds back or forward")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Keyboard shortcuts" }));
    expect(screen.queryByRole("dialog", { name: "Keyboard shortcuts" })).not.toBeInTheDocument();

    // The details tell the picture and the sound, and that it plays as it is.
    expect(screen.getByText(/^0:12 · [\d,]+ × [\d,]+ · 25 frames a second$/)).toBeInTheDocument();
    expect(screen.getByText(/^H\.264 · [\d.]+ Mbit\/s$/)).toBeInTheDocument();
    expect(screen.getByText("Sound: AAC · stereo · 48 kHz")).toBeInTheDocument();
    expect(screen.getByText("Plays in Shoebox as it is")).toBeInTheDocument();
  });

  it("saves the frame on the screen as a photo beside the video", async () => {
    const user = await openFirstVideo();
    await screen.findByRole("slider", { name: "Position" });
    await user.keyboard("l");
    await user.click(screen.getByRole("button", { name: "Save this frame as a photo" }));
    expect(await screen.findByText("Saved as C101210_00m10s.jpg, beside the video")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save this frame as a photo" }));
    expect(await screen.findByText("Saved as C101210_00m10s (2).jpg, beside the video")).toBeInTheDocument();
  });

  it("converts a video the window cannot play, once, and plays the copy", { timeout: 30_000 }, async () => {
    const user = await openFirstVideo();
    await moveOnUntil(user, () => screen.queryByText("Preparing for playback…"));
    expect(screen.getByRole("dialog", { name: /^Recording / })).toBeInTheDocument();
    expect(
      screen.getByText(/^Motion JPEG in MP4: Shoebox converts it once with Windows’ own codecs/),
    ).toBeInTheDocument();
    // Once ready, the copy plays with the controls.
    expect(await screen.findByRole("slider", { name: "Position" })).toBeInTheDocument();
    expect(screen.queryByText("Preparing for playback…")).not.toBeInTheDocument();
    expect(screen.getByText("Converted for playback with Windows’ codecs")).toBeInTheDocument();
    expect((await backend!.videoCache()).videos).toBe(1);

    // Settings tells the copies' space and deletes them.
    await user.keyboard("{Escape}");
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await user.click(await screen.findByRole("tab", { name: "Storage" }));
    expect(await screen.findByText("for 1 video")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete them" }));
    expect(
      await screen.findByText("The converted videos are deleted. They’re converted again when they’re played."),
    ).toBeInTheDocument();
    expect((await backend!.videoCache()).videos).toBe(0);
  });

  it("says what Windows lacks to play HEVC, and opens the Store at it", { timeout: 30_000 }, async () => {
    const user = await openFirstVideo();
    await moveOnUntil(user, () => screen.queryByRole("heading", { name: "Windows can’t play this video yet" }));
    expect(screen.getByText(/Microsoft’s HEVC Video Extensions/)).toBeInTheDocument();
    expect(screen.getByText("Windows lacks its decoder")).toBeInTheDocument();
    expect(screen.queryByRole("slider", { name: "Position" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Get them in the Microsoft Store" }));
    await waitFor(() => expect(backend!.codecPages).toEqual(["hevc"]));
  });
});
