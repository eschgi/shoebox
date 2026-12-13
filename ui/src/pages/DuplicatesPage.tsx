// The page Duplicates (docs/ui.md): the groups of files the same byte for byte and of photos and videos that look
// alike, the newest first. In each, the one suggested is marked Keep and the others go to the Recycle Bin; a click on a
// tile turns it from one to the other, at least one stays kept. Keep all hides a group for good; moving to the Recycle
// Bin lets one kept alone join the albums of those that go. How alike counts is the setting at the top.

import { Copy, ExternalLink, Image, LoaderCircle, Video } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import type {
  DuplicateGroup,
  DuplicateList,
  DuplicateMember,
  DuplicateResolution,
  SimilarDuplicates,
} from "../api/types";
import { ConfirmDialog } from "../components/Dialog";
import { FileKindIcon, typeLabel } from "../files/kinds";
import { useI18n } from "../i18n/i18n";
import {
  errorText,
  useBackend,
  useIndexStatus,
  useNavigation,
  useSettings,
  useThrottled,
  useToast,
} from "../state/app";
import "./duplicates.css";

/** How many groups the page shows at first, and more at each click. */
const GROUPS_AT_ONCE = 40;

const SIMILAR: readonly SimilarDuplicates[] = ["off", "strict", "normal", "loose"];

/** Each group's members to keep, by the group's key: the one suggested until the user chooses. */
type Choices = ReadonlyMap<number, ReadonlySet<number>>;

export function keptOf(group: DuplicateGroup, choices: Choices): ReadonlySet<number> {
  const chosen = choices.get(group.key);
  if (chosen) {
    const present = new Set(group.members.filter((member) => chosen.has(member.key)).map((member) => member.key));
    if (present.size > 0) {
      return present;
    }
  }
  return new Set([group.keep]);
}

/** What a group's choice does: those kept stay, the others go to the Recycle Bin. */
export function resolutionOf(group: DuplicateGroup, choices: Choices): DuplicateResolution {
  const kept = keptOf(group, choices);
  return {
    keep: group.members.filter((member) => kept.has(member.key)).map((member) => member.key),
    recycle: group.members.filter((member) => !kept.has(member.key)).map((member) => member.key),
  };
}

/** The bytes the choices free: the size of every member that goes. */
export function bytesToFree(groups: readonly DuplicateGroup[], choices: Choices): number {
  let total = 0;
  for (const group of groups) {
    const kept = keptOf(group, choices);
    for (const member of group.members) {
      if (!kept.has(member.key)) {
        total += member.sizeBytes;
      }
    }
  }
  return total;
}

