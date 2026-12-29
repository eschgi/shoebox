// The details beside the viewer: when it was taken and where that date comes from (`TakenDetails`, which changes it), the camera, a video's picture and
// sound and how Shoebox plays it, the file, the place, the albums it is in, and when the file changed and Shoebox found
// it.

import {
  Camera,
  CalendarClock,
  Check,
  CircleAlert,
  Clapperboard,
  ExternalLink,
  FileImage,
  Film,
  Folder,
  Images,
  MapPin,
  Plus,
  X,
} from "lucide-react";
import type { ReactNode } from "react";
import type { AlbumSummary, ItemDetails, VideoInfo } from "../api/types";
import type { Formatter } from "../i18n/format";
import type { Dictionary } from "../i18n/en";
import { useI18n } from "../i18n/i18n";
import { errorText, useBackend, useLibrary, useNavigation, useToast } from "../state/app";
import { TakenDetails } from "../taken/TakenDetails";
import { AlbumCover, AlbumPicker } from "../timeline/AlbumPicker";
import type { Playback } from "./playback";

function Section({ icon, label, children }: { icon: ReactNode; label: string; children: ReactNode }) {
  return (
    <section className="details-section">
      <span className="details-icon">{icon}</span>
      <div className="details-body">
        <h3 className="details-label">{label}</h3>
        {children}
      </div>
    </section>
  );
}

function cameraName(camera: NonNullable<ItemDetails["camera"]>): string | null {
  const make = camera.make?.trim() ?? "";
  const model = camera.model?.trim() ?? "";
  if (!model) {
    return make || null;
  }
  return make && !model.toLowerCase().startsWith(make.toLowerCase()) ? `${make} ${model}` : model;
}

function exposureLine(camera: NonNullable<ItemDetails["camera"]>, f: Formatter): string | null {
  const parts: string[] = [];
  if (camera.fNumber !== null) {
    parts.push(`ƒ/${f.decimal(camera.fNumber, 1)}`);
  }
  if (camera.exposureTime) {
    const value = Number(camera.exposureTime);
    parts.push(Number.isFinite(value) ? f.seconds(value) : `${camera.exposureTime} s`);
  }
  if (camera.iso !== null) {
    parts.push(`ISO ${f.number(camera.iso)}`);
  }
  if (camera.focalLengthMm !== null) {
    parts.push(f.millimeters(camera.focalLengthMm));
  }
  return parts.length > 0 ? parts.join(" · ") : null;
}

function fileLine(details: ItemDetails, t: Dictionary, f: Formatter): string {
  const parts: string[] = [details.format];
  if (details.width !== null && details.height !== null) {
    parts.push(`${f.number(details.width)} × ${f.number(details.height)}`);
    if (details.kind === "photo") {
      const megapixels = (details.width * details.height) / 1_000_000;
      // 0.3 MP and 8.3 MP, but 24 MP: a whole number says too little of a small picture.
      parts.push(t.megapixels(f.decimal(megapixels, megapixels < 10 ? 1 : 0)));
    }
  }
  if (details.kind === "video" && details.durationMs !== null) {
    parts.push(f.duration(details.durationMs));
  }
  parts.push(f.bytes(details.sizeBytes));
  return parts.join(" · ");
}

/** A video's picture: its length, size and frames a second; its codec, HDR and bit rate. */
function pictureLines(info: VideoInfo, t: Dictionary, f: Formatter): string[] {
  const first: string[] = [];
  if (info.durationMs !== null) {
    first.push(f.duration(info.durationMs));
  }
  if (info.width !== null && info.height !== null) {
    first.push(`${f.number(info.width)} × ${f.number(info.height)}`);
  }
  if (info.frameRate !== null) {
    first.push(t.framesPerSecond(f.decimal(info.frameRate, 3)));
  }
  const second: string[] = [];
  if (info.videoCodec) {
    second.push(info.videoCodec);
  }
  if (info.hdr) {
    second.push("HDR");
  }
  if (info.bitRate !== null) {
    const megabits = info.bitRate / 1_000_000;
    second.push(t.megabitsPerSecond(f.decimal(megabits, megabits < 10 ? 1 : 0)));
  }
  return [first.join(" · "), second.join(" · ")].filter(Boolean);
}

