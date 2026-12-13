// A slideshow: the items one after another, filling the screen, each photo for the seconds chosen and each video to its
// end, the next fading in over the one before. Its controls show while the mouse moves: back, pause, forward, the
// seconds per photo, shuffle and the way out. Space pauses, ← and → step, Esc ends it and gives the window its size back.
// Its buttons are named by labels of its own (data-tip, slideshow.css), never by a title: WebView2's tooltip, a window of
// its own over the full-screen one, froze the pointer until the slideshow ended.

import { ChevronLeft, ChevronRight, ImageOff, Pause, Play, Shuffle, X } from "lucide-react";
import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react";
import type { ItemDetails, TimelineEntry } from "../api/types";
import { useI18n } from "../i18n/i18n";
import { useBackend, useSettings } from "../state/app";
import { useFullscreen, useIdle } from "../state/fullscreen";
import { kindOf } from "../timeline/model";
import { inListOrder, itemAt, reordered, shuffled, step, type SlideshowOrder } from "./order";
import "./slideshow.css";

/** The seconds per photo offered. */
export const SLIDESHOW_SECONDS = [3, 5, 10, 20] as const;

/** How long the next item takes to fade in over the one before (slideshow.css). */
const FADE_MS = 700;

/** How long an item that cannot be shown at all is named before the slideshow goes on. */
const MISSING_MS = 1200;

interface Slide {
  id: number;
  /** What is shown: the original where the WebView shows it, else the preview thumbnail. */
  source: string;
  video: boolean;
  /** Neither the original nor a thumbnail could be shown: its name stands in. */
  missing: boolean;
}

function sameSlide(a: Slide | null, b: Slide | null): boolean {
  return (
    a === b ||
    (a !== null && b !== null && a.id === b.id && a.source === b.source && a.video === b.video && a.missing === b.missing)
  );
}

/** Plays a video, with its sound where the WebView allows that without a click, else without. */
function play(element: HTMLVideoElement) {
  Promise.resolve(element.play()).catch(() => {
    element.muted = true;
    return Promise.resolve(element.play()).catch(() => undefined);
  });
}