export function DuplicatesPage() {
  const backend = useBackend();
  const { t, f } = useI18n();
  const { show } = useToast();
  const { settings, update } = useSettings();
  const { status } = useIndexStatus();
  const [list, setList] = useState<DuplicateList | null>(null);
  const [choices, setChoices] = useState<Choices>(new Map());
  const [shown, setShown] = useState(GROUPS_AT_ONCE);
  const [busy, setBusy] = useState(false);
  const [confirming, setConfirming] = useState(false);

  const load = useCallback(() => {
    backend.duplicates().then(setList, (error: unknown) => show({ message: errorText(t, error), tone: "error" }));
  }, [backend, t, show]);
  const reload = useThrottled(load, 1000);

  useEffect(load, [load]);
  useEffect(
    () =>
      backend.onLibraryChanged((change) => {
        if (change.duplicates) {
          reload();
        }
      }),
    [backend, reload],
  );
  // What is still to compare goes down as the indexer works, and the page says so when it is done.
  const comparing = status.state === "duplicates";
  useEffect(() => {
    if (!comparing) {
      reload();
    }
  }, [comparing, reload]);

  const groups = useMemo(() => list?.groups ?? [], [list]);
  const toFree = useMemo(() => bytesToFree(groups, choices), [groups, choices]);

  const toggle = (group: DuplicateGroup, key: number) => {
    const kept = new Set(keptOf(group, choices));
    if (kept.has(key)) {
      if (kept.size === 1) {
        return;
      }
      kept.delete(key);
    } else {
      kept.add(key);
    }
    setChoices((previous) => new Map(previous).set(group.key, kept));
  };

  const resolve = async (resolutions: DuplicateResolution[]) => {
    setBusy(true);
    try {
      const outcome = await backend.resolveDuplicates(resolutions);
      show({
        message: t.resolvedToast(outcome.recycled, outcome.failed),
        tone: outcome.failed > 0 ? "error" : "info",
      });
    } catch (error) {
      show({ message: errorText(t, error), tone: "error" });
    } finally {
      setBusy(false);
      load();
    }
  };

  const keepAll = async (group: DuplicateGroup) => {
    setBusy(true);
    try {
      await backend.keepDuplicates([group.members.map((member) => member.key)]);
      show({ message: t.keepAllDone });
    } catch (error) {
      show({ message: errorText(t, error), tone: "error" });
    } finally {
      setBusy(false);
      load();
    }
  };

  const resolutions = groups.map((group) => resolutionOf(group, choices)).filter((one) => one.recycle.length > 0);
  const recycling = resolutions.reduce((sum, one) => sum + one.recycle.length, 0);
  const pending = list?.pending ?? 0;

  return (
    <div className="duplicates-page">
      <header className="page-header">
        <div className="page-title">
          <h1>{t.duplicatesPage}</h1>
          {groups.length > 0 && (
            <span className="page-count">{t.duplicatesSummary(groups.length, f.bytes(toFree))}</span>
          )}
        </div>
        <div className="page-controls">
          <button
            type="button"
            className="btn btn-outline btn-sm"
            disabled={busy || recycling === 0}
            onClick={() => setConfirming(true)}
          >
            {t.resolveAll}
          </button>
        </div>
      </header>
      <div className="duplicates-scroll">
        <div className="duplicates-column">
          <section className="duplicates-settings" aria-label={t.lookAlike}>
            <div className="duplicates-setting">
              <span className="duplicates-setting-label">{t.lookAlike}</span>
              <div className="segmented" role="group" aria-label={t.lookAlike}>
                {SIMILAR.map((choice) => (
                  <button
                    key={choice}
                    type="button"
                    aria-pressed={settings.similarDuplicates === choice}
                    onClick={() => update({ similarDuplicates: choice })}
                  >
                    {t.similarChoices[choice]}
                  </button>
                ))}
              </div>
            </div>
            <p className="duplicates-setting-detail">{t.similarDetail[settings.similarDuplicates]}</p>
            <p className="duplicates-note">{t.duplicatesNote}</p>
            {pending > 0 && (
              <p className="duplicates-pending" role="status">
                <LoaderCircle size={15} strokeWidth={2} className="spin" aria-hidden />
                {t.stillComparing(pending)}
              </p>
            )}
          </section>
          {list && groups.length === 0 && (
            <div className="empty">
              <span className="empty-icon">
                <Copy size={26} strokeWidth={1.75} aria-hidden />
              </span>
              <h2>{t.noDuplicates}</h2>
              <p>{pending > 0 ? t.noDuplicatesYet : t.noDuplicatesDetail}</p>
            </div>
          )}
          {groups.slice(0, shown).map((group) => (
            <GroupCard
              key={group.key}
              group={group}
              kept={keptOf(group, choices)}
              busy={busy}
              onToggle={(key) => toggle(group, key)}
              onKeepAll={() => void keepAll(group)}
              onResolve={() => void resolve([resolutionOf(group, choices)])}
            />
          ))}
          {groups.length > shown && (
            <button
              type="button"
              className="btn btn-outline duplicates-more"
              onClick={() => setShown((count) => count + GROUPS_AT_ONCE)}
            >
              {t.showMoreGroups(Math.min(GROUPS_AT_ONCE, groups.length - shown))}
            </button>
          )}
        </div>
      </div>
      {confirming && (
        <ConfirmDialog
          title={t.resolveAllQuestion(recycling)}
          detail={t.resolveAllDetail(resolutions.length)}
          confirmLabel={t.moveToRecycleBin}
          danger
          onCancel={() => setConfirming(false)}
          onConfirm={() => {
            setConfirming(false);
            void resolve(resolutions);
          }}
        />
      )}
    </div>
  );
}

/** The facts that tell the members apart, each by its name, for marking those that differ. */
interface Facts {
  format: string;
  size: string;
  picture: string | null;
  taken: string | null;
  camera: string | null;
  folder: string;
  modified: string;
}

function GroupCard({
  group,
  kept,
  busy,
  onToggle,
  onKeepAll,
  onResolve,
}: {
  group: DuplicateGroup;
  kept: ReadonlySet<number>;
  busy: boolean;
  onToggle(key: number): void;
  onKeepAll(): void;
  onResolve(): void;
}) {
  const { t, f } = useI18n();
  const facts = group.members.map((member): Facts => {
    const picture =
      member.durationMs !== null
        ? `${member.width && member.height ? `${t.pixels(member.width, member.height)} · ` : ""}${f.duration(member.durationMs)}`
        : member.width && member.height
          ? t.pixels(member.width, member.height)
          : null;
    return {
      format: member.format ?? typeLabel(t, member.name, member.fileKind ?? "other"),
      size: f.bytes(member.sizeBytes),
      picture,
      taken: member.takenLocal ? f.fullDate(member.takenLocal) : null,
      camera: member.camera,
      folder: member.folder,
      modified: f.instant(member.modifiedAt),
    };
  });
  const differs = (fact: keyof Facts) => new Set(facts.map((one) => one[fact])).size > 1;
  const different = {
    format: differs("format"),
    size: differs("size"),
    picture: differs("picture"),
    taken: differs("taken"),
    camera: differs("camera"),
    folder: differs("folder"),
    modified: differs("modified"),
  } satisfies Record<keyof Facts, boolean>;
  const total = group.members.reduce((sum, member) => sum + member.sizeBytes, 0);
  const going = group.members.length - kept.size;
  return (
    <section className="duplicate-group" aria-label={group.members[0]?.name}>
      <div className="duplicate-group-head">
        <span className="duplicate-chip" data-identical={group.identical || undefined}>
          {group.identical ? t.identical : t.alike}
        </span>
        <span className="duplicate-group-what">{t.groupWhat(group.members.length, f.bytes(total))}</span>
        <span className="duplicate-group-actions">
          <button type="button" className="btn btn-ghost btn-sm" disabled={busy} onClick={onKeepAll}>
            {t.keepAll}
          </button>
          <button type="button" className="btn btn-danger btn-sm" disabled={busy || going === 0} onClick={onResolve}>
            {t.recycleSome(going)}
          </button>
        </span>
      </div>
      <ul className="duplicate-members">
        {group.members.map((member, index) => (
          <MemberTile
            key={member.key}
            member={member}
            facts={facts[index]!}
            different={different}
            kept={kept.has(member.key)}
            suggested={member.key === group.keep}
            onToggle={() => onToggle(member.key)}
          />
        ))}
      </ul>
    </section>
  );
}