/** A video's sound: its codec, its channels and its rate. */
function soundLine(info: VideoInfo, t: Dictionary, f: Formatter): string {
  if (!info.audioCodec && info.audioChannels === null) {
    return t.noSound;
  }
  const parts: string[] = [];
  if (info.audioCodec) {
    parts.push(info.audioCodec);
  }
  if (info.audioChannels !== null) {
    parts.push(t.channels(info.audioChannels));
  }
  if (info.audioSampleRate !== null) {
    parts.push(t.kilohertz(f.decimal(info.audioSampleRate / 1000, 1)));
  }
  return t.sound(parts.join(" · "));
}

function playbackChip(playback: Playback, t: Dictionary): string | null {
  switch (playback.kind) {
    case "direct":
      return t.playback.direct;
    case "convert":
      return t.playback.convert;
    case "unsupported":
      return playback.missing ? t.playback.missing : t.playback.unsupported;
    default:
      return null;
  }
}

function coordinates(details: NonNullable<ItemDetails["location"]>, t: Dictionary, f: Formatter): string {
  const latitude = `${f.decimal(Math.abs(details.latitude), 4, 4)}° ${details.latitude >= 0 ? t.compass.north : t.compass.south}`;
  const longitude = `${f.decimal(Math.abs(details.longitude), 4, 4)}° ${details.longitude >= 0 ? t.compass.east : t.compass.west}`;
  return `${latitude}, ${longitude}`;
}