export function Slideshow({
  entries,
  start,
  onClose,
}: {
  /** The items to play, in the timeline's order. */
  entries: readonly TimelineEntry[];
  /** Where in `entries` to start. */
  start: number;
  /** Ends the slideshow with the item shown last. */
  onClose(lastId: number): void;
}) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const { settings, update } = useSettings();
  const { fullscreen, setFullscreen } = useFullscreen();
  const [order, setOrder] = useState<SlideshowOrder>(() =>
    settings.slideshowShuffle ? shuffled(entries.length, start) : inListOrder(entries.length, start),
  );
  const [playing, setPlaying] = useState(true);
  const [known, setKnown] = useState<ReadonlyMap<number, ItemDetails>>(() => new Map());
  const [unreadable, setUnreadable] = useState<ReadonlySet<number>>(() => new Set());
  const [failedSources, setFailedSources] = useState<ReadonlySet<string>>(() => new Set());
  const [missing, setMissing] = useState<ReadonlySet<number>>(() => new Set());
  const [readyId, setReadyId] = useState<number | null>(null);
  const idle = useIdle(true);
  const root = useRef<HTMLDivElement>(null);
  const video = useRef<HTMLVideoElement>(null);

  const entry = entries[itemAt(order) ?? 0];
  const id = entry?.[0] ?? -1;
  const nextEntry = entries[itemAt(step(order, 1)) ?? 0];
  const preview = entry ? backend.thumbnailUrl(id, entry[5], "preview") : "";
  const details = known.get(id);

  // The original where the WebView shows it; the preview where it does not, where the details cannot be read, or where
  // the original failed to load after all, a video then being a still; the item's name where nothing can be shown.
  let slide: Slide | null = null;
  if (entry && missing.has(id)) {
    slide = { id, source: "", video: false, missing: true };
  } else if (entry && (details || unreadable.has(id))) {
    const original = details?.viewable ? backend.originalUrl(details.path) : null;
    slide =
      original && !failedSources.has(original)
        ? { id, source: original, video: kindOf(entry) === "video", missing: false }
        : { id, source: preview, video: false, missing: false };
  }

  // The item faded in last stays below the next until that one has faded in over it.
  const [layers, setLayers] = useState<{ top: Slide | null; below: Slide | null }>({ top: null, below: null });
  if (slide && !sameSlide(layers.top, slide)) {
    const below = layers.top && readyId === layers.top.id ? layers.top : layers.below;
    setLayers({ top: slide, below: below && below.id !== slide.id ? below : null });
  }
  const topReady = layers.top !== null && readyId === layers.top.id;
  const hasBelow = layers.below !== null;
  useEffect(() => {
    if (!topReady || !hasBelow) {
      return undefined;
    }
    const timer = window.setTimeout(() => setLayers((current) => ({ top: current.top, below: null })), FADE_MS);
    return () => window.clearTimeout(timer);
  }, [topReady, hasBelow]);

  // Each item's details once, the one shown and the next.
  const requested = useRef(new Set<number>());
  const request = useCallback(
    (itemId: number) => {
      if (requested.current.has(itemId)) {
        return;
      }
      requested.current.add(itemId);
      backend.itemDetails(itemId).then(
        (value) => setKnown((previous) => new Map(previous).set(itemId, value)),
        () => setUnreadable((previous) => new Set(previous).add(itemId)),
      );
    },
    [backend],
  );
  useEffect(() => {
    if (entry) {
      request(entry[0]);
    }
    if (nextEntry) {
      request(nextEntry[0]);
    }
  }, [entry, nextEntry, request]);

  // The next photo fetched ahead, so that it fades in without waiting.
  const nextDetails = nextEntry ? known.get(nextEntry[0]) : undefined;
  useEffect(() => {
    if (nextEntry && nextDetails && kindOf(nextEntry) === "photo" && nextEntry[0] !== id) {
      const image = new Image();
      image.src = nextDetails.viewable
        ? backend.originalUrl(nextDetails.path)
        : backend.thumbnailUrl(nextEntry[0], nextEntry[5], "preview");
    }
  }, [nextEntry, nextDetails, id, backend]);

  const go = useCallback((by: number) => setOrder((current) => step(current, by)), []);

  // A photo stays for the seconds chosen once it is there, and a video plays to its end; an item that cannot be shown is
  // named a moment and passed, unless nothing at all can be shown.
  const showing = slide !== null;
  const showingVideo = slide?.video ?? false;
  const showingMissing = slide?.missing ?? false;
  const nothingShows = missing.size >= entries.length;
  useEffect(() => {
    if (!playing || readyId !== id || !showing || showingVideo || (showingMissing && nothingShows)) {
      return undefined;
    }
    const timer = window.setTimeout(() => go(1), showingMissing ? MISSING_MS : settings.slideshowSeconds * 1000);
    return () => window.clearTimeout(timer);
  }, [playing, readyId, id, showing, showingVideo, showingMissing, nothingShows, go, settings.slideshowSeconds]);

  // A video plays while the slideshow does: it starts itself once it can (onLoadedData), and pauses and goes on with
  // the slideshow.
  useEffect(() => {
    const element = video.current;
    if (!element || !showingVideo) {
      return;
    }
    if (playing) {
      play(element);
    } else {
      element.pause();
    }
  }, [playing, showingVideo]);

  // In full screen while it plays, and the window as it was afterwards; the screen stays on meanwhile.
  const wasFullscreen = useRef(fullscreen);
  useEffect(() => {
    const before = wasFullscreen.current;
    setFullscreen(true);
    return () => setFullscreen(before);
  }, [setFullscreen]);
  useEffect(() => {
    let lock: WakeLockSentinel | null = null;
    let ended = false;
    navigator.wakeLock
      ?.request("screen")
      .then((sentinel) => {
        if (ended) {
          void sentinel.release();
        } else {
          lock = sentinel;
        }
      })
      .catch(() => undefined);
    return () => {
      ended = true;
      void lock?.release().catch(() => undefined);
    };
  }, []);

  // The keys are the slideshow's, not those of the button that started it.
  useEffect(() => {
    root.current?.focus();
  }, []);

  // The item on screen: the one fading in counts once it is there, until then the one below it.
  const close = () => onClose(topReady || !layers.below ? id : layers.below.id);
  const toggleShuffle = () => {
    const shuffle = !settings.slideshowShuffle;
    update({ slideshowShuffle: shuffle });
    setOrder((current) => reordered(current, shuffle));
  };

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const onButton = event.target instanceof HTMLButtonElement && root.current?.contains(event.target);
    if (event.key === "Escape") {
      close();
    } else if (event.key === " " && !onButton) {
      setPlaying((value) => !value);
    } else if (event.key === "ArrowRight") {
      go(1);
    } else if (event.key === "ArrowLeft") {
      go(-1);
    } else {
      return;
    }
    event.preventDefault();
  });
  useEffect(() => {
    const key = (event: KeyboardEvent) => onKey(event);
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  const failed = (failedSource: string) => setFailedSources((previous) => new Set(previous).add(failedSource));
  /** Neither the original nor the preview loaded: the item's name stands in at once. */
  const cannotShow = (itemId: number) => {
    setMissing((previous) => new Set(previous).add(itemId));
    setReadyId(itemId);
  };
  const date = details ? `${f.fullDate(details.takenLocal)} · ${f.time(details.takenLocal)}` : "";

  const media = (shown: Slide, top: boolean) => {
    const ready = top ? readyId === shown.id : true;
    const markReady = () => {
      if (top) {
        setReadyId(shown.id);
      }
    };
    if (shown.missing) {
      return (
        <div key={`${shown.id}:missing`} className="slide slide-missing" data-ready>
          <ImageOff size={40} strokeWidth={1.5} aria-hidden />
          <span>{known.get(shown.id)?.fileName ?? ""}</span>
        </div>
      );
    }
    return shown.video ? (
      <video
        key={`${shown.id}:${shown.source}`}
        ref={top ? video : undefined}
        className="slide"
        data-ready={ready || undefined}
        src={shown.source}
        playsInline
        onLoadedData={(event) => {
          markReady();
          if (top && playing) {
            play(event.currentTarget);
          }
        }}
        onEnded={() => {
          if (top && playing) {
            go(1);
          }
        }}
        onError={() => failed(shown.source)}
      />
    ) : (
      <img
        key={`${shown.id}:${shown.source}`}
        className="slide"
        data-ready={ready || undefined}
        src={shown.source}
        alt={top ? (details?.fileName ?? "") : ""}
        draggable={false}
        onLoad={markReady}
        onError={() => {
          if (shown.source !== preview) {
            failed(shown.source);
          } else if (top) {
            cannotShow(shown.id);
          }
        }}
      />
    );
  };

  return (
    <div
      className="slideshow"
      ref={root}
      tabIndex={-1}
      role="dialog"
      aria-modal="true"
      aria-label={t.slideshow}
      data-idle={idle || undefined}
    >
      {layers.below && media(layers.below, false)}
      {layers.top && media(layers.top, true)}

      <div className="slideshow-controls">
        <div className="slideshow-info">
          <span className="slideshow-position">{t.positionOf(order.at + 1, order.order.length)}</span>
          {date && <span className="slideshow-date">{date}</span>}
        </div>
        <div className="slideshow-buttons">
          <button type="button" className="slideshow-icon" aria-label={t.previous} data-tip={t.previous} onClick={() => go(-1)}>
            <ChevronLeft size={22} strokeWidth={2} aria-hidden />
          </button>
          <button
            type="button"
            className="slideshow-icon slideshow-play"
            aria-label={playing ? t.pause : t.play}
            data-tip={playing ? t.pause : t.play}
            onClick={() => setPlaying((value) => !value)}
          >
            {playing ? (
              <Pause size={22} strokeWidth={2} fill="currentColor" aria-hidden />
            ) : (
              <Play size={22} strokeWidth={2} fill="currentColor" aria-hidden />
            )}
          </button>
          <button type="button" className="slideshow-icon" aria-label={t.next} data-tip={t.next} onClick={() => go(1)}>
            <ChevronRight size={22} strokeWidth={2} aria-hidden />
          </button>
        </div>
        <div className="slideshow-options">
          <div className="slideshow-seconds" role="group" aria-label={t.timePerPhoto} data-tip={t.timePerPhoto}>
            {SLIDESHOW_SECONDS.map((seconds) => (
              <button
                key={seconds}
                type="button"
                aria-pressed={settings.slideshowSeconds === seconds}
                onClick={() => update({ slideshowSeconds: seconds })}
              >
                {f.seconds(seconds)}
              </button>
            ))}
          </div>
          <button
            type="button"
            className="slideshow-icon"
            aria-pressed={settings.slideshowShuffle}
            aria-label={t.shuffle}
            data-tip={t.shuffle}
            onClick={toggleShuffle}
          >
            <Shuffle size={20} strokeWidth={2} aria-hidden />
          </button>
          <button type="button" className="slideshow-icon" aria-label={t.endSlideshow} data-tip={t.endSlideshow} onClick={close}>
            <X size={22} strokeWidth={2} aria-hidden />
          </button>
        </div>
      </div>
    </div>
  );
}
