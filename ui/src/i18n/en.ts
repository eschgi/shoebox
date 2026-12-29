// The UI's words in English: the source the German and Italian dictionaries are typed by. A string that holds a number
// is a function that picks its plural through Intl.PluralRules (Formatter.plural); a day or a month reaches a function
// as a sentence writes it (Formatter.day, Formatter.month).

import type {
  DeviceKind,
  DragKey,
  DragMode,
  DropMode,
  ErrorCode,
  FileKind,
  GroupBy,
  ItemKind,
  KeptReason,
  MissingCodec,
  NetworkKind,
  ReceiveState,
  ShowFilter,
  SimilarDuplicates,
  TakenSource,
} from "../api/types";
import type { Formatter } from "./format";

/** The name of a key that changes a drag. */
function keyName(which: string): string {
  return which === "alt" ? "Alt" : which === "shift" ? "Shift" : "Ctrl";
}

/** What a drag does, as a verb. */
function dragVerb(mode: string): string {
  return mode === "copy" ? "copy" : mode === "ask" ? "ask" : "move";
}

function thing(kind: ItemKind): string {
  return kind === "video" ? "video" : "photo";
}

export function makeEn(f: Formatter) {
  const n = f.number;
  const one = (count: number) => f.plural(count) === "one";
  const items = (count: number) => (one(count) ? `${n(count)} item` : `${n(count)} items`);
  const folders = (count: number) => (one(count) ? `${n(count)} folder` : `${n(count)} folders`);
  const files = (count: number) => (one(count) ? `${n(count)} file` : `${n(count)} files`);
  const albums = (count: number) => (one(count) ? `${n(count)} album` : `${n(count)} albums`);
  /** What a selection holds, in a sentence: `9 items`, `2 files and 1 folder`. */
  const what = (itemCount: number, fileCount: number, folderCount: number) =>
    f.list(
      [
        itemCount > 0 ? items(itemCount) : null,
        fileCount > 0 ? files(fileCount) : null,
        folderCount > 0 ? folders(folderCount) : null,
      ].filter((part): part is string => part !== null),
    );

  return {
    loadFailed: "Shoebox could not open its library.",
    tryAgain: "Try again",
    errors: {
      notFound: "It is no longer there.",
      invalid: "That cannot be done.",
      exists: "A file or folder of that name is there already.",
      database: "The library could not be read or saved.",
      io: "A file or folder could not be read or written.",
      decode: "The file could not be read.",
      other: "Something went wrong.",
    } satisfies Record<ErrorCode, string>,

    // Sidebar and searching albums
    searchShortcut: "Ctrl K",
    clearSearch: "Clear the search",
    noAlbumMatches: (query: string) => `No album matches “${query}”`,
    openAlbums: "Open Albums",
    timeline: "Timeline",
    albums: "Albums",
    foldersPage: "Folders",
    collapse: "Collapse",
    expand: "Expand",
    collapseSidebar: "Collapse the sidebar",
    expandSidebar: "Expand the sidebar",
    collapseShortcut: "Ctrl B",
    recentAlbums: "Recent albums",
    newAlbum: "New album",
    settings: "Settings",
    folder: "Folder",

    // Duplicates
    duplicatesPage: "Duplicates",
    duplicatesSummary: (groupCount: number, bytes: string) =>
      `${one(groupCount) ? `${n(groupCount)} group` : `${n(groupCount)} groups`} · ${bytes} to free`,
    stillComparing: (count: number) =>
      one(count) ? `Still comparing: ${n(count)} file or photo to go` : `Still comparing: ${n(count)} files and photos to go`,
    lookAlike: "Photos and videos that look alike",
    similarChoices: { off: "Off", strict: "Strict", normal: "Normal", loose: "Loose" } satisfies Record<SimilarDuplicates, string>,
    similarDetail: {
      off: "Only files that are the same byte for byte.",
      strict: "Files the same byte for byte, and photos and videos copied smaller or saved again, as a messenger sends them.",
      normal: "Also copies cropped a little, made lighter or darker, or edited.",
      loose: "Also photos taken one after the other of the same thing: look at each before it goes.",
    } satisfies Record<SimilarDuplicates, string>,
    duplicatesNote:
      "Shoebox compares on this PC alone: the bytes of files of the same size, and what photos and videos look like, with an image model it holds. Nothing leaves the PC.",
    identical: "Same byte for byte",
    alike: "Look alike",
    groupWhat: (count: number, bytes: string) => `${n(count)} files · ${bytes}`,
    keep: "Keep",
    toRecycleBin: "To the Recycle Bin",
    suggested: "Suggested",
    keepOrNot: (name: string, kept: boolean) => (kept ? `Keep ${name}: click to move it to the Recycle Bin` : `${name} goes to the Recycle Bin: click to keep it`),
    keepAll: "Keep all",
    keepAllDone: "Kept all of them: they won’t be shown together again.",
    recycleSome: (count: number) => `Move ${n(count)} to the Recycle Bin`,
    resolveAll: "Resolve all…",
    resolveAllQuestion: (count: number) =>
      one(count) ? `Move ${n(count)} duplicate to the Recycle Bin?` : `Move ${n(count)} duplicates to the Recycle Bin?`,
    resolveAllDetail: (groupCount: number) =>
      `In ${one(groupCount) ? "the group" : `each of the ${n(groupCount)} groups`}, what is marked Keep stays, the one suggested unless you chose; kept alone, it joins the albums the others were in. What goes can be put back from the Recycle Bin.`,
    resolvedToast: (count: number, failed: number) =>
      failed > 0
        ? `Moved ${n(count)} to the Recycle Bin; ${n(failed)} could not be moved`
        : `Moved ${n(count)} to the Recycle Bin`,
    pixels: (width: number, height: number) => `${n(width)} × ${n(height)}`,
    inAlbums: (count: number) => (one(count) ? `In ${n(count)} album` : `In ${n(count)} albums`),
    detailsCount: (count: number) => (count === 0 ? "No details of its own" : one(count) ? `${n(count)} detail of its own` : `${n(count)} details of its own`),
    noDuplicates: "No duplicates",
    noDuplicatesDetail: "No two files are the same byte for byte, and no photos or videos look alike.",
    noDuplicatesYet: "None found yet. Shoebox goes on comparing in the background.",
    showMoreGroups: (count: number) => `Show ${n(count)} more`,

    // The library's state
    upToDate: "Up to date",
    indexing: "Indexing",
    makingThumbnails: "Making thumbnails",
    comparingDuplicates: "Looking for duplicates",
    paused: "Paused",
    itemsOf: (done: number, total: number) => `${n(done)} of ${items(total)}`,
    lookingIn: (path: string) => `Looking in ${path}`,
    readingFolder: (path: string) => `Reading ${path}`,
    pausedByUser: "Paused until you go on",
    pausedOnBattery: "Waits until the PC is plugged in",
    libraryFiles: (fileCount: number, folderCount: number) => `${files(fileCount)} in ${folders(folderCount)}`,
    indexed: "Indexed",
    thumbnailsLine: "Thumbnails",
    filesOf: (done: number, total: number) => `${n(done)} of ${files(total)}`,
    countOf: (done: number, total: number) => `${n(done)} of ${n(total)}`,
    filesIndexed: (done: number, total: number) => `${n(done)} of ${files(total)} indexed`,
    thumbnailsMade: (done: number, total: number) =>
      one(total) ? `${n(done)} of ${n(total)} thumbnail` : `${n(done)} of ${n(total)} thumbnails`,
    watching: "Watching for new files",
    pauseIndexing: "Pause indexing",
    resumeIndexing: "Go on indexing",

    // The timeline's top bar
    items,
    show: "Show",
    shows: {
      all: "Photos and videos",
      photos: "Photos",
      videos: "Videos",
      documents: "Documents",
      audio: "Audio",
      archives: "Archives",
      other: "Other",
      everything: "Everything",
    } satisfies Record<ShowFilter, string>,
    showLabel: (shown: string) => `Show: ${shown}`,
    showNote: "Everything, sorted by Date added, is what came lately.",
    sortBy: "Sort by",
    sortFields: {
      taken: "Date taken",
      modified: "Date modified",
      added: "Date added",
      name: "Name",
      size: "File size",
    },
    sortDetails: {
      taken: "From the photo’s or video’s own data",
      modified: "When the file last changed",
      added: "When Shoebox first found it",
      name: "The file name",
      size: "How large the file is",
    },
    order: "Order",
    orders: {
      newest: "Newest first",
      oldest: "Oldest first",
      az: "A to Z",
      za: "Z to A",
      largest: "Largest first",
      smallest: "Smallest first",
    },
    groupBy: "Group by",
    groupings: { day: "Day", month: "Month" } satisfies Record<GroupBy, string>,
    sortNote:
      "The dates group the timeline into days or months; a file that is no photo or video goes by its date modified. Name and size show one grid.",
    sortLabel: (field: string, order: string) => `Sort: ${field}, ${order}`,
    thumbnailSize: "Thumbnail size",

    // A selection
    clearSelection: "Clear the selection",
    selected: (count: number) => `${n(count)} selected`,
    fromDay: (day: string) => `from ${day}`,
    fromMonth: (month: string) => `from ${month}`,
    fromDays: (count: number) => (one(count) ? `from ${n(count)} day` : `from ${n(count)} days`),
    addToAlbum: "Add to album",
    copyTo: "Copy to…",
    moveTo: "Move to…",
    showInExplorer: "Show in Explorer",
    showInFolders: "Show in Folders",
    showWhereInFolders: (where: string) => `Show in Folders: ${where}`,
    moveToRecycleBin: "Move to the Recycle Bin",
    removeFromAlbum: "Remove from album",
    renameEllipsis: "Rename…",
    moreActions: "More",
    // Shoebox's menu on a tile or a folder, and the keys it names
    pathsCopied: (count: number) => (one(count) ? "Copied the path" : `Copied ${n(count)} paths`),
    pathsNotCopied: "The path could not be copied",
    slideshowFromHere: "Slideshow from here",
    slideshowOfThese: "Slideshow of these",

    // Where Copy to… and Move to… go, renaming, and a new folder
    copyWhatTo: (itemCount: number, fileCount: number, folderCount: number) =>
      `Copy ${what(itemCount, fileCount, folderCount)} to`,
    moveWhatTo: (itemCount: number, fileCount: number, folderCount: number) =>
      `Move ${what(itemCount, fileCount, folderCount)} to`,
    copyHere: "Copy here",
    moveHere: "Move here",
    anotherFolder: "Another folder…",
    destinationNote: "A name taken there gets a number: nothing is replaced.",
    renameTitle: "Rename",
    newName: "New name",
    invalidName: "A name can’t be empty, hold \\ / : * ? \" < > |, or end in a dot or a space.",
    renamedTo: (name: string) => `Renamed it ${name}`,
    renameNote: "The ending stays, and a name another file there has is not taken.",
    renameFolderNote: "A name another folder there has is not taken.",
    newFolder: "New folder",
    newFolderIn: (folder: string) => `New folder in ${folder}`,
    folderName: "Name",
    folderMade: (name: string) => `Made the folder ${name}`,

    // Adding to an album
    addItemsTo: (count: number) => `Add ${items(count)} to`,
    findOrName: "Find or name an album",
    newAlbumNamed: (name: string) => `New album “${name}”`,
    madeWith: (count: number) => (one(count) ? "Made with this item" : `Made with these ${n(count)} items`),
    noneOfYours: (query: string) => `None of your albums matches “${query}”`,
    untitledAlbum: "Untitled album",
    noAlbumsYet: "You have no albums of your own yet.",
    folderHint: "Albums from folders follow their folder: Copy to… and Move to… put items into one.",

    // Confirmations
    added: (count: number, album: string) => `Added ${items(count)} to ${album}`,
    openAlbum: "Open album",
    dismiss: "Dismiss",
    copied: (count: number, destination: string) => `Copied ${items(count)} to ${destination}`,
    copyFailed: (count: number) => `${n(count)} could not be copied`,
    moved: (count: number, destination: string) => `Moved ${items(count)} to ${destination}`,
    moveFailed: (count: number) => `${n(count)} could not be moved`,
    movedAlreadyThere: (count: number) => `${n(count)} already there`,
    alreadyIn: (destination: string) => `Already in ${destination}`,
    movedOutside: (count: number): string =>
      one(count)
        ? "That folder is not in the library, so Shoebox no longer shows it."
        : "That folder is not in the library, so Shoebox no longer shows them.",
    copiedWhat: (destination: string, itemCount: number, fileCount: number, folderCount: number) =>
      `Copied ${what(itemCount, fileCount, folderCount)} to ${destination}`,
    movedWhat: (destination: string, itemCount: number, fileCount: number, folderCount: number) =>
      `Moved ${what(itemCount, fileCount, folderCount)} to ${destination}`,
    recycledWhat: (itemCount: number, fileCount: number, folderCount: number) =>
      `Moved ${what(itemCount, fileCount, folderCount)} to the Recycle Bin`,
    copiedOf: (done: number, total: number, destination: string) => `Copied ${n(done)} of ${n(total)} to ${destination}`,
    movedOf: (done: number, total: number, destination: string) => `Moved ${n(done)} of ${n(total)} to ${destination}`,
    recycledOf: (done: number, total: number) => `Moved ${n(done)} of ${n(total)} to the Recycle Bin`,
    copyStopped: (done: number, total: number, destination: string) =>
      done === 0 ? "Stopped: nothing was copied" : `Stopped: copied ${n(done)} of ${n(total)} to ${destination}`,
    moveStopped: (done: number, total: number, destination: string) =>
      done === 0
        ? "Stopped: everything is where it was"
        : `Stopped: moved ${n(done)} of ${n(total)} to ${destination}, the rest is where it was`,
    moveStoppedWhole: (count: number): string =>
      one(count) ? "Stopped: the folder is where it was, whole" : "Stopped: the folders are where they were, whole",
    droppedIn: (destination: string) => `Copied what you dropped to ${destination}`,
    droppedMovedIn: (destination: string) => `Moved what you dropped to ${destination}`,
    // A copy or a move as it goes, in its card at the bottom of the window.
    transferWhat: (itemCount: number, fileCount: number, folderCount: number) =>
      itemCount + fileCount + folderCount === 0 ? "nothing" : what(itemCount, fileCount, folderCount),
    transferCopying: (things: string, where: string) => `Copying ${things} to ${where}`,
    transferMoving: (things: string, where: string) => `Moving ${things} to ${where}`,
    transferCopyingDropped: (where: string) => `Copying what you dropped to ${where}`,
    transferMovingDropped: (where: string) => `Moving what you dropped to ${where}`,
    transferBytes: (done: string, total: string) => `${done} of ${total}`,
    transferPreparing: "Getting ready…",
    transferAnotherDrive: (name: string) =>
      `Another drive: all of it is copied first, and only then does ${name} leave its place.`,
    transferStop: "Stop",
    transferStopping: "Stopping…",
    transferOnTheWay: (percent: string) => `On its way · ${percent}`,
    // Dragging what is selected, or a tile, onto a folder.
    dragMoveTo: (name: string) => `Move to ${name}`,
    dragCopyTo: (name: string) => `Copy to ${name}`,
    dragAskTo: (name: string) => `Move or copy to ${name}`,
    /** What a key does while dragging, set to move, copy or ask: held (the key that changes it now), or not, by the
     * key set to change it. */
    dragHint: (mode: DragMode, key: DragKey, held: "ctrl" | "shift" | "alt" | null): string | null => {
      if (held) {
        return `Without ${keyName(held)}: ${dragVerb(mode)}`;
      }
      if (key === "ctrlShift") {
        return mode === "move" ? "Ctrl: copy instead" : mode === "copy" ? "Shift: move instead" : "Ctrl: copy · Shift: move";
      }
      return mode === "ask" ? null : `${keyName(key)}: ${mode === "move" ? "copy" : "move"} instead`;
    },
    /** Dragged out of the window, Explorer copies it into the folder it is dropped on, or moves it there. */
    dragOut: (act: "move" | "copy"): string =>
      act === "move" ? "Out of the window: move to Explorer" : "Out of the window: copy to Explorer",
    /** Over Folders in the sidebar, which opens once the pointer rests there. */
    dragOpensFolders: "Hold here to open Folders",
    /** Dropped from Explorer on a page without folders: a menu then asks for the folder. */
    dropChooseFolder: (mode: DragMode): string =>
      mode === "copy"
        ? "Drop it, then choose the folder to copy it into"
        : mode === "move"
          ? "Drop it, then choose the folder to move it into"
          : "Drop it, then choose a folder",
    dropWhichFolder: "Into which folder?",
    dragIntoItself: "A folder cannot go into itself",
    dragAlreadyHere: "Already here",
    dragOntoFolder: "Onto a folder in the tree, or a folder's tile",
    dropOntoFolder: (mode: DropMode): string =>
      mode === "copy"
        ? "Onto a folder, to copy it there"
        : mode === "move"
          ? "Onto a folder, to move it there"
          : "Onto a folder: Shoebox asks what to do",
    // A drop that asks
    dragAskTitle: (things: string, where: string) => `${things} into ${where}`,
    dropAskTitle: (where: string) => `What you dropped, into ${where}`,
    recycleWhatQuestion: (itemCount: number, fileCount: number, folderCount: number) =>
      itemCount + fileCount + folderCount === 1
        ? itemCount === 1
          ? "Move this item to the Recycle Bin?"
          : fileCount === 1
            ? "Move this file to the Recycle Bin?"
            : "Move this folder to the Recycle Bin?"
        : `Move ${what(itemCount, fileCount, folderCount)} to the Recycle Bin?`,
    recycleWhatDetail: (count: number, withFolders: boolean): string =>
      withFolders
        ? "A folder goes with everything in it. You can put it back from the Recycle Bin."
        : one(count)
          ? "You can put it back from the Recycle Bin."
          : "You can put them back from the Recycle Bin.",
    removedFrom: (count: number, album: string) => `Removed ${items(count)} from ${album}`,
    pathCopied: "Copied the path",
    thumbnailsCleared: "The thumbnails are made again in the background.",
    albumDeleted: (name: string) => `Deleted the album “${name}”`,
    cancel: "Cancel",

    // Days, months and items
    /** Beside a day's or a month's heading. */
    groupCount: (count: number, selectedCount: number) =>
      selectedCount > 0 ? `${items(count)} · ${n(selectedCount)} selected` : items(count),
    /** Beside a day's heading, when it holds files that are no photo or video. */
    groupCountWithFiles: (itemCount: number, fileCount: number, selectedCount: number) => {
      const counted = itemCount > 0 ? `${items(itemCount)}, ${files(fileCount)}` : files(fileCount);
      return selectedCount > 0 ? `${counted} · ${n(selectedCount)} selected` : counted;
    },
    selectGroup: (count: number, day: string) => `Select all ${n(count)} of ${day}`,
    deselectGroup: (count: number, day: string) => `Deselect all ${n(count)} of ${day}`,
    parts: {
      items: "Photos and videos",
      documents: "Documents",
      audio: "Audio",
      archives: "Archives",
      other: "Other",
    },
    selectFile: (name: string) => `Select ${name}`,
    deselectFile: (name: string) => `Deselect ${name}`,
    fileMeta: (kind: string, size: string, time: string) => `${kind} · ${size} · ${time}`,
    selectDay: (count: number, day: string) =>
      one(count) ? `Select the item of ${day}` : `Select all ${n(count)} items of ${day}`,
    deselectDay: (count: number, day: string) =>
      one(count) ? `Deselect the item of ${day}` : `Deselect all ${n(count)} items of ${day}`,
    selectMonth: (count: number, month: string) =>
      one(count) ? `Select the item of ${month}` : `Select all ${n(count)} items of ${month}`,
    deselectMonth: (count: number, month: string) =>
      one(count) ? `Deselect the item of ${month}` : `Deselect all ${n(count)} items of ${month}`,
    itemLabel: (kind: ItemKind, day: string | null, time: string) =>
      day ? `${kind === "video" ? "Video" : "Photo"} of ${day}, ${time}` : `${kind === "video" ? "Video" : "Photo"}, ${time}`,
    selectItem: (kind: ItemKind, time: string) => `Select the ${thing(kind)} of ${time}`,
    deselectItem: (kind: ItemKind, time: string) => `Deselect the ${thing(kind)} of ${time}`,
    emptyLibraryTitle: "No photos or videos yet",
    emptyLibraryText: "Add a folder, and Shoebox shows the photos and videos in it and in all its subfolders.",
    emptyIndexingText: "The first photos and videos show up here as they are read.",
    nothingToShow: {
      all: "No photos or videos here",
      photos: "No photos here",
      videos: "No videos here",
      documents: "No documents here",
      audio: "No audio here",
      archives: "No archives here",
      other: "No other files here",
      everything: "Nothing here",
    } satisfies Record<ShowFilter, string>,
    years: "Years",

    // The viewer
    backToTimeline: "Back to the timeline",
    backToAlbum: (name: string) => `Back to ${name}`,
    backToFolder: (name: string) => `Back to ${name}`,
    positionOf: (position: number, count: number) => `${n(position)} of ${n(count)}`,
    previous: "Previous",
    next: "Next",
    details: "Details",
    hideDetails: "Hide the details",
    openInDefaultApp: "Open in the default app",
    play: "Play",
    pause: "Pause",
    mute: "Mute",
    unmute: "Unmute",
    fullScreen: "Full screen",
    exitFullScreen: "Exit full screen",
    position: "Position",
    cannotPlay: "This video cannot be played here.",

    // The video player
    back10: "Back 10 seconds",
    forward10: "Forward 10 seconds",
    showTimeLeft: "Show the time left",
    showTimePlayed: "Show the time played",
    speed: "Speed",
    speedNormal: "Normal",
    speedValue: (rate: number) => `${f.decimal(rate, 2)}×`,
    repeat: "Repeat",
    saveFrame: "Save this frame as a photo",
    frameSaved: (name: string) => `Saved as ${name}, beside the video`,
    volume: "Volume",
    keyboardShortcuts: "Keyboard shortcuts",
    keyNames: {
      space: "Space",
      shift: "Shift",
      esc: "Esc",
      enter: "Enter",
      tab: "Tab",
      ctrlEnter: "Ctrl Enter",
      backspace: "Backspace",
      delete: "Del",
      copyPath: "Ctrl+Shift+C",
    },
    keys: {
      playPause: "Play or pause",
      seekShort: "5 seconds back or forward",
      seekLong: "10 seconds back or forward",
      frame: "One frame back or forward, when paused",
      volume: "Volume",
      mute: "Mute or sound on",
      speed: "Slower or faster",
      repeat: "Repeat the video",
      previousNext: "The previous or next item",
      fullScreen: "Full screen",
      exitFullScreen: "Leave full screen",
      shortcuts: "Show these keys",
    },
    preparing: "Preparing for playback…",
    preparingWhat: (codec: string | null, format: string) =>
      codec
        ? `${codec} in ${format}: Shoebox converts it once with Windows’ own codecs and then plays it straight away. The file itself stays as it is.`
        : "Shoebox converts this video once with Windows’ own codecs and then plays it straight away. The file itself stays as it is.",
    preparingSilent: (sound: string) => `Windows can’t decode its ${sound} sound, so it plays without it.`,
    prepareFailed: "Shoebox couldn’t prepare this video for playback.",
    cannotPlayTitle: "Shoebox can’t play this video",
    windowsCannotPlay: "Windows can’t play this video yet",
    missingCodec: {
      hevc: "It’s HEVC (H.265), the format iPhones record in. Once Windows has Microsoft’s HEVC Video Extensions, Shoebox plays it here and shows its thumbnail.",
      av1: "It’s AV1. Once Windows has Microsoft’s AV1 Video Extension, Shoebox plays it here and shows its thumbnail.",
      vp9: "It’s VP9. Once Windows has Microsoft’s VP9 Video Extensions, Shoebox plays it here and shows its thumbnail.",
      mpeg2: "It’s MPEG-2. Once Windows has Microsoft’s MPEG-2 Video Extension, Shoebox plays it here and shows its thumbnail.",
      mediaFeaturePack:
        "This edition of Windows comes without its media features. Once its Media Feature Pack is added in Settings, under Optional features, Shoebox plays videos like this one here.",
    } satisfies Record<MissingCodec, string>,
    getCodec: {
      hevc: "Get them in the Microsoft Store",
      av1: "Get it in the Microsoft Store",
      vp9: "Get them in the Microsoft Store",
      mpeg2: "Get it in the Microsoft Store",
      mediaFeaturePack: "Open Settings",
    } satisfies Record<MissingCodec, string>,

    // The slideshow
    slideshow: "Slideshow",
    endSlideshow: "End the slideshow",
    timePerPhoto: "Time per photo",
    shuffle: "Shuffle",
    taken: "Taken",
    camera: "Camera",
    video: "Video",
    framesPerSecond: (rate: string) => `${rate} frames a second`,
    megabitsPerSecond: (value: string) => `${value} Mbit/s`,
    kilohertz: (value: string) => `${value} kHz`,
    sound: (line: string) => `Sound: ${line}`,
    noSound: "No sound",
    channels: (count: number) =>
      count === 1 ? "mono" : count === 2 ? "stereo" : count === 6 ? "5.1" : `${n(count)} channels`,
    playback: {
      direct: "Plays in Shoebox as it is",
      convert: "Converted for playback with Windows’ codecs",
      unsupported: "Shoebox can’t play it",
      missing: "Windows lacks its decoder",
    },
    file: "File",
    location: "Location",
    modified: "Modified",
    addedOn: "Added",
    takenSource: {
      exifOriginal: "From the photo’s EXIF date",
      exifDigitized: "From the photo’s EXIF digitized date",
      quickTimeCreationDate: "From the video’s QuickTime creation date",
      quickTimeMovieHeader: "From the video’s QuickTime header",
      fileName: "From the file name",
      fileModified: "From the file’s date modified",
      shoebox: "Kept by Shoebox",
    } satisfies Record<TakenSource, string>,
    rotateLeft: "Rotate left",
    rotateRight: "Rotate right",
    rotated: {
      done: (count: number) => (one(count) ? `Rotated ${n(count)} photo` : `Rotated ${n(count)} photos`),
      /** Of those rotated, after `done`: the ones whose files cannot take the rotation, and the ones not rotated. */
      keptCount: (count: number) => ` · ${n(count)} kept by Shoebox`,
      missingCount: (count: number) => ` · ${n(count)} not there now`,
      /** None rotated: their files are gone, or on a drive not connected. */
      missing: (count: number) =>
        one(count) ? "Not rotated: its file isn’t there now" : `Not rotated: the files of ${n(count)} photos aren’t there now`,
    },
    rotationKept: "Shoebox keeps the rotation for itself: the file can’t take it",
    changeTakenEllipsis: "Change the date taken…",
    takenChange: {
      title: "Change the date taken",
      summary: (count: number, when: string) => `${items(count)}, now ${when}`,
      shift: "Shift them all",
      set: "Give them one date",
      modes: "How the dates change",
      firstOne: (name: string) => `The first of them, ${name}`,
      now: (when: string) => `now ${when}`,
      reallyTaken: "was really taken on",
      at: "at",
      dateOfFirst: "Date the first was taken",
      timeOfFirst: "Time the first was taken",
      date: "Date",
      time: "Time",
      dateTaken: "Date taken",
      timeTaken: "Time taken",
      keepTimes: "Keep each one’s time of day, and so their order",
      moves: (count: number, span: string) =>
        one(count) ? `It moves ${span}.` : `Each of the ${n(count)} moves ${span}, and they stay as far apart as they were.`,
      nothingMoves: "That is when it is now: nothing moves.",
      later: (parts: string) => `${parts} later`,
      earlier: (parts: string) => `${parts} earlier`,
      days: (count: number) => (one(count) ? `${n(count)} day` : `${n(count)} days`),
      hours: (count: number) => (one(count) ? `${n(count)} hour` : `${n(count)} hours`),
      minutes: (count: number) => (one(count) ? `${n(count)} minute` : `${n(count)} minutes`),
      seconds: (count: number) => (one(count) ? `${n(count)} second` : `${n(count)} seconds`),
      item: "Item",
      nowColumn: "Now",
      thenColumn: "Then",
      moreShifted: (count: number) => `and ${n(count)} more, each moved the same`,
      moreSet: (count: number) => `and ${n(count)} more, all on the same day`,
      written: (count: number) =>
        one(count)
          ? "The new date is written into its file, a photo’s EXIF or a video’s creation date, and its date modified becomes today. Put back, in the details, undoes it."
          : `The new dates are written into the ${n(count)} files, the photos’ EXIF and the videos’ creation date, and their date modified becomes today. Put back, in the details, undoes it.`,
      /** Those whose date Shoebox keeps, named, or counted where they are many. */
      manyOfThem: (count: number) => `${n(count)} of them`,
      kept: {
        raw: (names: string, count: number) =>
          one(count)
            ? `${names} is a RAW file, which Shoebox doesn’t change: it keeps that date for itself.`
            : `${names} are RAW files, which Shoebox doesn’t change: it keeps their dates for itself.`,
        format: (names: string, count: number) =>
          one(count)
            ? `${names} has no date Shoebox can write: it keeps that date for itself.`
            : `${names} have no date Shoebox can write: it keeps their dates for itself.`,
        noDateField: (names: string, count: number) =>
          one(count)
            ? `${names} has no date field to write: Shoebox keeps that date for itself.`
            : `${names} have no date field to write: Shoebox keeps their dates for itself.`,
        readOnly: (names: string, count: number) =>
          one(count)
            ? `${names} is read-only: Shoebox keeps that date for itself.`
            : `${names} are read-only: Shoebox keeps their dates for itself.`,
        offline: (names: string, count: number) =>
          one(count)
            ? `${names} is online only, and Shoebox doesn’t download it: it keeps that date for itself.`
            : `${names} are online only, and Shoebox doesn’t download them: it keeps their dates for itself.`,
        failed: (names: string, count: number) =>
          one(count)
            ? `${names} couldn’t be written, as it was in use: Shoebox keeps that date for itself.`
            : `${names} couldn’t be written, as they were in use: Shoebox keeps their dates for itself.`,
      } satisfies Record<KeptReason, (names: string, count: number) => string>,
      confirm: (count: number) => (one(count) ? "Change the date" : `Change ${n(count)} dates`),
      moved: (count: number, day: string, written: number) =>
        `Moved ${items(count)} to ${day}` + (written > 0 ? ` · written into ${files(written)}` : ""),
      keptCount: (count: number) => ` · ${n(count)} kept by Shoebox`,
      undo: "Undo",
      putBack: "Put back",
      putBackDone: (count: number) => (one(count) ? "Put the date back" : `Put ${n(count)} dates back`),
      putBackFailed: (count: number) =>
        one(count) ? "The date couldn’t be put back into its file" : `${n(count)} dates couldn’t be put back into their files`,
      change: "Change",
      writtenBy: "written by Shoebox",
      before: (when: string) => `Before: ${when}`,
      writes: "Shoebox writes it into the file. Its date modified becomes today.",
      keptBecause: {
        raw: "Shoebox keeps it for itself: it doesn’t change RAW files.",
        format: "Shoebox keeps it for itself: the file has no date it can write.",
        noDateField: "Shoebox keeps it for itself: the file has no date field to write.",
        readOnly: "Shoebox keeps it for itself: the file is read-only.",
        offline: "Shoebox keeps it for itself: the file is online only.",
        failed: "Shoebox keeps it for itself: the file couldn’t be written.",
      } satisfies Record<KeptReason, string>,
      invalidDay: "That is no day",
      invalidTime: "That is no time",
    },
    calendar: {
      open: "Choose on a calendar",
      previousMonth: "Previous month",
      nextMonth: "Next month",
      previousYear: "Previous year",
      nextYear: "Next year",
      chooseMonth: "Choose a month",
      today: "Today",
      typeIt: (example: string) => `Or type it, as ${example}`,
    },
    aboveSeaLevel: (height: string) => `${height} above sea level`,
    belowSeaLevel: (depth: string) => `${depth} below sea level`,
    openInMap: "Open in a map",
    copyPath: "Copy path",
    add: "Add",
    compass: { north: "N", south: "S", east: "E", west: "W" },
    detailsFailed: "The details could not be read.",
    megapixels: (value: string) => `${value} MP`,

    // Albums
    albumCount: albums,
    albumsMatch: (count: number, query: string) =>
      one(count) ? `${n(count)} album matches “${query}”` : `${n(count)} albums match “${query}”`,
    allAlbums: "All",
    myAlbums: "My albums",
    fromFolders: "From folders",
    albumSort: { newest: "Newest first", oldest: "Oldest first", name: "Name" },
    showAllAlbums: (count: number) => `Show all ${n(count)}`,
    fromFoldersNote:
      "Found by themselves: one for each folder with photos or videos, named after it. Each changes with its folder.",
    moreFor: (name: string) => `More for ${name}`,
    rename: "Rename",
    deleteAlbum: "Delete album",
    hideAlbum: "Hide album",
    showAlbumAgain: "Show again",
    showHidden: (count: number) => (one(count) ? `Show ${n(count)} hidden album` : `Show ${n(count)} hidden albums`),
    hideHidden: "Hide the hidden albums",
    hidden: "Hidden",
    searchHelp: "Search finds albums by their name, their folder and their dates.",
    noOwnAlbumsTitle: "No albums of your own yet",
    noOwnAlbumsText: "Select photos and videos in the timeline, then choose Add to album.",
    folderAlbumsOff: "Albums from folders are switched off in Settings.",
    noFolderAlbums: "No folder with photos or videos yet.",
    albumMeta: (count: number, span: string | null) => (span ? `${items(count)} · ${span}` : items(count)),
    emptyAlbumTitle: "This album is empty",
    emptyAlbumText: "Select photos and videos in the timeline, then choose Add to album.",
    emptyFolderAlbumText: "The folder holds no photos or videos now.",
    albumName: "Name",
    create: "Create",
    renameAlbum: "Rename album",
    save: "Save",
    deleteAlbumQuestion: (name: string) => `Delete the album “${name}”?`,
    deleteAlbumDetail: "Its photos and videos stay where they are: only the album goes.",

    // Folders
    foldersTitle: "Folders",
    whereLabel: "Where",
    folderSummary: (folderCount: number, itemCount: number, fileCount: number) =>
      f.list(
        [
          folderCount > 0 ? folders(folderCount) : null,
          itemCount > 0 ? items(itemCount) : null,
          fileCount > 0 ? files(fileCount) : null,
        ].filter((part): part is string => part !== null),
      ) || "Empty",
    /** A timeline's count: `1,234 items`, `12 files`, `1,234 items and 12 files`. */
    itemsAndFiles: (itemCount: number, fileCount: number) =>
      fileCount === 0
        ? items(itemCount)
        : itemCount === 0
          ? files(fileCount)
          : f.list([items(itemCount), files(fileCount)]),
    /**
     * Under a subfolder's tile: what it holds itself, or with nothing of its own its folders, and the span of its
     * dates taken, `97 items · Feb 2026`, `3 folders · 2024 – 2026`.
     */
    folderTileMeta: (itemCount: number, fileCount: number, folderCount: number, span: string | null) => {
      const holds =
        itemCount + fileCount > 0
          ? f.list(
              [itemCount > 0 ? items(itemCount) : null, fileCount > 0 ? files(fileCount) : null].filter(
                (part): part is string => part !== null,
              ),
            )
          : folderCount > 0
            ? folders(folderCount)
            : "Empty";
      return span ? `${holds} · ${span}` : holds;
    },
    emptyFolder: "Nothing in this folder",
    noFoldersTitle: "No folders yet",
    noFoldersText: "Add a folder, and Shoebox shows it here with everything in it.",
    selectFolder: (name: string) => `Select ${name}`,
    deselectFolder: (name: string) => `Deselect ${name}`,
    expandFolder: (name: string) => `Show the folders in ${name}`,
    collapseFolder: (name: string) => `Hide the folders in ${name}`,
    /** The line between the tree and the folder shown, which a drag or the arrow keys move. */
    resizeFolders: "Resize the folders",
    openInFolders: "Open in Folders",
    newFolderInIt: "New folder in it",
    removeFromLibrary: "Remove from the library…",

    // Settings
    library: "Library",
    libraryNote: "The folders Shoebox shows, each with all its subfolders.",
    folderIndexing: (fraction: number | null) => (fraction === null ? "Indexing" : `Indexing · ${f.percent(fraction)}`),
    folderMissing: "Not found",
    readItAgain: "Read it again",
    libraryFolderMeta: (itemCount: number, fileCount: number, folderCount: number) =>
      `${fileCount === 0 ? items(itemCount) : itemCount === 0 ? files(fileCount) : f.list([items(itemCount), files(fileCount)])} in ${folders(folderCount)}`,
    removeFolderQuestion: (path: string) => `Remove ${path} from the library?`,
    removeFolderDetail: "Its files stay where they are; Shoebox no longer shows them.",
    filesStay: "Its files stay where they are.",
    phoneFoldersShown: "What a phone sends is shown too: its folders are under From phone.",
    remove: "Remove",
    addFolder: "Add a folder",
    noLibraryFolders: "No folders yet.",
    folderAlbumsSetting: "Albums from folders",
    folderAlbumsDetail: "Every folder with photos or videos is an album of its own, named after it.",
    watchFolders: "Watch the folders",
    watchFoldersDetail: "New, changed and deleted files and folders show up by themselves.",
    pauseOnBattery: "Pause on battery",
    pauseOnBatteryDetail: "Indexing waits until the PC is plugged in.",
    thumbnails: "Thumbnails",
    thumbnailsNote: "Made in the background, the newest first, and kept in one file.",
    forItems: (count: number) => `for ${items(count)}`,
    openTheFolder: "Open the folder",
    makeThemAgain: "Make them again",
    convertedVideos: "Converted videos",
    convertedVideosNote: (limit: string) =>
      `Videos the window can’t play as they are, Shoebox converts once with Windows’ own codecs and keeps here, up to ${limit}; the ones played longest ago make way. The files themselves stay as they are.`,
    forVideos: (count: number) => (one(count) ? `for ${n(count)} video` : `for ${n(count)} videos`),
    deleteThem: "Delete them",
    convertedDeleted: "The converted videos are deleted. They’re converted again when they’re played.",
    appearance: "Appearance",
    theme: "Theme",
    accent: "Accent",
    themes: {
      system: "Same as Windows",
      graphite: "Graphite",
      onyx: "Onyx",
      charcoal: "Charcoal",
      midnight: "Midnight",
      light: "Paper",
    },
    accents: { blue: "Blue", violet: "Violet", teal: "Teal", lime: "Lime", amber: "Amber", rose: "Rose" },
    language: "Language",
    languageNote: "The app’s words. Dates and numbers follow Windows’ regional format.",
    // Settings' tabs, and the cards that are new with them
    settingsTabs: {
      general: "General",
      library: "Library",
      clicks: "Clicks and selection",
      phone: "From phone",
      appearance: "Appearance",
      storage: "Storage",
    },
    readingTitle: "Reading the folders",
    readingNote: "How Shoebox follows what is in them.",
    arrivesTitle: "Where it arrives",
    receivingTitle: "Receiving",
    receivingNote: "When Shoebox listens for a phone, and what it asks first.",
    openFromPhonePage: "Open the page From phone",
    themeNote: "Photos and videos always open on black, whatever the theme.",
    accentNote: "Marks the primary action, what is selected, the page you are on and the focus.",
    // Settings › Clicks and selection
    clicksTitle: "Clicks and selection",
    clicksNote: "How a click, a press and a drag work on photos, files and folders, everywhere in Shoebox.",
    clickPresets: { explorer: "As in Explorer", phone: "As on a phone", own: "My own" },
    clickPresetDetails: {
      explorer: "One click selects, a double-click opens, Ctrl + click adds one more.",
      phone: "One click opens. Press and hold selects, and then a click adds one more.",
      own: "Each choice as you like it, for photos, files and folders apart.",
    },
    clickGroups: { clicking: "Clicking a tile", dragging: "Dragging", touch: "On a touchscreen" },
    clickRows: {
      photoClick: { label: "One click on a photo or a video", detail: "In the timeline, an album, the search and Folders" },
      fileClick: { label: "One click on another file", detail: "A PDF, a document, music, an archive" },
      folderClick: { label: "One click on a folder", detail: "A subfolder’s tile on the page Folders" },
      whileSelected: { label: "One click while something is selected", detail: "Once one is selected, the next click" },
      pressAndHold: { label: "Press and hold", detail: "The mouse button held down on a tile" },
      holdTime: { label: "How long to hold", detail: "Before a press counts as held" },
      rightClick: { label: "Right-click", detail: "On a tile" },
      circles: { label: "The circle on each tile", detail: "A click on it adds or takes away one" },
      emptyClickClears: { label: "A click where there is nothing", detail: "Clears the selection" },
      drag: { label: "Dragging onto a folder", detail: "A tile, or a folder of the tree" },
      fromExplorer: { label: "Dropped from Explorer", detail: "Files and folders from outside Shoebox, on any page" },
      toExplorer: { label: "Dragged to Explorer", detail: "Out of the window, onto a folder or the desktop" },
      dragKey: { label: "The key that changes it", detail: "Held while dragging, or as it leaves the window" },
      tap: { label: "A tap", detail: "With a finger or a pen" },
      touchHold: { label: "Touch and hold", detail: "A finger held on a tile" },
    },
    clickOptions: {
      selectIt: "Selects it",
      openIt: "Opens it",
      selectOnly: "Selects only it",
      addOrTakeAway: "Adds or takes away",
      stillOpens: "Still opens",
      openMenu: "Opens the menu",
      nothing: "Nothing",
      short: "Short",
      normal: "Normal",
      long: "Long",
      underPointer: "Under the pointer",
      always: "Always",
      never: "Never",
      moves: "Moves",
      copies: "Copies",
      askEachTime: "Asks each time",
      copyIn: "Copies it in",
      moveIn: "Moves it in",
      copyThere: "Copies it there",
      moveThere: "Moves it there",
      ctrlShift: "Ctrl copies · Shift moves",
      ctrl: "Ctrl",
      shift: "Shift",
      alt: "Alt",
    },
    clicksFixed:
      "Whatever is set, a double-click opens, Ctrl + click adds or takes away one, Shift + click selects all between, Enter opens what has the focus and Space selects it. How quick a double-click is, Windows sets.",
    // What is set, in a line: which kinds one click opens (`kinds`, listed, `count` of the three), what a press held
    // does, and what a click does once something is selected.
    clicksOpen: (kinds: string, count: number) =>
      count >= 3
        ? "One click opens"
        : count <= 0
          ? "One click selects, a double-click opens"
          : `One click opens ${kinds} and selects the rest`,
    clickKinds: { photos: "photos and videos", files: "other files", folders: "folders" },
    clicksHold: { select: "press and hold selects", menu: "press and hold opens the menu" },
    clicksThen: { add: "then a click adds", open: "a click still opens" },
    tryIt: "Try it",
    tryNames: { alps: "Alps.jpg", lake: "Lake.jpg", tickets: "Tickets.pdf", trips: "Trips" },
    tryWays: {
      click: "Click",
      doubleClick: "Double-click",
      ctrlClick: "Ctrl + click",
      shiftClick: "Shift + click",
      circle: "The circle",
      hold: "Press and hold",
      rightClick: "Right-click",
      tap: "A tap",
      touchHold: "Touch and hold",
      key: "The keyboard",
      nothing: "A click where there is nothing",
    },
    tryDid: {
      opensPhoto: (name: string) => `${name} opens in the viewer`,
      opensFile: (name: string) => `${name} opens in its own program`,
      opensFolder: (name: string) => `the folder ${name} opens`,
      selected: (name: string) => `selected ${name}`,
      selectedOnly: (name: string) => `selected only ${name}`,
      added: (name: string) => `added ${name}`,
      tookAway: (name: string) => `took away ${name}`,
      range: "selected all between",
      menu: "Shoebox’s menu opens",
      cleared: "nothing is selected now",
      kept: "the selection stays",
    },
    sameAsWindows: "Same as Windows",
    about: "About",
    version: (version: string) => `Shoebox ${version}`,
    openSourceLicenses: "Open source licenses",

    // First start
    welcome: "Welcome to Shoebox",
    welcomeIntro:
      "Choose the folders that hold your photos and videos. Shoebox looks through each of them with all its subfolders and shows the files where they are: none is moved, renamed or changed.",
    oneDriveNote: "Files kept only online are left out until they are on this PC.",
    files,
    inFolders: (count: number) => `in ${folders(count)}`,
    counting: "Counting…",
    chooseAnotherFolder: "Choose another folder…",
    makeFolderAlbums: "Make an album of each folder",
    makeFolderAlbumsDetail: "Every folder with photos or videos becomes an album, named after it.",
    watchTheseFolders: "Watch these folders",
    watchTheseFoldersDetail: "New photos, videos and folders show up by themselves.",
    start: "Start",
    startSummary: (folderCount: number, fileCount: number) => `${folders(folderCount)} · about ${files(fileCount)}`,
    chooseAtLeastOne: "Choose at least one folder.",
    dataNote: (directory: string) =>
      `Shoebox keeps its library and thumbnails in ${directory}. Indexing runs in the background: browse while it works.`,

    // From phone
    fromPhone: "From phone",
    receivingState: { on: "Receiving", off: "Off", failed: "Could not start" } satisfies Record<ReceiveState, string>,
    receive: "Receive",
    receiveSwitch: "Receive from the phone",
    scanCode: "Scan this code with the phone’s camera",
    scanCodeDetail: "It opens a page in the phone’s browser for sending photos, videos and any other file. Nothing to install.",
    qrCodeLabel: "Code that opens Shoebox’s page on the phone",
    sameNetwork: "The phone needs to be on this Wi-Fi too, or this PC on the phone’s hotspot.",
    sameWiredNetwork: "The phone needs to be on this PC’s network too, on its Wi-Fi.",
    networkKinds: { wifi: "Wi-Fi", ethernet: "Ethernet", other: "Network" } satisfies Record<NetworkKind, string>,
    publicNetwork: "Windows treats it as public",
    noNetwork: "This PC is on no network a phone can reach. Connect it to the phone’s hotspot or to a Wi-Fi.",
    cantConnect: "Phone can’t connect?",
    onlyThisNetwork: "Only phones on this network can send, and they see nothing on this PC.",
    passwordOnce: "The phone asks for the password once.",
    offTitle: "Send from your phone to this PC",
    offDetail:
      "Photos, videos and any other file, straight from the phone’s browser and over your own Wi-Fi. Nothing to install, nothing goes through the internet.",
    turnOnReceiving: "Turn on receiving",
    receivingOn: "Receiving on",
    showCode: "Show the code",
    hideCode: "Hide the code",
    helpTitle: "If the phone can’t connect",
    helpNetworkTitle: "One network for both",
    helpNetwork:
      "The phone on the same Wi-Fi as this PC, or this PC on the phone’s hotspot. A guest Wi-Fi keeps its devices apart: use the main one.",
    helpFirewallTitle: "Windows’ question",
    helpFirewall:
      "The first time on a network, Windows asks whether Shoebox may receive on it: choose Allow, for public networks too. A phone’s hotspot counts as one.",
    helpAddressTitle: "Type the address instead",
    helpAddress: "No camera, or the code won’t scan? Type this in the phone’s browser:",
    codeIsFor: "The code is for",
    networkKindDetails: {
      wifi: "Wi-Fi",
      ethernet: "Cable to the router",
      other: "Network",
    } satisfies Record<NetworkKind, string>,
    done: "Done",
    devices: { iPhone: "iPhone", iPad: "iPad", android: "Android phone", other: "A phone" } satisfies Record<DeviceKind, string>,
    phoneSending: (device: string, total: number) => `${device} is sending ${files(total)}`,
    sendingProgress: (done: number, total: number, bytes: string) => `${n(done)} of ${n(total)} · ${bytes}`,
    bytesOf: (done: string, total: string) => `${done} of ${total}`,
    timeLeft: (seconds: number) => {
      const minutes = Math.round(seconds / 60);
      return seconds < 60 ? "less than a minute left" : one(minutes) ? "about 1 minute left" : `about ${n(minutes)} minutes left`;
    },
    arrived: "Arrived",
    waiting: "Waiting",
    alreadyThere: "Already on this PC",
    moreToCome: (count: number) => `${files(count)} more to come`,
    sendingNoteFiles: (folder: string) =>
      `Files go to ${folder} and show up in Folders. The phone’s page has to stay open until it is done.`,
    sendingNotePhotos: "Photos and videos show up in the timeline as they arrive. The phone’s page has to stay open until it is done.",
    arrivals: "Arrivals",
    thisWeek: "this week",
    photoCount: (count: number) => (one(count) ? `${n(count)} photo` : `${n(count)} photos`),
    videoCount: (count: number) => (one(count) ? `${n(count)} video` : `${n(count)} videos`),
    fileCount: files,
    more: (count: number) => `+${n(count)}`,
    showInTimeline: "Show in the timeline",
    open: "Open",
    nothingArrived: "Nothing arrived this week. What the phone sends shows up here as it arrives.",
    arrivalsNote:
      "What arrived this week. A file deleted on this PC leaves this list too. Everything else stays in the timeline and in Folders.",
    receivedThisWeek: (count: number) => (count === 0 ? "Nothing received yet" : `${files(count)} received this week`),
    changeFolder: "Change…",
    receiveFailures: {
      portInUse: (port: number) =>
        `Another program, or a second Shoebox, uses port ${port}. Close it, then turn Receive on again.`,
      folder: "A folder for what arrives cannot be made or written to. Choose another one in Settings.",
      other: "Receiving could not start. Turn it on again.",
    },
    receiveFolders: "What a phone sends arrives in these two folders, both in the library: Folders shows them.",
    photosAndVideos: "Photos and videos",
    everythingElse: "Everything else",
    receiveAtStart: "Receive from the phone at start",
    receiveAtStartDetail: "Otherwise turn receiving on on the page From phone.",
    askPassword: "Ask for a password",
    askPasswordDetail: "The phone asks for it once, before it sends. Use it on a Wi-Fi you share with others.",
    password: "Password",
    newPassword: "New password",
    passwordSet: "A password is set. Type a new one to change it.",
    showPassword: "Show",
    hidePassword: "Hide",
    savePassword: "Save",
    passwordSaved: "Phones now give this password once.",
    passwordRemoved: "Phones now send without a password.",
    windowCard: "Window",
    windowNote: "When Shoebox runs, and what it does when you close its window.",
    stayInTray: "Stay in the notification area",
    stayInTrayDetail: "Closed, Shoebox goes on receiving and watching the folders. Quit it from its icon.",
    closeHintTitle: "Shoebox stays in the notification area",
    closeHintDetail:
      "It goes on receiving from your phone and watching your folders. Its icon and the Start menu bring the window back; Quit Shoebox, on its icon, ends it.",
    closeHintOk: "OK",
    startWithWindows: "Start with Windows",
    startWithWindowsDetail:
      "At sign-in, Shoebox starts in the notification area without its window and keeps the folders up to date. Windows lists it under Settings > Apps > Startup.",
    closeHintStartWithWindows: "Also start Shoebox with Windows",
    quitShoebox: "Quit Shoebox",

    // Files
    fileKinds: {
      photo: "Photo",
      video: "Video",
      pdf: "PDF",
      document: "Document",
      spreadsheet: "Spreadsheet",
      presentation: "Presentation",
      audio: "Audio",
      archive: "Archive",
      program: "Program",
      other: "File",
    } satisfies Record<FileKind, string>,
    /** What Windows calls a file by its extension, where that is better known than its kind. */
    fileTypes: {
      doc: "Word document",
      docx: "Word document",
      odt: "Document",
      txt: "Text",
      md: "Text",
      rtf: "Rich text",
      xls: "Excel workbook",
      xlsx: "Excel workbook",
      csv: "Table",
      ppt: "PowerPoint presentation",
      pptx: "PowerPoint presentation",
      zip: "ZIP archive",
      rar: "RAR archive",
      "7z": "7-Zip archive",
      vcf: "Contact card",
      ics: "Calendar event",
      gpx: "GPS track",
      kml: "Map",
      epub: "E-book",
      exe: "Program",
      msi: "Installer",
      apk: "Android app",
    } as Record<string, string>,
    otherFileType: (extension: string) => `${extension} file`,
    fileFacts: (kind: string, size: string) => `${kind} · ${size}`,
    addedWhen: (when: string, folder: string) => `Added ${when} · ${folder}`,

    // Search
    search: "Search",
    searchPlaceholder: "Search albums, photos, videos and files",
    searchKinds: { all: "All", albums: "Albums", photos: "Photos", videos: "Videos", files: "Files" },
    recentSearches: "Recent",
    goTo: "Go to",
    searchBy: "Search by",
    filters: "Filters",
    thisMonth: "This month",
    aYearAgo: "A year ago",
    periodCount: (period: string, count: number) => `${period} · ${items(count)}`,
    itemCount: items,
    searchByName: "A name or a folder",
    searchByDate: "A day, a month or a year",
    searchByCamera: "A camera",
    searchByKind: "A kind",
    kindWords: { photos: "photos", videos: "videos", files: "files", albums: "albums" },
    searchFooter: (itemCount: number, albumCount: number, fileCount: number) =>
      `Searches ${items(itemCount)}, ${albums(albumCount)} and ${files(fileCount)} on this PC. Nothing leaves it.`,
    keyChoose: "choose",
    keyOpen: "open",
    keyOpenInProgram: "open in its program",
    keyAddFilter: "add as a filter",
    keyRemoveFilter: "remove the last filter",
    anyPage: "Ctrl K, from any page",
    albumsSection: "Albums",
    itemsSection: "Photos and videos",
    filesSection: "Files",
    showAllResults: "Show all results",
    showAllCount: (count: number) => `Show all ${n(count)}`,
    nothingFound: (query: string) => `Nothing found for “${query}”`,
    nothingFoundDetail: "Try fewer words, another spelling, or a filter less.",
    onlyExtension: (extension: string) => `Only ${extension} files`,
    takenIn: (period: string) => `taken in ${period}`,
    removeFilter: (filter: string) => `Remove the filter ${filter}`,
    searchResults: "Search results",
    resultCount: (count: number) => (one(count) ? `${n(count)} result` : `${n(count)} results`),
    resultsNote:
      "Search looks at names, folders, dates, cameras and kinds, on this PC alone. A day’s circle selects the whole day, as in the timeline.",
    inAlbumsFound: "newest first",
    backToSearch: "Back",
  };
}

export type Dictionary = ReturnType<typeof makeEn>;
