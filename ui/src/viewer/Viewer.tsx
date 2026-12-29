// The viewer, always on black: the item as large as the window allows, the way back, its place in its day, the arrows,
// the day's items in a strip (a video's controls in its place, VideoPlayer.tsx) and the details beside it. In full
// screen the bars float over the item and fade away while the pointer rests; a slideshow starts from the item shown.

import {
  ArrowLeft,
  CalendarClock,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Copy,
  Ellipsis,
  ExternalLink,
  FolderInput,
  FolderOpen,
  FolderSearch,
  ImageOff,
  Maximize,
  Minimize,
  MonitorPlay,
  PanelRight,
  PencilLine,
  RotateCcw,
  RotateCw,
  Trash,
} from "lucide-react";
import {
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import type { ItemDetails, TimelineEntry } from "../api/types";
import { countsHere } from "../components/doubleClick";
import { Popover } from "../components/Popover";
import type { Question } from "../folders/Operations";
import { useI18n } from "../i18n/i18n";
import { errorText, useBackend, useNavigation, useToast } from "../state/app";
import { useFullscreen, useIdle } from "../state/fullscreen";
import { TakenDialog } from "../taken/TakenDialog";
import { AlbumPicker } from "../timeline/AlbumPicker";
import { entryAt, entryOf, kindOf, type TimelineModel } from "../timeline/model";
import { Details } from "./Details";
import { captureFrame } from "./frame";
import { useRotation, type Picture } from "./useRotation";
import { useVideoPlayer } from "./useVideoPlayer";
import { VideoControls, VideoSurface } from "./VideoPlayer";
import "./viewer.css";

const STRIP_WINDOW = 60;
const MAX_ZOOM = 8;
/** The volume a step of the arrow keys changes. */
const VOLUME_STEP = 0.1;
const DETAILS_KEY = "shoebox.viewer.details";

function readDetailsOpen(): boolean {
  try {
    return localStorage.getItem(DETAILS_KEY) !== "0";
  } catch {
    return true;
  }
}

function writeDetailsOpen(open: boolean) {
  try {
    localStorage.setItem(DETAILS_KEY, open ? "1" : "0");
  } catch {
    // Kept for this window only.
  }
}

function useElementSize(ref: RefObject<HTMLElement | null>) {
  const [size, setSize] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) {
      return undefined;
    }
    const measure = () => setSize({ width: element.clientWidth, height: element.clientHeight });
    measure();
    if (typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  return size;
}

function isTyping(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && (target.isContentEditable || target.tagName === "INPUT" || target.tagName === "TEXTAREA");
}

function Filmstrip({
  model,
  index,
  onPick,
}: {
  model: TimelineModel;
  index: number;
  onPick(id: number): void;
}) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const strip = useRef<HTMLDivElement>(null);
  // A thumbnail that no decoder could make: a quiet mark in its place, never a broken image.
  const [failed, setFailed] = useState<ReadonlySet<number>>(() => new Set());
  const group = model.groupOf[index] ?? 0;
  const grouped = model.timeline.grouped;
  const groupFirst = grouped ? model.groupStart[group]! : 0;
  const groupEnd = grouped ? groupFirst + model.groupIds[group]!.length : model.order.length;
  const first = Math.max(groupFirst, Math.min(index - STRIP_WINDOW / 2, groupEnd - STRIP_WINDOW));
  const last = Math.min(groupEnd, first + STRIP_WINDOW);
  const day = model.timeline.groups[group]?.day ?? null;

  useEffect(() => {
    strip.current
      ?.querySelector<HTMLElement>(`[data-position="${index}"]`)
      ?.scrollIntoView?.({ inline: "center", block: "nearest", behavior: "smooth" });
  }, [index]);

  const thumbnails: TimelineEntry[] = [];
  for (let at = first; at < last; at += 1) {
    const entry = entryAt(model, at);
    if (entry) {
      thumbnails.push(entry);
    }
  }
  return (
    <div className="filmstrip" ref={strip}>
      {thumbnails.map((entry, offset) => (
        <button
          key={entry[0]}
          type="button"
          className="filmstrip-item"
          aria-current={first + offset === index}
          data-position={first + offset}
          aria-label={t.itemLabel(kindOf(entry), day ? f.day(day) : null, f.minuteOfDay(entry[4]))}
          onClick={() => onPick(entry[0])}
        >
          {failed.has(entry[0]) ? (
            <ImageOff className="filmstrip-missing" size={16} strokeWidth={1.75} aria-hidden />
          ) : (
            <img
              src={backend.thumbnailUrl(entry[0], entry[5], "grid")}
              alt=""
              decoding="async"
              draggable={false}
              onError={() => setFailed((previous) => new Set(previous).add(entry[0]))}
            />
          )}
        </button>
      ))}
    </div>
  );
}