function MemberTile({
  member,
  facts,
  different,
  kept,
  suggested,
  onToggle,
}: {
  member: DuplicateMember;
  facts: Facts;
  different: Record<keyof Facts, boolean>;
  kept: boolean;
  suggested: boolean;
  onToggle(): void;
}) {
  const backend = useBackend();
  const { navigate } = useNavigation();
  const { t } = useI18n();
  const [failed, setFailed] = useState(false);
  const item = member.key > 0;
  const url = item
    ? backend.thumbnailUrl(member.key, member.stamp, "grid")
    : backend.fileThumbnailUrl(-member.key, member.stamp, "grid");
  const open = () => void (item ? backend.openInDefaultApp(member.key) : backend.openFile(-member.key));
  const showInFolders = () =>
    navigate({
      page: "folders",
      folder: member.folderId,
      select: item ? { items: [member.key] } : { files: [-member.key] },
    });
  const fact = (name: keyof Facts, label: string | null, value: string | null) =>
    value !== null && (
      <div className="duplicate-fact" data-differs={different[name] || undefined}>
        {label && <dt>{label}</dt>}
        <dd>{value}</dd>
      </div>
    );
  return (
    <li className="duplicate-member" data-kept={kept || undefined}>
      <button
        type="button"
        className="duplicate-preview"
        aria-pressed={kept}
        aria-label={t.keepOrNot(member.name, kept)}
        title={t.keepOrNot(member.name, kept)}
        onClick={onToggle}
      >
        {url && !failed ? (
          <img src={url} alt="" loading="lazy" draggable={false} onError={() => setFailed(true)} />
        ) : member.itemKind === "video" ? (
          <Video size={34} strokeWidth={1.75} aria-hidden />
        ) : member.itemKind === "photo" ? (
          <Image size={34} strokeWidth={1.75} aria-hidden />
        ) : (
          <FileKindIcon name={member.name} kind={member.fileKind ?? "other"} size={34} />
        )}
        <span className="duplicate-verdict">{kept ? t.keep : t.toRecycleBin}</span>
        {suggested && <span className="duplicate-suggested">{t.suggested}</span>}
      </button>
      <div className="duplicate-name">
        <span className="duplicate-name-text selectable" title={member.name}>
          {member.name}
        </span>
        <button
          type="button"
          className="icon-btn duplicate-open"
          aria-label={t.openInDefaultApp}
          title={t.openInDefaultApp}
          onClick={open}
        >
          <ExternalLink size={15} strokeWidth={2} aria-hidden />
        </button>
      </div>
      <dl className="duplicate-facts">
        <div className="duplicate-fact">
          <dt>{t.file}</dt>
          <dd>
            <span data-differs={different.format || undefined}>{facts.format}</span>
            {" · "}
            <span data-differs={different.size || undefined}>{facts.size}</span>
          </dd>
        </div>
        {fact("picture", null, facts.picture)}
        {fact("taken", t.taken, facts.taken)}
        {fact("camera", t.camera, facts.camera)}
        <div className="duplicate-fact" data-differs={different.folder || undefined}>
          <dt>{t.folder}</dt>
          <dd>
            <button type="button" className="duplicate-folder" title={t.showInFolders} onClick={showInFolders}>
              {facts.folder}
            </button>
          </dd>
        </div>
        {fact("modified", t.modified, facts.modified)}
        {(member.albums > 0 || item) && (
          <div className="duplicate-fact duplicate-fact-quiet">
            <dd>
              {[member.albums > 0 ? t.inAlbums(member.albums) : null, item ? t.detailsCount(member.details) : null]
                .filter((part) => part !== null)
                .join(" · ")}
            </dd>
          </div>
        )}
      </dl>
    </li>
  );
}