export function Details({
  details,
  video,
  failed,
  onHide,
  onAdded,
  onChanged,
}: {
  details: ItemDetails | null;
  /** For a video: its facts, once read, and how the viewer plays it. */
  video: { info: VideoInfo | null; playback: Playback } | null;
  failed: boolean;
  onHide(): void;
  onAdded(): void;
  /** After its date taken changed. */
  onChanged(): void;
}) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const { albums } = useLibrary();
  const { navigate } = useNavigation();
  const toast = useToast();

  const summaries = new Map<string, AlbumSummary>();
  for (const album of [...albums.own, ...albums.folders]) {
    summaries.set(`${album.kind}:${album.id}`, album);
  }

  const reveal = () => {
    if (details) {
      backend.revealInExplorer(details.id).catch((error: unknown) => toast.show({ message: errorText(t, error), tone: "error" }));
    }
  };
  const copyPath = () => {
    if (!details) {
      return;
    }
    const copied = navigator.clipboard?.writeText(details.path);
    if (copied) {
      copied.then(
        () => toast.show({ message: t.pathCopied }),
        () => toast.show({ message: t.errors.other, tone: "error" }),
      );
    }
  };

  return (
    <aside className="details" aria-label={t.details}>
      <header className="details-header">
        <h2>{t.details}</h2>
        <button type="button" className="icon-btn" aria-label={t.hideDetails} title={t.hideDetails} onClick={onHide}>
          <X size={18} strokeWidth={2} aria-hidden />
        </button>
      </header>
      {failed && <p className="details-failed">{t.detailsFailed}</p>}
      {details && (
        <div className="details-sections">
          <Section icon={<CalendarClock size={18} strokeWidth={2} />} label={t.taken}>
            <TakenDetails key={details.id} details={details} onChanged={onChanged} />
          </Section>

          {details.camera && (cameraName(details.camera) || details.camera.lens || exposureLine(details.camera, f)) && (
            <Section icon={<Camera size={18} strokeWidth={2} />} label={t.camera}>
              {cameraName(details.camera) && <p className="details-value">{cameraName(details.camera)}</p>}
              {details.camera.lens && <p className="details-line">{details.camera.lens}</p>}
              {exposureLine(details.camera, f) && <p className="details-line">{exposureLine(details.camera, f)}</p>}
            </Section>
          )}

          {video?.info && (
            <Section icon={<Clapperboard size={18} strokeWidth={2} />} label={t.video}>
              {pictureLines(video.info, t, f).map((line, index) => (
                <p key={line} className={index === 0 ? "details-value" : "details-line"}>
                  {line}
                </p>
              ))}
              <p className="details-line">{soundLine(video.info, t, f)}</p>
              {playbackChip(video.playback, t) && (
                <span className="details-chip">
                  {video.playback.kind === "unsupported" ? (
                    <CircleAlert size={13} strokeWidth={2.5} aria-hidden />
                  ) : (
                    <Check size={13} strokeWidth={2.5} aria-hidden />
                  )}
                  {playbackChip(video.playback, t)}
                </span>
              )}
            </Section>
          )}

          <Section
            icon={details.kind === "video" ? <Film size={18} strokeWidth={2} /> : <FileImage size={18} strokeWidth={2} />}
            label={t.file}
          >
            <p className="details-value selectable">{details.fileName}</p>
            <p className="details-line">{fileLine(details, t, f)}</p>
            {details.rotationKept && <p className="details-line">{t.rotationKept}</p>}
            <p className="details-line details-path selectable">{details.folderPath}</p>
            <div className="details-links">
              <button type="button" className="btn btn-link" onClick={reveal}>
                {t.showInExplorer}
              </button>
              <button type="button" className="btn btn-link" onClick={copyPath}>
                {t.copyPath}
              </button>
            </div>
          </Section>

          {details.location && (
            <Section icon={<MapPin size={18} strokeWidth={2} />} label={t.location}>
              <p className="details-value selectable">{coordinates(details.location, t, f)}</p>
              {details.location.altitudeM !== null && (
                <p className="details-line">
                  {details.location.altitudeM >= 0
                    ? t.aboveSeaLevel(f.meters(details.location.altitudeM))
                    : t.belowSeaLevel(f.meters(-details.location.altitudeM))}
                </p>
              )}
              <div className="details-links">
                <a
                  className="btn btn-link"
                  href={`https://www.openstreetmap.org/?mlat=${details.location.latitude}&mlon=${details.location.longitude}#map=14/${details.location.latitude}/${details.location.longitude}`}
                  target="_blank"
                  rel="noreferrer noopener"
                >
                  {t.openInMap}
                  <ExternalLink size={13} strokeWidth={2} aria-hidden />
                </a>
              </div>
            </Section>
          )}

          <Section icon={<Images size={18} strokeWidth={2} />} label={t.albums}>
            <div className="details-albums">
              {details.albums.map((link) => {
                const summary = summaries.get(`${link.kind}:${link.id}`);
                return (
                  <button
                    key={`${link.kind}:${link.id}`}
                    type="button"
                    className="album-chip"
                    onClick={() => navigate({ page: "album", album: { kind: link.kind, id: link.id } })}
                  >
                    {link.kind === "folder" || !summary ? (
                      <Folder size={15} strokeWidth={2} aria-hidden />
                    ) : (
                      <AlbumCover album={summary} size="chip" />
                    )}
                    <span>{link.name}</span>
                  </button>
                );
              })}
              <AlbumPicker
                itemIds={[details.id]}
                suggestedName={f.dateLong(details.takenLocal)}
                onAdded={onAdded}
                align="end"
                trigger={(open, toggle) => (
                  <button type="button" className="album-chip album-chip-add" aria-expanded={open} onClick={toggle}>
                    <Plus size={15} strokeWidth={2} aria-hidden />
                    <span>{t.add}</span>
                  </button>
                )}
              />
            </div>
          </Section>

          <div className="details-dates">
            <div>
              <h3 className="details-label">{t.modified}</h3>
              <p className="details-line">{f.instant(details.modifiedAt)}</p>
            </div>
            <div>
              <h3 className="details-label">{t.addedOn}</h3>
              <p className="details-line">{f.instant(details.addedAt)}</p>
            </div>
          </div>
        </div>
      )}
    </aside>
  );
}
