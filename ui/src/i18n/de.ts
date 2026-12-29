// Die Wörter der Oberfläche auf Deutsch, getypt durch en.ts. Shoebox siezt, wie Windows.

import type { Dictionary } from "./en";
import type { Formatter } from "./format";
import type { ItemKind } from "../api/types";

/** Der Name einer Taste, die das Ziehen ändert. */
function keyName(which: string): string {
  return which === "alt" ? "Alt" : which === "shift" ? "Umschalt" : "Strg";
}

/** Was das Ziehen tut, als Verb. */
function dragVerb(mode: string): string {
  return mode === "copy" ? "kopieren" : mode === "ask" ? "fragen" : "verschieben";
}

function thing(kind: ItemKind): string {
  return kind === "video" ? "Video" : "Foto";
}

export function makeDe(f: Formatter): Dictionary {
  const n = f.number;
  const one = (count: number) => f.plural(count) === "one";
  const items = (count: number) => (one(count) ? `${n(count)} Element` : `${n(count)} Elemente`);
  const itemsDative = (count: number) => (one(count) ? `${n(count)} Element` : `${n(count)} Elementen`);
  const folders = (count: number) => `${n(count)} Ordner`;
  const foldersDative = (count: number) => (one(count) ? `${n(count)} Ordner` : `${n(count)} Ordnern`);
  const files = (count: number) => (one(count) ? `${n(count)} Datei` : `${n(count)} Dateien`);
  const albums = (count: number) => (one(count) ? `${n(count)} Album` : `${n(count)} Alben`);
  /** What a selection holds, in a sentence: `9 Elemente`, `2 Dateien und 1 Ordner`. */
  const what = (itemCount: number, fileCount: number, folderCount: number) =>
    f.list(
      [
        itemCount > 0 ? items(itemCount) : null,
        fileCount > 0 ? files(fileCount) : null,
        folderCount > 0 ? folders(folderCount) : null,
      ].filter((part): part is string => part !== null),
    );
  /** Items and files together: `1.234 Elemente und 12 Dateien`. */
  const itemsAndFiles = (itemCount: number, fileCount: number) =>
    fileCount === 0 ? items(itemCount) : itemCount === 0 ? files(fileCount) : f.list([items(itemCount), files(fileCount)]);

  return {
    loadFailed: "Shoebox konnte seine Bibliothek nicht öffnen.",
    tryAgain: "Erneut versuchen",
    errors: {
      notFound: "Es ist nicht mehr vorhanden.",
      invalid: "Das geht nicht.",
      exists: "Dort gibt es schon eine Datei oder einen Ordner dieses Namens.",
      database: "Die Bibliothek konnte nicht gelesen oder gespeichert werden.",
      io: "Eine Datei oder ein Ordner konnte nicht gelesen oder geschrieben werden.",
      decode: "Die Datei konnte nicht gelesen werden.",
      other: "Etwas ist schiefgegangen.",
    },

    searchShortcut: "Strg K",
    clearSearch: "Suche löschen",
    noAlbumMatches: (query) => `Kein Album passt zu „${query}“`,
    openAlbums: "Alben öffnen",
    timeline: "Zeitachse",
    albums: "Alben",
    foldersPage: "Ordner",
    collapse: "Einklappen",
    expand: "Ausklappen",
    collapseSidebar: "Seitenleiste einklappen",
    expandSidebar: "Seitenleiste ausklappen",
    collapseShortcut: "Strg B",
    recentAlbums: "Letzte Alben",
    newAlbum: "Neues Album",
    settings: "Einstellungen",
    folder: "Ordner",

    // Duplicates
    duplicatesPage: "Duplikate",
    duplicatesSummary: (groupCount, bytes) =>
      `${one(groupCount) ? `${n(groupCount)} Gruppe` : `${n(groupCount)} Gruppen`} · ${bytes} freizugeben`,
    stillComparing: (count) =>
      one(count) ? `Wird noch verglichen: ${n(count)} Datei oder Foto` : `Wird noch verglichen: ${n(count)} Dateien und Fotos`,
    lookAlike: "Fotos und Videos, die gleich aussehen",
    similarChoices: { off: "Aus", strict: "Streng", normal: "Normal", loose: "Großzügig" },
    similarDetail: {
      off: "Nur Dateien, die Byte für Byte gleich sind.",
      strict: "Dateien, die Byte für Byte gleich sind, und Fotos und Videos, die verkleinert oder neu gespeichert wurden, wie ein Messenger sie sendet.",
      normal: "Auch Kopien, die etwas zugeschnitten, heller oder dunkler gemacht oder bearbeitet wurden.",
      loose: "Auch Fotos, die kurz nacheinander vom Gleichen aufgenommen wurden: Sehen Sie sich jedes an, bevor es geht.",
    },
    duplicatesNote:
      "Shoebox vergleicht allein auf diesem PC: die Bytes von Dateien gleicher Größe und wie Fotos und Videos aussehen, mit einem Bildmodell, das es mitbringt. Nichts verlässt den PC.",
    identical: "Byte für Byte gleich",
    alike: "Sehen gleich aus",
    groupWhat: (count, bytes) => `${n(count)} Dateien · ${bytes}`,
    keep: "Behalten",
    toRecycleBin: "In den Papierkorb",
    suggested: "Vorgeschlagen",
    keepOrNot: (name, kept) =>
      kept ? `${name} behalten: Klicken, um es in den Papierkorb zu verschieben` : `${name} kommt in den Papierkorb: Klicken, um es zu behalten`,
    keepAll: "Alle behalten",
    keepAllDone: "Alle behalten: Sie werden nicht mehr zusammen gezeigt.",
    recycleSome: (count) => `${n(count)} in den Papierkorb verschieben`,
    resolveAll: "Alle auflösen…",
    resolveAllQuestion: (count) =>
      one(count) ? `${n(count)} Duplikat in den Papierkorb verschieben?` : `${n(count)} Duplikate in den Papierkorb verschieben?`,
    resolveAllDetail: (groupCount) =>
      `${one(groupCount) ? "In der Gruppe" : `In jeder der ${n(groupCount)} Gruppen`} bleibt, was mit „Behalten“ markiert ist, das vorgeschlagene, wenn Sie nichts gewählt haben; bleibt es allein, kommt es in die Alben, in denen die anderen waren. Was geht, lässt sich aus dem Papierkorb wiederherstellen.`,
    resolvedToast: (count, failed) =>
      failed > 0
        ? `${n(count)} in den Papierkorb verschoben; ${n(failed)} ließen sich nicht verschieben`
        : `${n(count)} in den Papierkorb verschoben`,
    pixels: (width, height) => `${n(width)} × ${n(height)}`,
    inAlbums: (count) => (one(count) ? `In ${n(count)} Album` : `In ${n(count)} Alben`),
    detailsCount: (count) =>
      count === 0 ? "Keine eigenen Angaben" : one(count) ? `${n(count)} eigene Angabe` : `${n(count)} eigene Angaben`,
    noDuplicates: "Keine Duplikate",
    noDuplicatesDetail: "Keine zwei Dateien sind Byte für Byte gleich, und keine Fotos oder Videos sehen gleich aus.",
    noDuplicatesYet: "Noch keine gefunden. Shoebox vergleicht im Hintergrund weiter.",
    showMoreGroups: (count) => `${n(count)} weitere zeigen`,

    upToDate: "Aktuell",
    indexing: "Indizierung",
    makingThumbnails: "Miniaturen werden erstellt",
    comparingDuplicates: "Duplikate werden gesucht",
    paused: "Angehalten",
    itemsOf: (done, total) => `${n(done)} von ${itemsDative(total)}`,
    lookingIn: (path) => `Wird durchsucht: ${path}`,
    readingFolder: (path) => `Wird gelesen: ${path}`,
    pausedByUser: "Angehalten, bis Sie fortsetzen",
    pausedOnBattery: "Wartet, bis der PC ans Stromnetz angeschlossen ist",
    watching: "Achtet auf neue Dateien",
    pauseIndexing: "Indizierung anhalten",
    resumeIndexing: "Indizierung fortsetzen",
    libraryFiles: (fileCount, folderCount) => `${files(fileCount)} in ${foldersDative(folderCount)}`,
    indexed: "Indiziert",
    thumbnailsLine: "Miniaturen",
    filesOf: (done, total) => `${n(done)} von ${files(total)}`,
    countOf: (done, total) => `${n(done)} von ${n(total)}`,
    filesIndexed: (done, total) => `${n(done)} von ${files(total)} indiziert`,
    thumbnailsMade: (done, total) =>
      one(total) ? `${n(done)} von ${n(total)} Miniatur` : `${n(done)} von ${n(total)} Miniaturen`,

    items,
    show: "Anzeigen",
    shows: {
      all: "Fotos und Videos",
      photos: "Fotos",
      videos: "Videos",
      documents: "Dokumente",
      audio: "Audio",
      archives: "Archive",
      other: "Andere",
      everything: "Alles",
    },
    showLabel: (shown) => `Anzeigen: ${shown}`,
    showNote: "Alles, nach „Hinzugefügt am“ sortiert, ist das, was zuletzt kam.",
    sortBy: "Sortieren nach",
    sortFields: {
      taken: "Aufnahmedatum",
      modified: "Änderungsdatum",
      added: "Hinzugefügt am",
      name: "Name",
      size: "Dateigröße",
    },
    sortDetails: {
      taken: "Aus den eigenen Daten des Fotos oder Videos",
      modified: "Wann die Datei zuletzt geändert wurde",
      added: "Wann Shoebox sie zuerst gefunden hat",
      name: "Der Dateiname",
      size: "Wie groß die Datei ist",
    },
    order: "Reihenfolge",
    orders: {
      newest: "Neueste zuerst",
      oldest: "Älteste zuerst",
      az: "A bis Z",
      za: "Z bis A",
      largest: "Größte zuerst",
      smallest: "Kleinste zuerst",
    },
    groupBy: "Gruppieren nach",
    groupings: { day: "Tag", month: "Monat" },
    sortNote:
      "Die Daten gliedern die Zeitachse in Tage oder Monate; eine Datei, die kein Foto oder Video ist, zählt mit ihrem Änderungsdatum. Name und Größe zeigen ein einziges Raster.",
    sortLabel: (field, order) => `Sortierung: ${field}, ${order}`,
    thumbnailSize: "Miniaturgröße",

    clearSelection: "Auswahl aufheben",
    selected: (count) => `${n(count)} ausgewählt`,
    fromDay: (day) => `vom ${day}`,
    fromMonth: (month) => `vom ${month}`,
    fromDays: (count) => (one(count) ? `aus ${n(count)} Tag` : `aus ${n(count)} Tagen`),
    addToAlbum: "Zum Album hinzufügen",
    copyTo: "Kopieren nach…",
    moveTo: "Verschieben nach…",
    showInExplorer: "Im Explorer anzeigen",
    moveToRecycleBin: "In den Papierkorb verschieben",
    removeFromAlbum: "Aus dem Album entfernen",
    showInFolders: "Unter Ordner zeigen",
    showWhereInFolders: (where) => `Unter Ordner zeigen: ${where}`,
    renameEllipsis: "Umbenennen…",
    moreActions: "Mehr",
    pathsCopied: (count) => (one(count) ? "Pfad kopiert" : `${n(count)} Pfade kopiert`),
    pathsNotCopied: "Der Pfad konnte nicht kopiert werden",
    slideshowFromHere: "Diashow ab hier",
    slideshowOfThese: "Diashow mit diesen",

    copyWhatTo: (itemCount, fileCount, folderCount) => `${what(itemCount, fileCount, folderCount)} kopieren nach`,
    moveWhatTo: (itemCount, fileCount, folderCount) => `${what(itemCount, fileCount, folderCount)} verschieben nach`,
    copyHere: "Hierher kopieren",
    moveHere: "Hierher verschieben",
    anotherFolder: "Anderer Ordner…",
    destinationNote: "Ein Name, den es dort schon gibt, bekommt eine Nummer: Nichts wird ersetzt.",
    renameTitle: "Umbenennen",
    newName: "Neuer Name",
    invalidName:
      "Ein Name darf nicht leer sein, kein \\ / : * ? \" < > | enthalten und nicht auf einen Punkt oder ein Leerzeichen enden.",
    renamedTo: (name) => `Umbenannt in ${name}`,
    renameNote: "Die Endung bleibt, und ein Name, den eine andere Datei dort hat, ist vergeben.",
    renameFolderNote: "Ein Name, den ein anderer Ordner dort hat, ist vergeben.",
    newFolder: "Neuer Ordner",
    newFolderIn: (folder) => `Neuer Ordner in „${folder}“`,
    folderName: "Name",
    folderMade: (name) => `Ordner „${name}“ erstellt`,

    addItemsTo: (count) => `${items(count)} hinzufügen zu`,
    findOrName: "Album suchen oder anlegen",
    newAlbumNamed: (name) => `Neues Album „${name}“`,
    madeWith: (count) => (one(count) ? "Mit diesem Element" : `Mit diesen ${n(count)} Elementen`),
    noneOfYours: (query) => `Keines Ihrer Alben passt zu „${query}“`,
    untitledAlbum: "Unbenanntes Album",
    noAlbumsYet: "Sie haben noch keine eigenen Alben.",
    folderHint: "Alben aus Ordnern folgen ihrem Ordner: Mit „Kopieren nach…“ und „Verschieben nach…“ kommen Elemente hinein.",

    added: (count, album) => `${items(count)} zu „${album}“ hinzugefügt`,
    openAlbum: "Album öffnen",
    dismiss: "Ausblenden",
    copied: (count, destination) => `${items(count)} nach ${destination} kopiert`,
    copyFailed: (count) =>
      one(count) ? `${n(count)} konnte nicht kopiert werden` : `${n(count)} konnten nicht kopiert werden`,
    moved: (count, destination) => `${items(count)} nach ${destination} verschoben`,
    moveFailed: (count) =>
      one(count) ? `${n(count)} konnte nicht verschoben werden` : `${n(count)} konnten nicht verschoben werden`,
    movedAlreadyThere: (count) => (one(count) ? `${n(count)} war schon dort` : `${n(count)} waren schon dort`),
    alreadyIn: (destination) => `Schon in ${destination}`,
    movedOutside: (count) =>
      one(count)
        ? "Der Ordner gehört nicht zur Bibliothek, darum zeigt Shoebox es nicht mehr."
        : "Der Ordner gehört nicht zur Bibliothek, darum zeigt Shoebox sie nicht mehr.",
    copiedWhat: (destination, itemCount, fileCount, folderCount) =>
      `${what(itemCount, fileCount, folderCount)} nach ${destination} kopiert`,
    movedWhat: (destination, itemCount, fileCount, folderCount) =>
      `${what(itemCount, fileCount, folderCount)} nach ${destination} verschoben`,
    recycledWhat: (itemCount, fileCount, folderCount) =>
      `${what(itemCount, fileCount, folderCount)} in den Papierkorb verschoben`,
    copiedOf: (done, total, destination) => `${n(done)} von ${n(total)} nach ${destination} kopiert`,
    movedOf: (done, total, destination) => `${n(done)} von ${n(total)} nach ${destination} verschoben`,
    recycledOf: (done, total) => `${n(done)} von ${n(total)} in den Papierkorb verschoben`,
    copyStopped: (done, total, destination) =>
      done === 0 ? "Gestoppt: Nichts wurde kopiert" : `Gestoppt: ${n(done)} von ${n(total)} nach ${destination} kopiert`,
    moveStopped: (done, total, destination) =>
      done === 0
        ? "Gestoppt: Alles ist, wo es war"
        : `Gestoppt: ${n(done)} von ${n(total)} nach ${destination} verschoben, der Rest ist, wo er war`,
    moveStoppedWhole: (count) =>
      one(count) ? "Gestoppt: Der Ordner ist vollständig, wo er war" : "Gestoppt: Die Ordner sind vollständig, wo sie waren",
    droppedIn: (destination) => `Was Sie abgelegt haben, wurde nach ${destination} kopiert`,
    droppedMovedIn: (destination) => `Was Sie abgelegt haben, wurde nach ${destination} verschoben`,
    transferWhat: (itemCount, fileCount, folderCount) =>
      itemCount + fileCount + folderCount === 0 ? "nichts" : what(itemCount, fileCount, folderCount),
    transferCopying: (things, where) => `${things} wird nach ${where} kopiert`,
    transferMoving: (things, where) => `${things} wird nach ${where} verschoben`,
    transferCopyingDropped: (where) => `Was Sie abgelegt haben, wird nach ${where} kopiert`,
    transferMovingDropped: (where) => `Was Sie abgelegt haben, wird nach ${where} verschoben`,
    transferBytes: (done, total) => `${done} von ${total}`,
    transferPreparing: "Wird vorbereitet…",
    transferAnotherDrive: (name) =>
      `Anderes Laufwerk: Erst wird alles kopiert, und erst dann verlässt ${name} seinen Platz.`,
    transferStop: "Stoppen",
    transferStopping: "Wird gestoppt…",
    transferOnTheWay: (percent) => `Unterwegs · ${percent}`,
    dragMoveTo: (name) => `Nach ${name} verschieben`,
    dragCopyTo: (name) => `Nach ${name} kopieren`,
    dragAskTo: (name) => `Nach ${name} verschieben oder kopieren`,
    dragHint: (mode, key, held) => {
      if (held) {
        return `Ohne ${keyName(held)}: ${dragVerb(mode)}`;
      }
      if (key === "ctrlShift") {
        return mode === "move"
          ? "Strg: stattdessen kopieren"
          : mode === "copy"
            ? "Umschalt: stattdessen verschieben"
            : "Strg: kopieren · Umschalt: verschieben";
      }
      return mode === "ask" ? null : `${keyName(key)}: stattdessen ${mode === "move" ? "kopieren" : "verschieben"}`;
    },
    dragOut: (act) =>
      act === "move" ? "Aus dem Fenster: in den Explorer verschieben" : "Aus dem Fenster: in den Explorer kopieren",
    dragOpensFolders: "Hier halten, um Ordner zu öffnen",
    dropChooseFolder: (mode) =>
      mode === "copy"
        ? "Ablegen, dann den Ordner wählen, in den es kopiert wird"
        : mode === "move"
          ? "Ablegen, dann den Ordner wählen, in den es verschoben wird"
          : "Ablegen, dann einen Ordner wählen",
    dropWhichFolder: "In welchen Ordner?",
    dragIntoItself: "Ein Ordner kann nicht in sich selbst",
    dragAlreadyHere: "Schon hier",
    dragOntoFolder: "Auf einen Ordner im Baum oder die Kachel eines Ordners",
    dropOntoFolder: (mode) =>
      mode === "copy"
        ? "Auf einen Ordner, um es dorthin zu kopieren"
        : mode === "move"
          ? "Auf einen Ordner, um es dorthin zu verschieben"
          : "Auf einen Ordner: Shoebox fragt, was geschehen soll",
    dragAskTitle: (things, where) => `${things} nach ${where}`,
    dropAskTitle: (where) => `Was Sie abgelegt haben, nach ${where}`,
    recycleWhatQuestion: (itemCount, fileCount, folderCount) =>
      itemCount + fileCount + folderCount === 1
        ? itemCount === 1
          ? "Dieses Element in den Papierkorb verschieben?"
          : fileCount === 1
            ? "Diese Datei in den Papierkorb verschieben?"
            : "Diesen Ordner in den Papierkorb verschieben?"
        : `${what(itemCount, fileCount, folderCount)} in den Papierkorb verschieben?`,
    recycleWhatDetail: (count, withFolders) =>
      withFolders
        ? "Ein Ordner geht mit allem, was darin ist. Aus dem Papierkorb lässt sich alles wiederherstellen."
        : one(count)
          ? "Sie können es aus dem Papierkorb wiederherstellen."
          : "Sie können sie aus dem Papierkorb wiederherstellen.",
    removedFrom: (count, album) => `${items(count)} aus „${album}“ entfernt`,
    pathCopied: "Pfad kopiert",
    thumbnailsCleared: "Die Miniaturen werden im Hintergrund neu erstellt.",
    albumDeleted: (name) => `Album „${name}“ gelöscht`,
    cancel: "Abbrechen",

    groupCount: (count, selectedCount) =>
      selectedCount > 0 ? `${items(count)} · ${n(selectedCount)} ausgewählt` : items(count),
    groupCountWithFiles: (itemCount, fileCount, selectedCount) => {
      const counted = itemCount > 0 ? `${items(itemCount)}, ${files(fileCount)}` : files(fileCount);
      return selectedCount > 0 ? `${counted} · ${n(selectedCount)} ausgewählt` : counted;
    },
    selectGroup: (count, day) => `Alle ${n(count)} vom ${day} auswählen`,
    deselectGroup: (count, day) => `Alle ${n(count)} vom ${day} abwählen`,
    parts: {
      items: "Fotos und Videos",
      documents: "Dokumente",
      audio: "Audio",
      archives: "Archive",
      other: "Andere",
    },
    selectFile: (name) => `${name} auswählen`,
    deselectFile: (name) => `${name} abwählen`,
    fileMeta: (kind, size, time) => `${kind} · ${size} · ${time} Uhr`,
    selectDay: (count, day) =>
      one(count) ? `Das Element vom ${day} auswählen` : `Alle ${n(count)} Elemente vom ${day} auswählen`,
    deselectDay: (count, day) =>
      one(count) ? `Das Element vom ${day} abwählen` : `Alle ${n(count)} Elemente vom ${day} abwählen`,
    selectMonth: (count, month) =>
      one(count) ? `Das Element vom ${month} auswählen` : `Alle ${n(count)} Elemente vom ${month} auswählen`,
    deselectMonth: (count, month) =>
      one(count) ? `Das Element vom ${month} abwählen` : `Alle ${n(count)} Elemente vom ${month} abwählen`,
    itemLabel: (kind, day, time) => (day ? `${thing(kind)} vom ${day}, ${time} Uhr` : `${thing(kind)}, ${time} Uhr`),
    selectItem: (kind, time) => `${thing(kind)} von ${time} Uhr auswählen`,
    deselectItem: (kind, time) => `${thing(kind)} von ${time} Uhr abwählen`,
    emptyLibraryTitle: "Noch keine Fotos oder Videos",
    emptyLibraryText:
      "Fügen Sie einen Ordner hinzu, und Shoebox zeigt die Fotos und Videos darin und in allen seinen Unterordnern.",
    emptyIndexingText: "Die ersten Fotos und Videos erscheinen hier, sobald sie gelesen sind.",
    nothingToShow: {
      all: "Hier sind keine Fotos oder Videos",
      photos: "Hier sind keine Fotos",
      videos: "Hier sind keine Videos",
      documents: "Hier sind keine Dokumente",
      audio: "Hier ist kein Audio",
      archives: "Hier sind keine Archive",
      other: "Hier sind keine anderen Dateien",
      everything: "Hier ist nichts",
    },
    years: "Jahre",

    backToTimeline: "Zurück zur Zeitachse",
    backToAlbum: (name) => `Zurück zu „${name}“`,
    backToFolder: (name) => `Zurück zu „${name}“`,
    positionOf: (position, count) => `${n(position)} von ${n(count)}`,
    previous: "Vorheriges",
    next: "Nächstes",
    details: "Details",
    hideDetails: "Details ausblenden",
    openInDefaultApp: "In der Standard-App öffnen",
    play: "Wiedergabe",
    pause: "Pause",
    mute: "Ton aus",
    unmute: "Ton an",
    fullScreen: "Vollbild",
    exitFullScreen: "Vollbild beenden",
    position: "Position",
    cannotPlay: "Dieses Video kann hier nicht abgespielt werden.",

    back10: "10 Sekunden zurück",
    forward10: "10 Sekunden vor",
    showTimeLeft: "Restzeit anzeigen",
    showTimePlayed: "Abgespielte Zeit anzeigen",
    speed: "Geschwindigkeit",
    speedNormal: "Normal",
    speedValue: (rate) => `${f.decimal(rate, 2)}×`,
    repeat: "Wiederholen",
    saveFrame: "Dieses Bild als Foto speichern",
    frameSaved: (name) => `Als ${name} neben dem Video gespeichert`,
    volume: "Lautstärke",
    keyboardShortcuts: "Tastenkombinationen",
    keyNames: {
      space: "Leertaste",
      shift: "Umschalt",
      esc: "Esc",
      enter: "Eingabe",
      tab: "Tab",
      ctrlEnter: "Strg Eingabe",
      backspace: "Rücktaste",
      delete: "Entf",
      copyPath: "Strg+Umschalt+C",
    },
    keys: {
      playPause: "Wiedergabe oder Pause",
      seekShort: "5 Sekunden zurück oder vor",
      seekLong: "10 Sekunden zurück oder vor",
      frame: "Ein Bild zurück oder vor, angehalten",
      volume: "Lautstärke",
      mute: "Ton aus oder an",
      speed: "Langsamer oder schneller",
      repeat: "Video wiederholen",
      previousNext: "Vorheriges oder nächstes Element",
      fullScreen: "Vollbild",
      exitFullScreen: "Vollbild beenden",
      shortcuts: "Diese Tasten anzeigen",
    },
    preparing: "Wird zum Abspielen vorbereitet …",
    preparingWhat: (codec, format) =>
      codec
        ? `${codec} in ${format}: Shoebox wandelt es einmal mit den Videocodecs von Windows um und spielt es danach sofort ab. Die Datei selbst bleibt unverändert.`
        : "Shoebox wandelt dieses Video einmal mit den Videocodecs von Windows um und spielt es danach sofort ab. Die Datei selbst bleibt unverändert.",
    preparingSilent: (sound) => `Windows kann den Ton (${sound}) nicht decodieren; das Video läuft ohne Ton.`,
    prepareFailed: "Shoebox konnte dieses Video nicht zum Abspielen vorbereiten.",
    cannotPlayTitle: "Shoebox kann dieses Video nicht abspielen",
    windowsCannotPlay: "Windows kann dieses Video noch nicht abspielen",
    missingCodec: {
      hevc: "Es ist HEVC (H.265), das Format, in dem iPhones aufnehmen. Sobald Windows die HEVC-Videoerweiterungen von Microsoft hat, spielt Shoebox es hier ab und zeigt seine Miniatur.",
      av1: "Es ist AV1. Sobald Windows die AV1-Videoerweiterung von Microsoft hat, spielt Shoebox es hier ab und zeigt seine Miniatur.",
      vp9: "Es ist VP9. Sobald Windows die VP9-Videoerweiterungen von Microsoft hat, spielt Shoebox es hier ab und zeigt seine Miniatur.",
      mpeg2: "Es ist MPEG-2. Sobald Windows die MPEG-2-Videoerweiterung von Microsoft hat, spielt Shoebox es hier ab und zeigt seine Miniatur.",
      mediaFeaturePack:
        "Diese Windows-Edition kommt ohne ihre Medienfunktionen. Sobald das Media Feature Pack in den Einstellungen unter „Optionale Features“ hinzugefügt ist, spielt Shoebox Videos wie dieses hier ab.",
    },
    getCodec: {
      hevc: "Im Microsoft Store holen",
      av1: "Im Microsoft Store holen",
      vp9: "Im Microsoft Store holen",
      mpeg2: "Im Microsoft Store holen",
      mediaFeaturePack: "Einstellungen öffnen",
    },

    // Die Diashow
    slideshow: "Diashow",
    endSlideshow: "Diashow beenden",
    timePerPhoto: "Zeit pro Foto",
    shuffle: "Zufällige Reihenfolge",
    taken: "Aufnahme",
    camera: "Kamera",
    video: "Video",
    framesPerSecond: (rate) => `${rate} Bilder pro Sekunde`,
    megabitsPerSecond: (value) => `${value} Mbit/s`,
    kilohertz: (value) => `${value} kHz`,
    sound: (line) => `Ton: ${line}`,
    noSound: "Ohne Ton",
    channels: (count) => (count === 1 ? "Mono" : count === 2 ? "Stereo" : count === 6 ? "5.1" : `${n(count)} Kanäle`),
    playback: {
      direct: "Läuft in Shoebox, wie es ist",
      convert: "Zum Abspielen mit den Codecs von Windows umgewandelt",
      unsupported: "Shoebox kann es nicht abspielen",
      missing: "Windows fehlt der Decoder",
    },
    file: "Datei",
    location: "Ort",
    modified: "Geändert",
    addedOn: "Hinzugefügt",
    takenSource: {
      exifOriginal: "Aus dem EXIF-Datum des Fotos",
      exifDigitized: "Aus dem EXIF-Digitalisierungsdatum des Fotos",
      quickTimeCreationDate: "Aus dem QuickTime-Erstellungsdatum des Videos",
      quickTimeMovieHeader: "Aus dem QuickTime-Header des Videos",
      fileName: "Aus dem Dateinamen",
      fileModified: "Aus dem Änderungsdatum der Datei",
      shoebox: "Von Shoebox behalten",
    },
    rotateLeft: "Nach links drehen",
    rotateRight: "Nach rechts drehen",
    rotated: {
      done: (count) => (one(count) ? `${n(count)} Foto gedreht` : `${n(count)} Fotos gedreht`),
      keptCount: (count) => ` · ${n(count)} von Shoebox behalten`,
      missingCount: (count) => ` · ${n(count)} gerade nicht vorhanden`,
      missing: (count) =>
        one(count)
          ? "Nicht gedreht: Die Datei ist gerade nicht vorhanden"
          : `Nicht gedreht: Die Dateien von ${n(count)} Fotos sind gerade nicht vorhanden`,
    },
    rotationKept: "Shoebox behält die Drehung selbst: Die Datei kann sie nicht aufnehmen",
    changeTakenEllipsis: "Aufnahmedatum ändern…",
    takenChange: {
      title: "Aufnahmedatum ändern",
      summary: (count, when) => `${items(count)}, jetzt ${when}`,
      shift: "Alle verschieben",
      set: "Ein Datum für alle",
      modes: "Wie sich die Daten ändern",
      firstOne: (name) => `Das erste davon, ${name}`,
      now: (when) => `jetzt ${when}`,
      reallyTaken: "wurde tatsächlich aufgenommen am",
      at: "um",
      dateOfFirst: "Aufnahmedatum des ersten",
      timeOfFirst: "Aufnahmezeit des ersten",
      date: "Datum",
      time: "Uhrzeit",
      dateTaken: "Aufnahmedatum",
      timeTaken: "Aufnahmezeit",
      keepTimes: "Uhrzeit jedes Elements und damit die Reihenfolge beibehalten",
      moves: (count, span) =>
        one(count)
          ? `Es rückt ${span}.`
          : `Jedes der ${n(count)} Elemente rückt ${span}, und sie bleiben so weit auseinander wie bisher.`,
      nothingMoves: "Das ist das jetzige Datum: Nichts verschiebt sich.",
      later: (parts) => `${parts} später`,
      earlier: (parts) => `${parts} früher`,
      days: (count) => (one(count) ? `${n(count)} Tag` : `${n(count)} Tage`),
      hours: (count) => (one(count) ? `${n(count)} Stunde` : `${n(count)} Stunden`),
      minutes: (count) => (one(count) ? `${n(count)} Minute` : `${n(count)} Minuten`),
      seconds: (count) => (one(count) ? `${n(count)} Sekunde` : `${n(count)} Sekunden`),
      item: "Element",
      nowColumn: "Jetzt",
      thenColumn: "Danach",
      moreShifted: (count) => `und ${n(count)} weitere, jedes gleich verschoben`,
      moreSet: (count) => `und ${n(count)} weitere, alle am selben Tag`,
      written: (count) =>
        one(count)
          ? "Das neue Datum wird in die Datei geschrieben, beim Foto ins EXIF, beim Video ins Erstellungsdatum, und ihr Änderungsdatum wird heute. „Zurücksetzen“ in den Details macht es rückgängig."
          : `Die neuen Daten werden in die ${n(count)} Dateien geschrieben, bei Fotos ins EXIF, bei Videos ins Erstellungsdatum, und ihr Änderungsdatum wird heute. „Zurücksetzen“ in den Details macht es rückgängig.`,
      manyOfThem: (count) => `${n(count)} davon`,
      kept: {
        raw: (names, count) =>
          one(count)
            ? `${names} ist eine RAW-Datei, die Shoebox nicht ändert: Es behält das Datum selbst.`
            : `${names} sind RAW-Dateien, die Shoebox nicht ändert: Es behält die Daten selbst.`,
        format: (names, count) =>
          one(count)
            ? `${names} hat kein Datum, das Shoebox schreiben kann: Es behält das Datum selbst.`
            : `${names} haben kein Datum, das Shoebox schreiben kann: Es behält die Daten selbst.`,
        noDateField: (names, count) =>
          one(count)
            ? `${names} hat kein Datumsfeld zum Schreiben: Shoebox behält das Datum selbst.`
            : `${names} haben kein Datumsfeld zum Schreiben: Shoebox behält die Daten selbst.`,
        readOnly: (names, count) =>
          one(count)
            ? `${names} ist schreibgeschützt: Shoebox behält das Datum selbst.`
            : `${names} sind schreibgeschützt: Shoebox behält die Daten selbst.`,
        offline: (names, count) =>
          one(count)
            ? `${names} ist nur online verfügbar, und Shoebox lädt es nicht herunter: Es behält das Datum selbst.`
            : `${names} sind nur online verfügbar, und Shoebox lädt sie nicht herunter: Es behält die Daten selbst.`,
        failed: (names, count) =>
          one(count)
            ? `${names} konnte nicht geschrieben werden, da es verwendet wurde: Shoebox behält das Datum selbst.`
            : `${names} konnten nicht geschrieben werden, da sie verwendet wurden: Shoebox behält die Daten selbst.`,
      },
      confirm: (count) => (one(count) ? "Datum ändern" : `${n(count)} Daten ändern`),
      moved: (count, day, written) =>
        `${items(count)} auf ${day} verschoben` + (written > 0 ? ` · in ${files(written)} geschrieben` : ""),
      keptCount: (count) => ` · ${n(count)} von Shoebox behalten`,
      undo: "Rückgängig",
      putBack: "Zurücksetzen",
      putBackDone: (count) => (one(count) ? "Datum zurückgesetzt" : `${n(count)} Daten zurückgesetzt`),
      putBackFailed: (count) =>
        one(count)
          ? "Das Datum konnte nicht in die Datei zurückgeschrieben werden"
          : `${n(count)} Daten konnten nicht in ihre Dateien zurückgeschrieben werden`,
      change: "Ändern",
      writtenBy: "von Shoebox geschrieben",
      before: (when) => `Vorher: ${when}`,
      writes: "Shoebox schreibt es in die Datei. Ihr Änderungsdatum wird heute.",
      keptBecause: {
        raw: "Shoebox behält es selbst: RAW-Dateien ändert es nicht.",
        format: "Shoebox behält es selbst: Die Datei hat kein Datum, das es schreiben kann.",
        noDateField: "Shoebox behält es selbst: Die Datei hat kein Datumsfeld zum Schreiben.",
        readOnly: "Shoebox behält es selbst: Die Datei ist schreibgeschützt.",
        offline: "Shoebox behält es selbst: Die Datei ist nur online verfügbar.",
        failed: "Shoebox behält es selbst: Die Datei konnte nicht geschrieben werden.",
      },
      invalidDay: "Das ist kein Tag",
      invalidTime: "Das ist keine Uhrzeit",
    },
    calendar: {
      open: "Im Kalender auswählen",
      previousMonth: "Vorheriger Monat",
      nextMonth: "Nächster Monat",
      previousYear: "Vorheriges Jahr",
      nextYear: "Nächstes Jahr",
      chooseMonth: "Monat auswählen",
      today: "Heute",
      typeIt: (example) => `Oder eintippen, etwa ${example}`,
    },
    aboveSeaLevel: (height) => `${height} über dem Meer`,
    belowSeaLevel: (depth) => `${depth} unter dem Meer`,
    openInMap: "In einer Karte öffnen",
    copyPath: "Pfad kopieren",
    add: "Hinzufügen",
    compass: { north: "N", south: "S", east: "O", west: "W" },
    detailsFailed: "Die Details konnten nicht gelesen werden.",
    megapixels: (value) => `${value} MP`,

    albumCount: albums,
    albumsMatch: (count, query) =>
      one(count) ? `${n(count)} Album passt zu „${query}“` : `${n(count)} Alben passen zu „${query}“`,
    allAlbums: "Alle",
    myAlbums: "Meine Alben",
    fromFolders: "Aus Ordnern",
    albumSort: { newest: "Neueste zuerst", oldest: "Älteste zuerst", name: "Name" },
    showAllAlbums: (count) => `Alle ${n(count)} zeigen`,
    fromFoldersNote:
      "Von selbst gefunden: eines für jeden Ordner mit Fotos oder Videos, nach ihm benannt. Jedes ändert sich mit seinem Ordner.",
    moreFor: (name) => `Mehr zu „${name}“`,
    rename: "Umbenennen",
    deleteAlbum: "Album löschen",
    hideAlbum: "Album ausblenden",
    showAlbumAgain: "Wieder anzeigen",
    showHidden: (count) =>
      one(count) ? `${n(count)} ausgeblendetes Album zeigen` : `${n(count)} ausgeblendete Alben zeigen`,
    hideHidden: "Ausgeblendete Alben verbergen",
    hidden: "Ausgeblendet",
    searchHelp: "Die Suche findet Alben über ihren Namen, ihren Ordner und ihre Daten.",
    noOwnAlbumsTitle: "Noch keine eigenen Alben",
    noOwnAlbumsText: "Wählen Sie in der Zeitachse Fotos und Videos aus und dann „Zum Album hinzufügen“.",
    folderAlbumsOff: "Alben aus Ordnern sind in den Einstellungen ausgeschaltet.",
    noFolderAlbums: "Noch kein Ordner mit Fotos oder Videos.",
    albumMeta: (count, span) => (span ? `${items(count)} · ${span}` : items(count)),
    emptyAlbumTitle: "Dieses Album ist leer",
    emptyAlbumText: "Wählen Sie in der Zeitachse Fotos und Videos aus und dann „Zum Album hinzufügen“.",
    emptyFolderAlbumText: "Der Ordner enthält zurzeit keine Fotos oder Videos.",
    albumName: "Name",
    create: "Erstellen",
    renameAlbum: "Album umbenennen",
    save: "Speichern",
    deleteAlbumQuestion: (name) => `Album „${name}“ löschen?`,
    deleteAlbumDetail: "Die Fotos und Videos bleiben, wo sie sind: Nur das Album wird gelöscht.",

    foldersTitle: "Ordner",
    whereLabel: "Wo",
    folderSummary: (folderCount, itemCount, fileCount) =>
      f.list(
        [
          folderCount > 0 ? folders(folderCount) : null,
          itemCount > 0 ? items(itemCount) : null,
          fileCount > 0 ? files(fileCount) : null,
        ].filter((part): part is string => part !== null),
      ) || "Leer",
    itemsAndFiles,
    folderTileMeta: (itemCount, fileCount, folderCount, span) => {
      const holds =
        itemCount + fileCount > 0 ? itemsAndFiles(itemCount, fileCount) : folderCount > 0 ? folders(folderCount) : "Leer";
      return span ? `${holds} · ${span}` : holds;
    },
    emptyFolder: "Nichts in diesem Ordner",
    noFoldersTitle: "Noch keine Ordner",
    noFoldersText: "Fügen Sie einen Ordner hinzu, und Shoebox zeigt ihn hier mit allem, was darin ist.",
    selectFolder: (name) => `${name} auswählen`,
    deselectFolder: (name) => `${name} abwählen`,
    expandFolder: (name) => `Die Ordner in „${name}“ zeigen`,
    collapseFolder: (name) => `Die Ordner in „${name}“ ausblenden`,
    resizeFolders: "Breite der Ordner ändern",
    openInFolders: "Unter Ordner öffnen",
    newFolderInIt: "Neuer Ordner darin",
    removeFromLibrary: "Aus der Bibliothek entfernen…",

    library: "Bibliothek",
    libraryNote: "Die Ordner, die Shoebox zeigt, jeweils mit allen Unterordnern.",
    folderIndexing: (fraction) => (fraction === null ? "Indizierung" : `Indizierung · ${f.percent(fraction)}`),
    folderMissing: "Nicht gefunden",
    readItAgain: "Erneut lesen",
    libraryFolderMeta: (itemCount, fileCount, folderCount) =>
      `${itemsAndFiles(itemCount, fileCount)} in ${foldersDative(folderCount)}`,
    removeFolderQuestion: (path) => `${path} aus der Bibliothek entfernen?`,
    removeFolderDetail: "Die Dateien darin bleiben, wo sie sind; Shoebox zeigt sie nicht mehr.",
    filesStay: "Die Dateien darin bleiben, wo sie sind.",
    phoneFoldersShown: "Was ein Handy sendet, erscheint auch: Seine Ordner stehen unter Vom Handy.",
    remove: "Entfernen",
    addFolder: "Ordner hinzufügen",
    noLibraryFolders: "Noch keine Ordner.",
    folderAlbumsSetting: "Alben aus Ordnern",
    folderAlbumsDetail: "Jeder Ordner mit Fotos oder Videos ist ein eigenes Album mit seinem Namen.",
    watchFolders: "Ordner überwachen",
    watchFoldersDetail: "Neue, geänderte und gelöschte Dateien und Ordner erscheinen von selbst.",
    pauseOnBattery: "Im Akkubetrieb pausieren",
    pauseOnBatteryDetail: "Die Indizierung wartet, bis der PC ans Stromnetz angeschlossen ist.",
    thumbnails: "Miniaturen",
    thumbnailsNote: "Im Hintergrund erstellt, die neuesten zuerst, und in einer Datei gespeichert.",
    forItems: (count) => `für ${items(count)}`,
    openTheFolder: "Ordner öffnen",
    makeThemAgain: "Neu erstellen",
    convertedVideos: "Umgewandelte Videos",
    convertedVideosNote: (limit) =>
      `Videos, die das Fenster nicht abspielen kann, wandelt Shoebox einmal mit den Videocodecs von Windows um und bewahrt sie hier auf, bis ${limit}; die am längsten nicht abgespielten machen Platz. Die Dateien selbst bleiben unverändert.`,
    forVideos: (count) => (one(count) ? `für ${n(count)} Video` : `für ${n(count)} Videos`),
    deleteThem: "Löschen",
    convertedDeleted: "Die umgewandelten Videos sind gelöscht. Beim nächsten Abspielen werden sie neu umgewandelt.",
    appearance: "Darstellung",
    theme: "Design",
    accent: "Akzentfarbe",
    themes: {
      system: "Wie Windows",
      graphite: "Graphit",
      onyx: "Onyx",
      charcoal: "Anthrazit",
      midnight: "Mitternacht",
      light: "Papier",
    },
    accents: {
      blue: "Blau",
      violet: "Violett",
      teal: "Petrol",
      lime: "Limette",
      amber: "Bernstein",
      rose: "Rosé",
    },
    language: "Sprache",
    languageNote: "Die Wörter der App. Datum und Zahlen folgen dem Regionalformat von Windows.",
    settingsTabs: {
      general: "Allgemein",
      library: "Bibliothek",
      clicks: "Klicken und Auswählen",
      phone: "Vom Handy",
      appearance: "Darstellung",
      storage: "Speicher",
    },
    readingTitle: "Die Ordner lesen",
    readingNote: "Wie Shoebox verfolgt, was in ihnen ist.",
    arrivesTitle: "Wo es ankommt",
    receivingTitle: "Empfangen",
    receivingNote: "Wann Shoebox auf ein Handy wartet und was es zuerst fragt.",
    openFromPhonePage: "Die Seite Vom Handy öffnen",
    themeNote: "Fotos und Videos öffnen immer auf Schwarz, welches Design auch gewählt ist.",
    accentNote: "Markiert die wichtigste Aktion, was ausgewählt ist, die Seite, auf der Sie sind, und den Fokus.",
    clicksTitle: "Klicken und Auswählen",
    clicksNote: "Wie ein Klick, ein Drücken und ein Ziehen auf Fotos, Dateien und Ordnern wirken, überall in Shoebox.",
    clickPresets: { explorer: "Wie im Explorer", phone: "Wie auf dem Handy", own: "Eigene" },
    clickPresetDetails: {
      explorer: "Ein Klick wählt aus, ein Doppelklick öffnet, Strg + Klick wählt eines dazu.",
      phone: "Ein Klick öffnet. Gedrückt halten wählt aus, danach wählt ein Klick eines dazu.",
      own: "Jede Einstellung nach Ihrem Wunsch, für Fotos, Dateien und Ordner getrennt.",
    },
    clickGroups: { clicking: "Klick auf eine Kachel", dragging: "Ziehen", touch: "Auf einem Touchscreen" },
    clickRows: {
      photoClick: {
        label: "Ein Klick auf ein Foto oder Video",
        detail: "In der Zeitachse, einem Album, der Suche und unter Ordner",
      },
      fileClick: { label: "Ein Klick auf eine andere Datei", detail: "Ein PDF, ein Dokument, Musik, ein Archiv" },
      folderClick: { label: "Ein Klick auf einen Ordner", detail: "Die Kachel eines Unterordners unter Ordner" },
      whileSelected: {
        label: "Ein Klick, während etwas ausgewählt ist",
        detail: "Ist eines ausgewählt, der nächste Klick",
      },
      pressAndHold: { label: "Gedrückt halten", detail: "Die Maustaste auf einer Kachel gedrückt gehalten" },
      holdTime: { label: "Wie lange halten", detail: "Bis ein Drücken als gehalten gilt" },
      rightClick: { label: "Rechtsklick", detail: "Auf eine Kachel" },
      circles: { label: "Der Kreis auf jeder Kachel", detail: "Ein Klick darauf wählt eines dazu oder ab" },
      emptyClickClears: { label: "Ein Klick, wo nichts ist", detail: "Hebt die Auswahl auf" },
      drag: { label: "Auf einen Ordner ziehen", detail: "Eine Kachel oder einen Ordner des Baums" },
      fromExplorer: {
        label: "Aus dem Explorer abgelegt",
        detail: "Dateien und Ordner von außerhalb von Shoebox, auf jeder Seite",
      },
      toExplorer: { label: "In den Explorer gezogen", detail: "Aus dem Fenster auf einen Ordner oder den Desktop" },
      dragKey: { label: "Die Taste, die es ändert", detail: "Beim Ziehen gehalten, oder wenn es das Fenster verlässt" },
      tap: { label: "Tippen", detail: "Mit dem Finger oder einem Stift" },
      touchHold: { label: "Berühren und halten", detail: "Ein Finger auf einer Kachel gehalten" },
    },
    clickOptions: {
      selectIt: "Wählt es aus",
      openIt: "Öffnet es",
      selectOnly: "Wählt nur es aus",
      addOrTakeAway: "Wählt dazu oder ab",
      stillOpens: "Öffnet trotzdem",
      openMenu: "Öffnet das Menü",
      nothing: "Nichts",
      short: "Kurz",
      normal: "Normal",
      long: "Lang",
      underPointer: "Unter dem Zeiger",
      always: "Immer",
      never: "Nie",
      moves: "Verschiebt",
      copies: "Kopiert",
      askEachTime: "Fragt jedes Mal",
      copyIn: "Kopiert es hinein",
      moveIn: "Verschiebt es hinein",
      copyThere: "Kopiert es dorthin",
      moveThere: "Verschiebt es dorthin",
      ctrlShift: "Strg kopiert · Umschalt verschiebt",
      ctrl: "Strg",
      shift: "Umschalt",
      alt: "Alt",
    },
    clicksFixed:
      "Was auch eingestellt ist: Ein Doppelklick öffnet, Strg + Klick wählt eines dazu oder ab, Umschalt + Klick wählt alles dazwischen aus, die Eingabetaste öffnet, was den Fokus hat, und die Leertaste wählt es aus. Wie schnell ein Doppelklick ist, legt Windows fest.",
    clicksOpen: (kinds, count) =>
      count >= 3
        ? "Ein Klick öffnet"
        : count <= 0
          ? "Ein Klick wählt aus, ein Doppelklick öffnet"
          : `Ein Klick öffnet ${kinds} und wählt den Rest aus`,
    clickKinds: { photos: "Fotos und Videos", files: "andere Dateien", folders: "Ordner" },
    clicksHold: { select: "gedrückt halten wählt aus", menu: "gedrückt halten öffnet das Menü" },
    clicksThen: { add: "danach wählt ein Klick dazu", open: "ein Klick öffnet trotzdem" },
    tryIt: "Ausprobieren",
    tryNames: { alps: "Alpen.jpg", lake: "See.jpg", tickets: "Tickets.pdf", trips: "Reisen" },
    tryWays: {
      click: "Klick",
      doubleClick: "Doppelklick",
      ctrlClick: "Strg + Klick",
      shiftClick: "Umschalt + Klick",
      circle: "Der Kreis",
      hold: "Gedrückt halten",
      rightClick: "Rechtsklick",
      tap: "Tippen",
      touchHold: "Berühren und halten",
      key: "Die Tastatur",
      nothing: "Ein Klick, wo nichts ist",
    },
    tryDid: {
      opensPhoto: (name) => `${name} öffnet sich in der Ansicht`,
      opensFile: (name) => `${name} öffnet sich in seinem Programm`,
      opensFolder: (name) => `der Ordner ${name} öffnet sich`,
      selected: (name) => `${name} ausgewählt`,
      selectedOnly: (name) => `nur ${name} ausgewählt`,
      added: (name) => `${name} dazu ausgewählt`,
      tookAway: (name) => `${name} abgewählt`,
      range: "alles dazwischen ausgewählt",
      menu: "das Menü von Shoebox öffnet sich",
      cleared: "jetzt ist nichts ausgewählt",
      kept: "die Auswahl bleibt",
    },
    sameAsWindows: "Wie Windows",
    about: "Info",
    version: (version) => `Shoebox ${version}`,
    openSourceLicenses: "Open-Source-Lizenzen",

    welcome: "Willkommen bei Shoebox",
    welcomeIntro:
      "Wählen Sie die Ordner, in denen Ihre Fotos und Videos liegen. Shoebox durchsucht jeden davon mit allen Unterordnern und zeigt die Dateien dort, wo sie sind: Keine wird verschoben, umbenannt oder verändert.",
    oneDriveNote: "Dateien, die nur online gespeichert sind, bleiben außen vor, bis sie auf diesem PC sind.",
    files,
    inFolders: (count) => `in ${foldersDative(count)}`,
    counting: "Wird gezählt…",
    chooseAnotherFolder: "Weiteren Ordner auswählen…",
    makeFolderAlbums: "Aus jedem Ordner ein Album machen",
    makeFolderAlbumsDetail: "Jeder Ordner mit Fotos oder Videos wird ein Album mit seinem Namen.",
    watchTheseFolders: "Diese Ordner überwachen",
    watchTheseFoldersDetail: "Neue Fotos, Videos und Ordner erscheinen von selbst.",
    start: "Starten",
    startSummary: (folderCount, fileCount) => `${folders(folderCount)} · etwa ${files(fileCount)}`,
    chooseAtLeastOne: "Wählen Sie mindestens einen Ordner.",
    dataNote: (directory) =>
      `Shoebox speichert Bibliothek und Miniaturen in ${directory}. Die Indizierung läuft im Hintergrund: Sie können währenddessen schon stöbern.`,

    // Vom Handy
    fromPhone: "Vom Handy",
    receivingState: { on: "Empfängt", off: "Aus", failed: "Konnte nicht starten" },
    receive: "Empfangen",
    receiveSwitch: "Vom Handy empfangen",
    scanCode: "Diesen Code mit der Kamera des Handys scannen",
    scanCodeDetail:
      "Er öffnet im Browser des Handys eine Seite zum Senden von Fotos, Videos und jeder anderen Datei. Nichts zu installieren.",
    qrCodeLabel: "Code, der die Seite von Shoebox auf dem Handy öffnet",
    sameNetwork: "Das Handy muss auch in diesem WLAN sein, oder dieser PC im Hotspot des Handys.",
    sameWiredNetwork: "Das Handy muss auch im Netzwerk dieses PCs sein, in dessen WLAN.",
    networkKinds: { wifi: "WLAN", ethernet: "Ethernet", other: "Netzwerk" },
    publicNetwork: "Windows behandelt es als öffentlich",
    noNetwork:
      "Dieser PC ist in keinem Netzwerk, das ein Handy erreicht. Verbinden Sie ihn mit dem Hotspot des Handys oder mit einem WLAN.",
    cantConnect: "Handy verbindet sich nicht?",
    onlyThisNetwork: "Nur Handys in diesem Netzwerk können senden, und sie sehen nichts auf diesem PC.",
    passwordOnce: "Das Handy fragt einmal nach dem Passwort.",
    offTitle: "Vom Handy an diesen PC senden",
    offDetail:
      "Fotos, Videos und jede andere Datei, direkt aus dem Browser des Handys und über Ihr eigenes WLAN. Nichts zu installieren, nichts geht über das Internet.",
    turnOnReceiving: "Empfang einschalten",
    receivingOn: "Empfang an",
    showCode: "Code zeigen",
    hideCode: "Code ausblenden",
    helpTitle: "Wenn sich das Handy nicht verbindet",
    helpNetworkTitle: "Ein Netzwerk für beide",
    helpNetwork:
      "Das Handy im selben WLAN wie dieser PC, oder dieser PC im Hotspot des Handys. Ein Gast-WLAN hält seine Geräte voneinander getrennt: Nutzen Sie das Haupt-WLAN.",
    helpFirewallTitle: "Die Frage von Windows",
    helpFirewall:
      "Beim ersten Mal in einem Netzwerk fragt Windows, ob Shoebox darin empfangen darf: Wählen Sie Zulassen, auch für öffentliche Netzwerke. Der Hotspot eines Handys zählt als eines.",
    helpAddressTitle: "Die Adresse eintippen",
    helpAddress: "Keine Kamera, oder der Code lässt sich nicht scannen? Tippen Sie dies in den Browser des Handys:",
    codeIsFor: "Der Code gilt für",
    networkKindDetails: { wifi: "WLAN", ethernet: "Kabel zum Router", other: "Netzwerk" },
    done: "Fertig",
    devices: { iPhone: "iPhone", iPad: "iPad", android: "Android-Handy", other: "Ein Handy" },
    phoneSending: (device, total) => `${device} sendet ${files(total)}`,
    sendingProgress: (done, total, bytes) => `${n(done)} von ${n(total)} · ${bytes}`,
    bytesOf: (done, total) => `${done} von ${total}`,
    timeLeft: (seconds) => {
      const minutes = Math.round(seconds / 60);
      return seconds < 60 ? "noch weniger als eine Minute" : one(minutes) ? "noch etwa 1 Minute" : `noch etwa ${n(minutes)} Minuten`;
    },
    arrived: "Angekommen",
    waiting: "Wartet",
    alreadyThere: "Schon auf diesem PC",
    moreToCome: (count) => (one(count) ? `${files(count)} folgt noch` : `${files(count)} folgen noch`),
    sendingNoteFiles: (folder) =>
      `Dateien kommen nach ${folder} und erscheinen unter Ordner. Die Seite auf dem Handy muss offen bleiben, bis es fertig ist.`,
    sendingNotePhotos:
      "Fotos und Videos erscheinen in der Zeitachse, sobald sie ankommen. Die Seite auf dem Handy muss offen bleiben, bis es fertig ist.",
    arrivals: "Angekommen",
    thisWeek: "diese Woche",
    photoCount: (count) => (one(count) ? `${n(count)} Foto` : `${n(count)} Fotos`),
    videoCount: (count) => (one(count) ? `${n(count)} Video` : `${n(count)} Videos`),
    fileCount: files,
    more: (count) => `+${n(count)}`,
    showInTimeline: "In der Zeitachse zeigen",
    open: "Öffnen",
    nothingArrived: "Diese Woche ist nichts angekommen. Was das Handy sendet, erscheint hier, sobald es ankommt.",
    arrivalsNote:
      "Was diese Woche angekommen ist. Eine auf diesem PC gelöschte Datei verschwindet auch aus dieser Liste. Alles andere bleibt in der Zeitachse und unter Ordner.",
    receivedThisWeek: (count) => (count === 0 ? "Noch nichts empfangen" : `${files(count)} diese Woche empfangen`),
    changeFolder: "Ändern…",
    receiveFailures: {
      portInUse: (port) =>
        `Ein anderes Programm oder ein zweites Shoebox nutzt Port ${port}. Schließen Sie es und schalten Sie den Empfang wieder ein.`,
      folder:
        "Ein Ordner für Empfangenes kann nicht angelegt oder beschrieben werden. Wählen Sie in den Einstellungen einen anderen.",
      other: "Der Empfang konnte nicht starten. Schalten Sie ihn wieder ein.",
    },
    receiveFolders: "Was ein Handy sendet, kommt in diese zwei Ordner, beide in der Bibliothek: Die Seite Ordner zeigt sie.",
    photosAndVideos: "Fotos und Videos",
    everythingElse: "Alles andere",
    receiveAtStart: "Beim Start vom Handy empfangen",
    receiveAtStartDetail: "Sonst schalten Sie den Empfang auf der Seite Vom Handy ein.",
    askPassword: "Nach einem Passwort fragen",
    askPasswordDetail: "Das Handy fragt einmal danach, bevor es sendet. Sinnvoll in einem WLAN, das Sie mit anderen teilen.",
    password: "Passwort",
    newPassword: "Neues Passwort",
    passwordSet: "Ein Passwort ist gesetzt. Geben Sie ein neues ein, um es zu ändern.",
    showPassword: "Anzeigen",
    hidePassword: "Verbergen",
    savePassword: "Speichern",
    passwordSaved: "Handys geben dieses Passwort jetzt einmal ein.",
    passwordRemoved: "Handys senden jetzt ohne Passwort.",
    windowCard: "Fenster",
    windowNote: "Wann Shoebox läuft und was es tut, wenn Sie sein Fenster schließen.",
    stayInTray: "Im Infobereich bleiben",
    stayInTrayDetail: "Geschlossen empfängt Shoebox weiter und überwacht die Ordner. Beenden Sie es über sein Symbol.",
    closeHintTitle: "Shoebox bleibt im Infobereich",
    closeHintDetail:
      "Es empfängt weiter von Ihrem Handy und überwacht Ihre Ordner. Sein Symbol und das Startmenü holen das Fenster zurück; Shoebox beenden, über sein Symbol, beendet es.",
    closeHintOk: "OK",
    startWithWindows: "Mit Windows starten",
    startWithWindowsDetail:
      "Beim Anmelden startet Shoebox ohne Fenster im Infobereich und hält die Ordner auf dem neuesten Stand. Windows führt es unter Einstellungen > Apps > Autostart.",
    closeHintStartWithWindows: "Shoebox auch mit Windows starten",
    quitShoebox: "Shoebox beenden",

    // Dateien
    fileKinds: {
      photo: "Foto",
      video: "Video",
      pdf: "PDF",
      document: "Dokument",
      spreadsheet: "Tabelle",
      presentation: "Präsentation",
      audio: "Audio",
      archive: "Archiv",
      program: "Programm",
      other: "Datei",
    },
    fileTypes: {
      doc: "Word-Dokument",
      docx: "Word-Dokument",
      odt: "Dokument",
      txt: "Text",
      md: "Text",
      rtf: "Rich Text",
      xls: "Excel-Arbeitsmappe",
      xlsx: "Excel-Arbeitsmappe",
      csv: "Tabelle",
      ppt: "PowerPoint-Präsentation",
      pptx: "PowerPoint-Präsentation",
      zip: "ZIP-Archiv",
      rar: "RAR-Archiv",
      "7z": "7-Zip-Archiv",
      vcf: "Kontaktkarte",
      ics: "Kalendertermin",
      gpx: "GPS-Track",
      kml: "Karte",
      epub: "E-Book",
      exe: "Programm",
      msi: "Installationsprogramm",
      apk: "Android-App",
    },
    otherFileType: (extension) => `${extension}-Datei`,
    fileFacts: (kind, size) => `${kind} · ${size}`,
    addedWhen: (when, folder) => `Hinzugefügt ${when} · ${folder}`,

    // Suche
    search: "Suchen",
    searchPlaceholder: "Alben, Fotos, Videos und Dateien durchsuchen",
    searchKinds: { all: "Alles", albums: "Alben", photos: "Fotos", videos: "Videos", files: "Dateien" },
    recentSearches: "Zuletzt",
    goTo: "Gehe zu",
    searchBy: "Suchen nach",
    filters: "Filter",
    thisMonth: "Dieser Monat",
    aYearAgo: "Vor einem Jahr",
    periodCount: (period, count) => `${period} · ${items(count)}`,
    itemCount: items,
    searchByName: "Ein Name oder ein Ordner",
    searchByDate: "Ein Tag, ein Monat oder ein Jahr",
    searchByCamera: "Eine Kamera",
    searchByKind: "Eine Art",
    kindWords: { photos: "fotos", videos: "videos", files: "dateien", albums: "alben" },
    searchFooter: (itemCount, albumCount, fileCount) =>
      `Durchsucht ${items(itemCount)}, ${albums(albumCount)} und ${files(fileCount)} auf diesem PC. Nichts verlässt ihn.`,
    keyChoose: "wählen",
    keyOpen: "öffnen",
    keyOpenInProgram: "in ihrem Programm öffnen",
    keyAddFilter: "als Filter hinzufügen",
    keyRemoveFilter: "letzten Filter entfernen",
    anyPage: "Strg K, auf jeder Seite",
    albumsSection: "Alben",
    itemsSection: "Fotos und Videos",
    filesSection: "Dateien",
    showAllResults: "Alle Ergebnisse zeigen",
    showAllCount: (count) => `Alle ${n(count)} zeigen`,
    nothingFound: (query) => `Nichts gefunden für „${query}“`,
    nothingFoundDetail: "Versuchen Sie weniger Wörter, eine andere Schreibweise oder einen Filter weniger.",
    onlyExtension: (extension) => `Nur ${extension}-Dateien`,
    takenIn: (period) => `aufgenommen im ${period}`,
    removeFilter: (filter) => `Filter ${filter} entfernen`,
    searchResults: "Suchergebnisse",
    resultCount: (count) => (one(count) ? `${n(count)} Ergebnis` : `${n(count)} Ergebnisse`),
    resultsNote:
      "Die Suche betrachtet Namen, Ordner, Daten, Kameras und Arten, allein auf diesem PC. Der Kreis eines Tages wählt den ganzen Tag aus, wie in der Zeitachse.",
    inAlbumsFound: "die neuesten zuerst",
    backToSearch: "Zurück",
  };
}