export function Viewer({
  model,
  itemId,
  backLabel,
  onNavigate,
  onClose,
  onAsk,
  onAdded,
  onSlideshow,
}: {
  model: TimelineModel;
  itemId: number;
  backLabel: string;
  onNavigate(id: number): void;
  onClose(): void;
  /** Copy to…, Move to…, Rename… and Move to the Recycle Bin, asked by the page's operations. */
  onAsk(question: Question): void;
  onAdded(): void;
  /** Plays the items as a slideshow from this one. */
  onSlideshow(id: number): void;
}) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const toast = useToast();
  const index = model.position.get(itemId) ?? 0;
  const entry = entryOf(model, itemId);
  const kind = entry ? kindOf(entry) : "photo";
  const group = model.groupOf[index] ?? 0;
  const day = model.timeline.groups[group]?.day ?? null;
  const groupIds = model.groupIds[group] ?? [];
  const placeInDay = model.timeline.grouped ? index - (model.groupStart[group] ?? 0) + 1 : index + 1;
  const countInDay = model.timeline.grouped ? groupIds.length : model.order.length;

  const [showDetails, setShowDetails] = useState(readDetailsOpen);
  const [known, setKnown] = useState<ReadonlyMap<number, ItemDetails>>(() => new Map());
  const knownRef = useRef(known);
  useLayoutEffect(() => {
    knownRef.current = known;
  });
  const [failedId, setFailedId] = useState<number | null>(null);
  const details = known.get(itemId) ?? null;
  const failed = failedId === itemId;
  /** The original last loaded, by its address. */
  const [loadedOriginal, setLoadedOriginal] = useState<string | null>(null);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const { fullscreen, setFullscreen } = useFullscreen();
  const [keysOpen, setKeysOpen] = useState(false);
  const idle = useIdle(fullscreen && !keysOpen);
  const player = useVideoPlayer(itemId, details, kind === "video");
  const playing = kind === "video" && player.source !== null;
  const { navigate } = useNavigation();
  const [moreOpen, setMoreOpen] = useState(false);

  // Another item starts unzoomed; a video starts at its beginning (useVideoPlayer).
  const [shownId, setShownId] = useState(itemId);
  if (shownId !== itemId) {
    setShownId(itemId);
    setZoom(1);
    setPan({ x: 0, y: 0 });
  }
  const fit = useRef<HTMLDivElement>(null);
  const size = useElementSize(fit);
  const dragging = useRef<{ x: number; y: number; panX: number; panY: number } | null>(null);

  const fetchDetails = useCallback(
    (id: number): Promise<ItemDetails> =>
      backend.itemDetails(id).then((value) => {
        setKnown((previous) => new Map(previous).set(id, value));
        return value;
      }),
    [backend],
  );
  const load = useCallback(
    (id: number): Promise<ItemDetails> => {
      const cached = knownRef.current.get(id);
      return cached ? Promise.resolve(cached) : fetchDetails(id);
    },
    [fetchDetails],
  );
  /** After the item joined an album, its details list it. */
  /** The item whose date taken the dialog changes, while it is open. */
  const [takenFor, setTakenFor] = useState<number[] | null>(null);
  const refreshDetails = useCallback(() => {
    fetchDetails(itemId).catch(() => undefined);
  }, [fetchDetails, itemId]);

  const { turning, rotate } = useRotation(fetchDetails);

  // The item's details, and the neighbours' originals fetched ahead.
  useEffect(() => {
    let current = true;
    load(itemId).catch(() => {
      if (current) {
        setFailedId(itemId);
      }
    });
    for (const neighbour of [model.order[index + 1], model.order[index - 1]]) {
      if (neighbour !== undefined) {
        load(neighbour).then(
          (value) => {
            if (value.viewable && value.kind === "photo") {
              const image = new Image();
              image.src = backend.originalUrl(value.path, value.stamp);
            }
          },
          () => undefined,
        );
      }
    }
    return () => {
      current = false;
    };
  }, [itemId, index, model, load, backend]);

  const go = (to: number) => {
    const id = model.order[Math.min(model.order.length - 1, Math.max(0, to))];
    if (id !== undefined && id !== itemId) {
      onNavigate(id);
    }
  };

  const toggleDetails = () => {
    writeDetailsOpen(!showDetails);
    setShowDetails(!showDetails);
  };

  const zoomBy = (factor: number) => {
    const next = Math.min(MAX_ZOOM, Math.max(1, zoom * factor));
    setZoom(next);
    if (next === 1) {
      setPan({ x: 0, y: 0 });
    }
  };

  const toggleFullScreen = () => setFullscreen(!fullscreen);

  // The item's picture as it is now: the details know of a file Shoebox has just changed before the timeline does.
  const ahead = entry && details && details.stamp > entry[5] ? details : null;
  const milliAspect = ahead?.width && ahead.height ? Math.round((ahead.width * 1000) / ahead.height) : entry?.[1];
  const current: Picture = {
    stamp: ahead?.stamp ?? entry?.[5] ?? 0,
    aspect: (milliAspect ?? 1500) / 1000,
    original: details?.viewable
      ? backend.originalUrl(details.path, kind === "photo" ? details.stamp : undefined)
      : null,
  };

  /** Turns the photo by a quarter turn, clockwise with 1 and counter-clockwise with -1. */
  const rotatePhoto = (quarterTurns: 1 | -1) => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
    // An original still on its way would come from the file already turned.
    rotate(itemId, { ...current, original: current.original === loadedOriginal ? loadedOriginal : null }, quarterTurns);
  };

  const failAction = (error: unknown) => toast.show({ message: errorText(t, error), tone: "error" });

  /** The frame on the screen, saved as a photo beside the video. */
  const saveFrame = () => {
    const element = player.ref.current;
    const source = player.source;
    if (!element || !source) {
      return;
    }
    const seconds = element.currentTime;
    captureFrame(source, seconds)
      .then((jpeg) => backend.saveVideoFrame(itemId, seconds * 1000, jpeg))
      .then((saved) => toast.show({ message: t.frameSaved(saved.fileName) }), failAction);
  };

  // A video's keys (VideoPlayer.tsx, KeysList): Space and K, J and L, Shift with ← →, , and ., ↑ ↓, M, < >, R and ?.
  const onVideoKey = (event: KeyboardEvent): boolean => {
    const key = event.key;
    if (key === " " || key === "k" || key === "K") {
      player.togglePlay();
    } else if (key === "j" || key === "J") {
      player.seekBy(-10);
    } else if (key === "l" || key === "L") {
      player.seekBy(10);
    } else if (event.shiftKey && (key === "ArrowLeft" || key === "ArrowRight")) {
      player.seekBy(key === "ArrowLeft" ? -5 : 5);
    } else if (key === "," || key === ".") {
      player.stepFrame(key === "," ? -1 : 1);
    } else if (key === "ArrowUp" || key === "ArrowDown") {
      player.setVolume((player.muted ? 0 : player.volume) + (key === "ArrowUp" ? VOLUME_STEP : -VOLUME_STEP), true);
    } else if (key === "m" || key === "M") {
      player.toggleMute();
    } else if (key === "<" || key === ">") {
      player.changeRate(key === "<" ? -1 : 1);
    } else if (key === "r" || key === "R") {
      player.toggleLoop();
    } else if (key === "?") {
      setKeysOpen((open) => !open);
    } else {
      return false;
    }
    return true;
  };

  // The viewer's keys: ← → Home End, Esc, I, F, Delete, the zoom, and a video's own.
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (isTyping(event.target) || document.querySelector(".dialog-backdrop")) {
      return;
    }
    const ctrl = event.ctrlKey || event.metaKey;
    if (playing && !ctrl && !event.altKey && onVideoKey(event)) {
      event.preventDefault();
      return;
    }
    if (event.key === "ArrowRight") {
      go(index + 1);
    } else if (event.key === "ArrowLeft") {
      go(index - 1);
    } else if (event.key === "Home") {
      go(0);
    } else if (event.key === "End") {
      go(model.order.length - 1);
    } else if (event.key === "Escape") {
      // In full screen Esc leaves it first (state/fullscreen.tsx) and never gets here.
      onClose();
    } else if (!ctrl && (event.key === "i" || event.key === "I")) {
      toggleDetails();
    } else if (!ctrl && (event.key === "f" || event.key === "F")) {
      toggleFullScreen();
    } else if (!ctrl && !event.altKey && (event.key === "r" || event.key === "R") && kind === "photo") {
      // One turn a press: held down, the key repeats.
      if (!event.repeat) {
        rotatePhoto(event.shiftKey ? -1 : 1);
      }
    } else if (event.key === "Delete") {
      onAsk({ kind: "recycle", selection: { items: [itemId] } });
    } else if (ctrl && (event.key === "+" || event.key === "=")) {
      zoomBy(1.25);
    } else if (ctrl && event.key === "-") {
      zoomBy(0.8);
    } else if (ctrl && event.key === "0") {
      setZoom(1);
      setPan({ x: 0, y: 0 });
    } else {
      return;
    }
    event.preventDefault();
  });
  const onWheel = useEffectEvent((event: WheelEvent) => {
    if (event.ctrlKey) {
      event.preventDefault();
      zoomBy(event.deltaY < 0 ? 1.15 : 1 / 1.15);
    }
  });
  useEffect(() => {
    const key = (event: KeyboardEvent) => onKey(event);
    const wheel = (event: WheelEvent) => onWheel(event);
    window.addEventListener("keydown", key);
    window.addEventListener("wheel", wheel, { passive: false });
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("wheel", wheel);
    };
  }, []);

  /** What the menu ⋯ does with the item shown. */
  const more = (action: "copy" | "move" | "rename" | "taken" | "folders" | "explorer") => {
    setMoreOpen(false);
    if (action === "taken") {
      setTakenFor([itemId]);
    }
    if (action === "copy" || action === "move") {
      onAsk({ kind: action, selection: { items: [itemId] } });
    } else if (action === "rename" && details) {
      onAsk({
        kind: "rename",
        target: { kind: "item", id: itemId },
        name: details.fileName,
        onDone: () => fetchDetails(itemId).catch(() => undefined),
      });
    } else if (action === "folders" && details) {
      onClose();
      navigate({ page: "folders", folder: details.folderId, select: { items: [itemId] } });
    } else if (action === "explorer") {
      backend.revealInExplorer(itemId).catch(failAction);
    }
  };

  // The item as large as the stage allows, in its own aspect; a photo being rotated as it was before, turned by CSS and
  // as large as the stage allows then.
  const turned = turning.get(itemId) ?? null;
  const { stamp, aspect, original } = turned?.picture ?? current;
  const fitWidth = size.width > 0 ? Math.min(size.width, size.height * aspect) : 0;
  const fitHeight = fitWidth / aspect;
  const turnedScale = turned && turned.turns % 2 !== 0 ? Math.min(size.width, size.height / aspect) / fitHeight : 1;
  const preview = entry ? backend.thumbnailUrl(itemId, stamp, "preview") : "";
  const dateLine = [
    details ? f.fullDate(details.takenLocal) : day ? f.capitalize(f.day(day)) : null,
    details ? f.time(details.takenLocal) : entry ? f.minuteOfDay(entry[4]) : null,
    t.positionOf(placeInDay, countInDay),
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <div
      className="viewer"
      role="dialog"
      aria-modal="true"
      aria-label={details?.fileName ?? t.details}
      data-fullscreen={fullscreen || undefined}
      data-idle={idle || undefined}
    >
      <header className="viewer-bar">
        <button type="button" className="viewer-icon" aria-label={backLabel} title={backLabel} onClick={onClose}>
          <ArrowLeft size={20} strokeWidth={2} aria-hidden />
        </button>
        <div className="viewer-title">
          <div className="viewer-name">{details?.fileName ?? " "}</div>
          <div className="viewer-meta">{dateLine}</div>
        </div>
        <div className="viewer-actions">
          {kind === "photo" && (
            <>
              <button
                type="button"
                className="viewer-icon"
                aria-label={t.rotateLeft}
                title={t.rotateLeft}
                onClick={() => rotatePhoto(-1)}
              >
                <RotateCcw size={20} strokeWidth={2} aria-hidden />
              </button>
              <button
                type="button"
                className="viewer-icon"
                aria-label={t.rotateRight}
                title={t.rotateRight}
                onClick={() => rotatePhoto(1)}
              >
                <RotateCw size={20} strokeWidth={2} aria-hidden />
              </button>
            </>
          )}
          <AlbumPicker
            itemIds={[itemId]}
            suggestedName={day ? f.dateLong(day) : t.untitledAlbum}
            onAdded={() => {
              refreshDetails();
              onAdded();
            }}
            trigger={(open, toggle) => (
              <button type="button" className="viewer-button" aria-expanded={open} onClick={toggle}>
                {t.addToAlbum}
                <ChevronDown size={16} strokeWidth={2} aria-hidden />
              </button>
            )}
          />
          <button
            type="button"
            className="viewer-icon"
            aria-label={t.slideshow}
            title={t.slideshow}
            onClick={() => onSlideshow(itemId)}
          >
            <MonitorPlay size={20} strokeWidth={2} aria-hidden />
          </button>
          <button
            type="button"
            className="viewer-icon"
            aria-label={t.openInDefaultApp}
            title={t.openInDefaultApp}
            onClick={() => void backend.openInDefaultApp(itemId).catch(failAction)}
          >
            <ExternalLink size={20} strokeWidth={2} aria-hidden />
          </button>
          <button
            type="button"
            className="viewer-icon"
            aria-label={t.moveToRecycleBin}
            title={t.moveToRecycleBin}
            onClick={() => onAsk({ kind: "recycle", selection: { items: [itemId] } })}
          >
            <Trash size={20} strokeWidth={2} aria-hidden />
          </button>
          <Popover
            open={moreOpen}
            onClose={() => setMoreOpen(false)}
            label={t.moreActions}
            trigger={
              <button
                type="button"
                className="viewer-icon"
                aria-label={t.moreActions}
                title={t.moreActions}
                aria-haspopup="menu"
                aria-expanded={moreOpen}
                onClick={() => setMoreOpen((value) => !value)}
              >
                <Ellipsis size={20} strokeWidth={2} aria-hidden />
              </button>
            }
          >
            <div role="menu" aria-label={t.moreActions}>
              <MenuAction icon={<Copy size={16} strokeWidth={2} aria-hidden />} label={t.copyTo} onPick={() => more("copy")} />
              <MenuAction
                icon={<FolderInput size={16} strokeWidth={2} aria-hidden />}
                label={t.moveTo}
                onPick={() => more("move")}
              />
              <MenuAction
                icon={<PencilLine size={16} strokeWidth={2} aria-hidden />}
                label={t.renameEllipsis}
                disabled={!details}
                onPick={() => more("rename")}
              />
              <MenuAction
                icon={<CalendarClock size={16} strokeWidth={2} aria-hidden />}
                label={t.changeTakenEllipsis}
                onPick={() => more("taken")}
              />
              <div className="menu-divider" />
              <MenuAction
                icon={<FolderSearch size={16} strokeWidth={2} aria-hidden />}
                label={t.showInFolders}
                disabled={!details}
                onPick={() => more("folders")}
              />
              <MenuAction
                icon={<FolderOpen size={16} strokeWidth={2} aria-hidden />}
                label={t.showInExplorer}
                onPick={() => more("explorer")}
              />
            </div>
          </Popover>
          <button
            type="button"
            className="viewer-icon"
            aria-pressed={fullscreen}
            aria-label={fullscreen ? t.exitFullScreen : t.fullScreen}
            title={fullscreen ? t.exitFullScreen : t.fullScreen}
            onClick={toggleFullScreen}
          >
            {fullscreen ? <Minimize size={20} strokeWidth={2} aria-hidden /> : <Maximize size={20} strokeWidth={2} aria-hidden />}
          </button>
          <button
            type="button"
            className="viewer-icon"
            aria-pressed={showDetails}
            aria-label={showDetails ? t.hideDetails : t.details}
            title={showDetails ? t.hideDetails : t.details}
            onClick={toggleDetails}
          >
            <PanelRight size={20} strokeWidth={2} aria-hidden />
          </button>
        </div>
      </header>

      <div className="viewer-main">
        <div className="viewer-column">
          <div
            className="viewer-stage"
            data-zoomed={zoom > 1 || undefined}
            onDoubleClick={(event) => {
              // Only its own: not the second click of one that opened the viewer.
              if (kind === "photo" && countsHere(event)) {
                if (zoom > 1) {
                  setZoom(1);
                  setPan({ x: 0, y: 0 });
                } else {
                  setZoom(2.5);
                }
              }
            }}
            onPointerDown={(event) => {
              if (zoom > 1) {
                dragging.current = { x: event.clientX, y: event.clientY, panX: pan.x, panY: pan.y };
                event.currentTarget.setPointerCapture(event.pointerId);
              }
            }}
            onPointerMove={(event) => {
              const start = dragging.current;
              if (start) {
                setPan({ x: start.panX + (event.clientX - start.x) / zoom, y: start.panY + (event.clientY - start.y) / zoom });
              }
            }}
            onPointerUp={() => {
              dragging.current = null;
            }}
          >
            <div className="viewer-fit" ref={fit}>
            {fitWidth > 0 && (
              <div
                className="viewer-media"
                style={{
                  width: fitWidth,
                  height: fitHeight,
                  transform: `scale(${zoom}) translate(${pan.x}px, ${pan.y}px)`,
                }}
              >
                {kind === "photo" && (
                  <div
                    className="viewer-photo"
                    data-turning={turned !== null || undefined}
                    style={turned ? { transform: `rotate(${turned.turns * 90}deg) scale(${turnedScale})` } : undefined}
                  >
                    {preview && <img className="viewer-preview" src={preview} alt="" draggable={false} />}
                    {original && (
                      <img
                        key={original}
                        className="viewer-original"
                        data-loaded={original === loadedOriginal || undefined}
                        src={original}
                        alt={details?.fileName ?? ""}
                        draggable={false}
                        onLoad={() => setLoadedOriginal(original)}
                      />
                    )}
                  </div>
                )}
                {kind === "video" && (
                  <VideoSurface
                    player={player}
                    details={details}
                    preview={preview}
                    onOpenDefault={() => void backend.openInDefaultApp(itemId).catch(failAction)}
                    onOpenCodecPage={(codec) => void backend.openCodecPage(codec).catch(failAction)}
                  />
                )}
              </div>
            )}
            </div>
            {index > 0 && (
              <button type="button" className="viewer-arrow viewer-arrow-previous" aria-label={t.previous} title={t.previous} onClick={() => go(index - 1)}>
                <ChevronLeft size={26} strokeWidth={2} aria-hidden />
              </button>
            )}
            {index < model.order.length - 1 && (
              <button type="button" className="viewer-arrow viewer-arrow-next" aria-label={t.next} title={t.next} onClick={() => go(index + 1)}>
                <ChevronRight size={26} strokeWidth={2} aria-hidden />
              </button>
            )}
          </div>
          <div className="viewer-bottom" data-video={playing || undefined}>
            {playing ? (
              <VideoControls
                player={player}
                fullscreen={fullscreen}
                keysOpen={keysOpen}
                onKeysOpen={setKeysOpen}
                onFullScreen={toggleFullScreen}
                onSaveFrame={saveFrame}
              />
            ) : (
              <Filmstrip model={model} index={index} onPick={onNavigate} />
            )}
          </div>
        </div>
        {showDetails && (
          <Details
            details={details}
            video={kind === "video" ? { info: player.info, playback: player.playback } : null}
            failed={failed}
            onHide={toggleDetails}
            onAdded={() => {
              refreshDetails();
              onAdded();
            }}
            onChanged={refreshDetails}
          />
        )}
      </div>
      {takenFor && <TakenDialog itemIds={takenFor} onClose={() => setTakenFor(null)} onDone={refreshDetails} />}
    </div>
  );
}

function MenuAction({
  icon,
  label,
  disabled,
  onPick,
}: {
  icon: ReactNode;
  label: string;
  disabled?: boolean;
  onPick(): void;
}) {
  return (
    <button type="button" role="menuitem" className="menu-item" disabled={disabled} onClick={onPick}>
      <span className="menu-check">{icon}</span>
      <span className="menu-label">{label}</span>
    </button>
  );
}
