// Le parole dell'interfaccia in italiano, tipizzate da en.ts. Shoebox dà del tu, come Windows.

import type { Dictionary } from "./en";
import type { Formatter } from "./format";
import type { ItemKind } from "../api/types";

/** A participle that agrees with what a selection holds: elemento and file are masculine, cartella feminine. */
/** Il nome di un tasto che cambia il trascinamento. */
function keyName(which: string): string {
  return which === "alt" ? "Alt" : which === "shift" ? "Maiusc" : "Ctrl";
}

/** Cosa fa il trascinamento, come verbo. */
function dragVerb(mode: string): string {
  return mode === "copy" ? "copia" : mode === "ask" ? "chiedi" : "sposta";
}

function agreeing(stem: string, itemCount: number, fileCount: number, folderCount: number): string {
  return itemCount + fileCount + folderCount === 1
    ? `${stem}${folderCount === 1 ? "a" : "o"}`
    : `${stem}${itemCount + fileCount === 0 ? "e" : "i"}`;
}

export function makeIt(f: Formatter): Dictionary {
  const n = f.number;
  /** Italian has a third form for whole millions: 1.000.000 di elementi. */
  const pick = (count: number, one: string, other: string, many = other) => {
    const rule = f.plural(count);
    return rule === "one" ? one : rule === "many" ? many : other;
  };
  const one = (count: number) => f.plural(count) === "one";
  const items = (count: number) =>
    pick(count, `${n(count)} elemento`, `${n(count)} elementi`, `${n(count)} di elementi`);
  const folders = (count: number) => pick(count, `${n(count)} cartella`, `${n(count)} cartelle`, `${n(count)} di cartelle`);
  const files = (count: number) => pick(count, `${n(count)} file`, `${n(count)} file`, `${n(count)} di file`);
  const albums = (count: number) => pick(count, `${n(count)} album`, `${n(count)} album`, `${n(count)} di album`);
  /** What a selection holds, in a sentence: `9 elementi`, `2 file e 1 cartella`. */
  const what = (itemCount: number, fileCount: number, folderCount: number) =>
    f.list(
      [
        itemCount > 0 ? items(itemCount) : null,
        fileCount > 0 ? files(fileCount) : null,
        folderCount > 0 ? folders(folderCount) : null,
      ].filter((part): part is string => part !== null),
    );
  /** Items and files together: `1.234 elementi e 12 file`. */
  const itemsAndFiles = (itemCount: number, fileCount: number) =>
    fileCount === 0 ? items(itemCount) : itemCount === 0 ? files(fileCount) : f.list([items(itemCount), files(fileCount)]);

  return {
    loadFailed: "Impossibile aprire la raccolta.",
    tryAgain: "Riprova",
    errors: {
      notFound: "Non c’è più.",
      invalid: "Non si può fare.",
      exists: "Lì c’è già un file o una cartella con quel nome.",
      database: "Impossibile leggere o salvare la raccolta.",
      io: "Impossibile leggere o scrivere un file o una cartella.",
      decode: "Impossibile leggere il file.",
      other: "Qualcosa è andato storto.",
    },

    searchShortcut: "Ctrl K",
    clearSearch: "Cancella la ricerca",
    noAlbumMatches: (query) => `Nessun album corrisponde a “${query}”`,
    openAlbums: "Apri Album",
    timeline: "Cronologia",
    albums: "Album",
    foldersPage: "Cartelle",
    collapse: "Comprimi",
    expand: "Espandi",
    collapseSidebar: "Comprimi la barra laterale",
    expandSidebar: "Espandi la barra laterale",
    collapseShortcut: "Ctrl B",
    recentAlbums: "Album recenti",
    newAlbum: "Nuovo album",
    settings: "Impostazioni",
    folder: "Cartella",

    // Duplicates
    duplicatesPage: "Duplicati",
    duplicatesSummary: (groupCount, bytes) =>
      `${pick(groupCount, `${n(groupCount)} gruppo`, `${n(groupCount)} gruppi`, `${n(groupCount)} di gruppi`)} · ${bytes} da liberare`,
    stillComparing: (count) =>
      one(count) ? `Confronto in corso: manca ${n(count)} file o foto` : `Confronto in corso: mancano ${n(count)} file e foto`,
    lookAlike: "Foto e video che si somigliano",
    similarChoices: { off: "No", strict: "Rigoroso", normal: "Normale", loose: "Ampio" },
    similarDetail: {
      off: "Solo i file identici byte per byte.",
      strict: "I file identici byte per byte, e foto e video rimpiccioliti o salvati di nuovo, come li invia un’app di messaggi.",
      normal: "Anche le copie ritagliate un po’, schiarite o scurite, o modificate.",
      loose: "Anche le foto scattate una dopo l’altra alla stessa cosa: guarda ciascuna prima che vada.",
    },
    duplicatesNote:
      "Shoebox confronta solo su questo PC: i byte dei file della stessa dimensione e l’aspetto di foto e video, con un modello di immagini che porta con sé. Nulla lascia il PC.",
    identical: "Identici byte per byte",
    alike: "Si somigliano",
    groupWhat: (count, bytes) => `${n(count)} file · ${bytes}`,
    keep: "Tieni",
    toRecycleBin: "Nel Cestino",
    suggested: "Consigliato",
    keepOrNot: (name, kept) =>
      kept ? `Tieni ${name}: fai clic per spostarlo nel Cestino` : `${name} va nel Cestino: fai clic per tenerlo`,
    keepAll: "Tieni tutti",
    keepAllDone: "Li hai tenuti tutti: non verranno più mostrati insieme.",
    recycleSome: (count) => `Sposta ${n(count)} nel Cestino`,
    resolveAll: "Risolvi tutti…",
    resolveAllQuestion: (count) =>
      one(count) ? `Spostare ${n(count)} duplicato nel Cestino?` : `Spostare ${n(count)} duplicati nel Cestino?`,
    resolveAllDetail: (groupCount) =>
      `${one(groupCount) ? "Nel gruppo" : `In ciascuno dei ${n(groupCount)} gruppi`} resta ciò che è segnato con Tieni, quello consigliato se non hai scelto; se resta da solo, entra negli album in cui erano gli altri. Ciò che va si può ripristinare dal Cestino.`,
    resolvedToast: (count, failed) =>
      failed > 0
        ? `${n(count)} spostati nel Cestino; ${n(failed)} non è stato possibile spostarli`
        : `${n(count)} spostati nel Cestino`,
    pixels: (width, height) => `${n(width)} × ${n(height)}`,
    inAlbums: (count) => (one(count) ? `In ${n(count)} album` : `In ${n(count)} album`),
    detailsCount: (count) =>
      count === 0 ? "Nessun dato proprio" : one(count) ? `${n(count)} dato proprio` : `${n(count)} dati propri`,
    noDuplicates: "Nessun duplicato",
    noDuplicatesDetail: "Non ci sono due file identici byte per byte, né foto o video che si somigliano.",
    noDuplicatesYet: "Nessuno trovato finora. Shoebox continua a confrontare in background.",
    showMoreGroups: (count) => `Mostra altri ${n(count)}`,

    upToDate: "Aggiornata",
    indexing: "Indicizzazione",
    makingThumbnails: "Creazione delle miniature",
    comparingDuplicates: "Ricerca dei duplicati",
    paused: "In pausa",
    itemsOf: (done, total) => `${n(done)} di ${items(total)}`,
    lookingIn: (path) => `Ricerca in: ${path}`,
    readingFolder: (path) => `In lettura: ${path}`,
    pausedByUser: "In pausa finché non riprendi",
    pausedOnBattery: "Attende che il PC sia collegato alla corrente",
    watching: "Controlla i nuovi file",
    pauseIndexing: "Sospendi l’indicizzazione",
    resumeIndexing: "Riprendi l’indicizzazione",
    libraryFiles: (fileCount, folderCount) => `${files(fileCount)} in ${folders(folderCount)}`,
    indexed: "Indicizzati",
    thumbnailsLine: "Miniature",
    filesOf: (done, total) => `${n(done)} di ${files(total)}`,
    countOf: (done, total) => `${n(done)} di ${n(total)}`,
    filesIndexed: (done, total) =>
      pick(total, `${n(done)} di ${files(total)} indicizzato`, `${n(done)} di ${files(total)} indicizzati`),
    thumbnailsMade: (done, total) =>
      pick(total, `${n(done)} di ${n(total)} miniatura`, `${n(done)} di ${n(total)} miniature`, `${n(done)} di ${n(total)} di miniature`),

    items,
    show: "Mostra",
    shows: {
      all: "Foto e video",
      photos: "Foto",
      videos: "Video",
      documents: "Documenti",
      audio: "Audio",
      archives: "Archivi",
      other: "Altro",
      everything: "Tutto",
    },
    showLabel: (shown) => `Mostra: ${shown}`,
    showNote: "Tutto, ordinato per Data di aggiunta, è ciò che è arrivato di recente.",
    sortBy: "Ordina per",
    sortFields: {
      taken: "Data acquisizione",
      modified: "Ultima modifica",
      added: "Data di aggiunta",
      name: "Nome",
      size: "Dimensione file",
    },
    sortDetails: {
      taken: "Dai dati della foto o del video",
      modified: "Quando il file è cambiato l’ultima volta",
      added: "Quando Shoebox l’ha trovato la prima volta",
      name: "Il nome del file",
      size: "Quanto è grande il file",
    },
    order: "Ordine",
    orders: {
      newest: "Più recenti prima",
      oldest: "Meno recenti prima",
      az: "Dalla A alla Z",
      za: "Dalla Z alla A",
      largest: "Più grandi prima",
      smallest: "Più piccoli prima",
    },
    groupBy: "Raggruppa per",
    groupings: { day: "Giorno", month: "Mese" },
    sortNote:
      "Le date dividono la cronologia in giorni o mesi; un file che non è una foto o un video segue la sua data di modifica. Nome e dimensione mostrano un’unica griglia.",
    sortLabel: (field, order) => `Ordine: ${field}, ${order}`,
    thumbnailSize: "Dimensione delle miniature",

    clearSelection: "Annulla la selezione",
    selected: (count) => pick(count, `${n(count)} selezionato`, `${n(count)} selezionati`),
    fromDay: (day) => `di ${day}`,
    fromMonth: (month) => `di ${month}`,
    fromDays: (count) => pick(count, `da ${n(count)} giorno`, `da ${n(count)} giorni`, `da ${n(count)} di giorni`),
    addToAlbum: "Aggiungi all’album",
    copyTo: "Copia in…",
    moveTo: "Sposta in…",
    showInExplorer: "Mostra in Esplora file",
    moveToRecycleBin: "Sposta nel Cestino",
    removeFromAlbum: "Rimuovi dall’album",
    showInFolders: "Mostra in Cartelle",
    showWhereInFolders: (where) => `Mostra in Cartelle: ${where}`,
    renameEllipsis: "Rinomina…",
    moreActions: "Altro",
    pathsCopied: (count) => (one(count) ? "Percorso copiato" : `${n(count)} percorsi copiati`),
    pathsNotCopied: "Impossibile copiare il percorso",
    slideshowFromHere: "Presentazione da qui",
    slideshowOfThese: "Presentazione di questi",

    copyWhatTo: (itemCount, fileCount, folderCount) => `Copia ${what(itemCount, fileCount, folderCount)} in`,
    moveWhatTo: (itemCount, fileCount, folderCount) => `Sposta ${what(itemCount, fileCount, folderCount)} in`,
    copyHere: "Copia qui",
    moveHere: "Sposta qui",
    anotherFolder: "Un’altra cartella…",
    destinationNote: "Un nome che lì c’è già riceve un numero: non si sostituisce nulla.",
    renameTitle: "Rinomina",
    newName: "Nuovo nome",
    invalidName:
      "Un nome non può essere vuoto, contenere \\ / : * ? \" < > | né finire con un punto o uno spazio.",
    renamedTo: (name) => `Rinominato in ${name}`,
    renameNote: "L’estensione resta, e un nome che lì ha già un altro file non si può usare.",
    renameFolderNote: "Un nome che lì ha già un’altra cartella non si può usare.",
    newFolder: "Nuova cartella",
    newFolderIn: (folder) => `Nuova cartella in “${folder}”`,
    folderName: "Nome",
    folderMade: (name) => `Cartella “${name}” creata`,

    addItemsTo: (count) => `Aggiungi ${items(count)} a`,
    findOrName: "Cerca o crea un album",
    newAlbumNamed: (name) => `Nuovo album “${name}”`,
    madeWith: (count) => (one(count) ? "Con questo elemento" : `Con questi ${items(count)}`),
    noneOfYours: (query) => `Nessuno dei tuoi album corrisponde a “${query}”`,
    untitledAlbum: "Album senza nome",
    noAlbumsYet: "Non hai ancora album tuoi.",
    folderHint: "Gli album dalle cartelle seguono la loro cartella: con “Copia in…” e “Sposta in…” vi si aggiungono elementi.",

    added: (count, album) =>
      pick(count, `${items(count)} aggiunto a “${album}”`, `${items(count)} aggiunti a “${album}”`),
    openAlbum: "Apri album",
    dismiss: "Chiudi",
    copied: (count, destination) =>
      pick(count, `${items(count)} copiato in ${destination}`, `${items(count)} copiati in ${destination}`),
    copyFailed: (count) =>
      pick(count, `${n(count)} non è stato copiato`, `${n(count)} non sono stati copiati`),
    moved: (count, destination) =>
      pick(count, `${items(count)} spostato in ${destination}`, `${items(count)} spostati in ${destination}`),
    moveFailed: (count) =>
      pick(count, `${n(count)} non è stato spostato`, `${n(count)} non sono stati spostati`),
    movedAlreadyThere: (count) => pick(count, `${n(count)} era già lì`, `${n(count)} erano già lì`),
    alreadyIn: (destination) => `Già in ${destination}`,
    movedOutside: (count) =>
      one(count)
        ? "La cartella non fa parte della raccolta, quindi Shoebox non lo mostra più."
        : "La cartella non fa parte della raccolta, quindi Shoebox non li mostra più.",
    copiedWhat: (destination, itemCount, fileCount, folderCount) =>
      `${what(itemCount, fileCount, folderCount)} ${agreeing("copiat", itemCount, fileCount, folderCount)} in ${destination}`,
    movedWhat: (destination, itemCount, fileCount, folderCount) =>
      `${what(itemCount, fileCount, folderCount)} ${agreeing("spostat", itemCount, fileCount, folderCount)} in ${destination}`,
    recycledWhat: (itemCount, fileCount, folderCount) =>
      `${what(itemCount, fileCount, folderCount)} ${agreeing("spostat", itemCount, fileCount, folderCount)} nel Cestino`,
    copiedOf: (done, total, destination) =>
      `${n(done)} di ${n(total)} ${pick(done, "copiato", "copiati")} in ${destination}`,
    movedOf: (done, total, destination) =>
      `${n(done)} di ${n(total)} ${pick(done, "spostato", "spostati")} in ${destination}`,
    recycledOf: (done, total) => `${n(done)} di ${n(total)} ${pick(done, "spostato", "spostati")} nel Cestino`,
    copyStopped: (done, total, destination) =>
      done === 0
        ? "Interrotto: non è stato copiato niente"
        : `Interrotto: ${n(done)} di ${n(total)} ${pick(done, "copiato", "copiati")} in ${destination}`,
    moveStopped: (done, total, destination) =>
      done === 0
        ? "Interrotto: tutto è dov’era"
        : `Interrotto: ${n(done)} di ${n(total)} ${pick(done, "spostato", "spostati")} in ${destination}, il resto è dov’era`,
    moveStoppedWhole: (count) =>
      one(count) ? "Interrotto: la cartella è dov’era, intera" : "Interrotto: le cartelle sono dov’erano, intere",
    droppedIn: (destination) => `Copiato in ${destination} ciò che hai trascinato`,
    droppedMovedIn: (destination) => `Spostato in ${destination} ciò che hai trascinato`,
    transferWhat: (itemCount, fileCount, folderCount) =>
      itemCount + fileCount + folderCount === 0 ? "niente" : what(itemCount, fileCount, folderCount),
    transferCopying: (things, where) => `Copia di ${things} in ${where}`,
    transferMoving: (things, where) => `Spostamento di ${things} in ${where}`,
    transferCopyingDropped: (where) => `Copia in ${where} di ciò che hai trascinato`,
    transferMovingDropped: (where) => `Spostamento in ${where} di ciò che hai trascinato`,
    transferBytes: (done, total) => `${done} di ${total}`,
    transferPreparing: "Preparazione…",
    transferAnotherDrive: (name) => `Un’altra unità: prima si copia tutto, e solo dopo ${name} lascia il suo posto.`,
    transferStop: "Interrompi",
    transferStopping: "Interruzione…",
    transferOnTheWay: (percent) => `In corso · ${percent}`,
    dragMoveTo: (name) => `Sposta in ${name}`,
    dragCopyTo: (name) => `Copia in ${name}`,
    dragAskTo: (name) => `Sposta o copia in ${name}`,
    dragHint: (mode, key, held) => {
      if (held) {
        return `Senza ${keyName(held)}: ${dragVerb(mode)}`;
      }
      if (key === "ctrlShift") {
        return mode === "move" ? "Ctrl: copia invece" : mode === "copy" ? "Maiusc: sposta invece" : "Ctrl: copia · Maiusc: sposta";
      }
      return mode === "ask" ? null : `${keyName(key)}: ${mode === "move" ? "copia" : "sposta"} invece`;
    },
    dragOut: (act) =>
      act === "move" ? "Fuori dalla finestra: sposta in Esplora file" : "Fuori dalla finestra: copia in Esplora file",
    dragOpensFolders: "Tieni qui per aprire Cartelle",
    dropChooseFolder: (mode) =>
      mode === "copy"
        ? "Rilascialo, poi scegli la cartella in cui copiarlo"
        : mode === "move"
          ? "Rilascialo, poi scegli la cartella in cui spostarlo"
          : "Rilascialo, poi scegli una cartella",
    dropWhichFolder: "In quale cartella?",
    dragIntoItself: "Una cartella non può andare dentro sé stessa",
    dragAlreadyHere: "Già qui",
    dragOntoFolder: "Su una cartella dell’albero o sul riquadro di una cartella",
    dropOntoFolder: (mode) =>
      mode === "copy"
        ? "Su una cartella, per copiarlo lì"
        : mode === "move"
          ? "Su una cartella, per spostarlo lì"
          : "Su una cartella: Shoebox chiede cosa fare",
    dragAskTitle: (things, where) => `${things} in ${where}`,
    dropAskTitle: (where) => `Ciò che hai trascinato, in ${where}`,
    recycleWhatQuestion: (itemCount, fileCount, folderCount) =>
      itemCount + fileCount + folderCount === 1
        ? itemCount === 1
          ? "Spostare questo elemento nel Cestino?"
          : fileCount === 1
            ? "Spostare questo file nel Cestino?"
            : "Spostare questa cartella nel Cestino?"
        : `Spostare ${what(itemCount, fileCount, folderCount)} nel Cestino?`,
    recycleWhatDetail: (count, withFolders) =>
      withFolders
        ? "Una cartella va con tutto ciò che contiene. Puoi ripristinare tutto dal Cestino."
        : one(count)
          ? "Puoi ripristinarlo dal Cestino."
          : "Puoi ripristinarli dal Cestino.",
    removedFrom: (count, album) =>
      pick(count, `${items(count)} rimosso da “${album}”`, `${items(count)} rimossi da “${album}”`),
    pathCopied: "Percorso copiato",
    thumbnailsCleared: "Le miniature vengono ricreate in background.",
    albumDeleted: (name) => `Album “${name}” eliminato`,
    cancel: "Annulla",

    groupCount: (count, selectedCount) =>
      selectedCount > 0
        ? `${items(count)} · ${pick(selectedCount, `${n(selectedCount)} selezionato`, `${n(selectedCount)} selezionati`)}`
        : items(count),
    groupCountWithFiles: (itemCount, fileCount, selectedCount) => {
      const counted = itemCount > 0 ? `${items(itemCount)}, ${files(fileCount)}` : files(fileCount);
      return selectedCount > 0
        ? `${counted} · ${pick(selectedCount, `${n(selectedCount)} selezionato`, `${n(selectedCount)} selezionati`)}`
        : counted;
    },
    selectGroup: (_count, day) => `Seleziona tutto di ${day}`,
    deselectGroup: (_count, day) => `Deseleziona tutto di ${day}`,
    parts: {
      items: "Foto e video",
      documents: "Documenti",
      audio: "Audio",
      archives: "Archivi",
      other: "Altro",
    },
    selectFile: (name) => `Seleziona ${name}`,
    deselectFile: (name) => `Deseleziona ${name}`,
    fileMeta: (kind, size, time) => `${kind} · ${size} · ${time}`,
    selectDay: (count, day) => (one(count) ? `Seleziona l’elemento di ${day}` : `Seleziona tutti gli elementi di ${day}`),
    deselectDay: (count, day) =>
      one(count) ? `Deseleziona l’elemento di ${day}` : `Deseleziona tutti gli elementi di ${day}`,
    selectMonth: (count, month) =>
      one(count) ? `Seleziona l’elemento di ${month}` : `Seleziona tutti gli elementi di ${month}`,
    deselectMonth: (count, month) =>
      one(count) ? `Deseleziona l’elemento di ${month}` : `Deseleziona tutti gli elementi di ${month}`,
    itemLabel: (kind, day, time) =>
      day ? `${kind === "video" ? "Video" : "Foto"} di ${day}, ore ${time}` : `${kind === "video" ? "Video" : "Foto"}, ore ${time}`,
    selectItem: (kind: ItemKind, time) => `Seleziona ${kind === "video" ? "il video" : "la foto"} delle ${time}`,
    deselectItem: (kind: ItemKind, time) => `Deseleziona ${kind === "video" ? "il video" : "la foto"} delle ${time}`,
    emptyLibraryTitle: "Ancora nessuna foto o video",
    emptyLibraryText:
      "Aggiungi una cartella, e Shoebox mostra le foto e i video che contiene, anche in tutte le sue sottocartelle.",
    emptyIndexingText: "Le prime foto e i primi video compaiono qui appena vengono letti.",
    nothingToShow: {
      all: "Qui non ci sono foto o video",
      photos: "Qui non ci sono foto",
      videos: "Qui non ci sono video",
      documents: "Qui non ci sono documenti",
      audio: "Qui non c’è audio",
      archives: "Qui non ci sono archivi",
      other: "Qui non ci sono altri file",
      everything: "Qui non c’è niente",
    },
    years: "Anni",

    backToTimeline: "Torna alla cronologia",
    backToAlbum: (name) => `Torna a “${name}”`,
    backToFolder: (name) => `Torna a “${name}”`,
    positionOf: (position, count) => `${n(position)} di ${n(count)}`,
    previous: "Precedente",
    next: "Successivo",
    details: "Dettagli",
    hideDetails: "Nascondi i dettagli",
    openInDefaultApp: "Apri nell’app predefinita",
    play: "Riproduci",
    pause: "Pausa",
    mute: "Disattiva l’audio",
    unmute: "Attiva l’audio",
    fullScreen: "Schermo intero",
    exitFullScreen: "Esci da schermo intero",
    position: "Posizione",
    cannotPlay: "Questo video non può essere riprodotto qui.",

    back10: "Indietro di 10 secondi",
    forward10: "Avanti di 10 secondi",
    showTimeLeft: "Mostra il tempo rimanente",
    showTimePlayed: "Mostra il tempo trascorso",
    speed: "Velocità",
    speedNormal: "Normale",
    speedValue: (rate) => `${f.decimal(rate, 2)}×`,
    repeat: "Ripeti",
    saveFrame: "Salva questo fotogramma come foto",
    frameSaved: (name) => `Salvato come ${name}, accanto al video`,
    volume: "Volume",
    keyboardShortcuts: "Tasti di scelta rapida",
    keyNames: {
      space: "Spazio",
      shift: "Maiusc",
      esc: "Esc",
      enter: "Invio",
      tab: "Tab",
      ctrlEnter: "Ctrl Invio",
      backspace: "Backspace",
      delete: "Canc",
      copyPath: "Ctrl+Maiusc+C",
    },
    keys: {
      playPause: "Riproduci o metti in pausa",
      seekShort: "5 secondi indietro o avanti",
      seekLong: "10 secondi indietro o avanti",
      frame: "Un fotogramma indietro o avanti, in pausa",
      volume: "Volume",
      mute: "Disattiva o attiva l’audio",
      speed: "Più lento o più veloce",
      repeat: "Ripeti il video",
      previousNext: "L’elemento precedente o successivo",
      fullScreen: "Schermo intero",
      exitFullScreen: "Esci da schermo intero",
      shortcuts: "Mostra questi tasti",
    },
    preparing: "Preparazione per la riproduzione…",
    preparingWhat: (codec, format) =>
      codec
        ? `${codec} in ${format}: Shoebox lo converte una volta con i codec di Windows e da lì in poi lo riproduce subito. Il file resta com’è.`
        : "Shoebox converte questo video una volta con i codec di Windows e da lì in poi lo riproduce subito. Il file resta com’è.",
    preparingSilent: (sound) => `Windows non sa decodificare l’audio (${sound}): il video viene riprodotto senza.`,
    prepareFailed: "Shoebox non è riuscito a preparare questo video per la riproduzione.",
    cannotPlayTitle: "Shoebox non può riprodurre questo video",
    windowsCannotPlay: "Windows non può ancora riprodurre questo video",
    missingCodec: {
      hevc: "È HEVC (H.265), il formato in cui registrano gli iPhone. Appena Windows ha le Estensioni video HEVC di Microsoft, Shoebox lo riproduce qui e ne mostra la miniatura.",
      av1: "È AV1. Appena Windows ha l’Estensione video AV1 di Microsoft, Shoebox lo riproduce qui e ne mostra la miniatura.",
      vp9: "È VP9. Appena Windows ha le Estensioni video VP9 di Microsoft, Shoebox lo riproduce qui e ne mostra la miniatura.",
      mpeg2: "È MPEG-2. Appena Windows ha l’Estensione video MPEG-2 di Microsoft, Shoebox lo riproduce qui e ne mostra la miniatura.",
      mediaFeaturePack:
        "Questa edizione di Windows è senza le sue funzionalità multimediali. Appena aggiungi il Media Feature Pack nelle Impostazioni, in “Funzionalità facoltative”, Shoebox riproduce qui video come questo.",
    },
    getCodec: {
      hevc: "Scaricale da Microsoft Store",
      av1: "Scaricala da Microsoft Store",
      vp9: "Scaricale da Microsoft Store",
      mpeg2: "Scaricala da Microsoft Store",
      mediaFeaturePack: "Apri Impostazioni",
    },

    // La presentazione
    slideshow: "Presentazione",
    endSlideshow: "Termina la presentazione",
    timePerPhoto: "Tempo per foto",
    shuffle: "Ordine casuale",
    taken: "Acquisizione",
    camera: "Fotocamera",
    video: "Video",
    framesPerSecond: (rate) => `${rate} fotogrammi al secondo`,
    megabitsPerSecond: (value) => `${value} Mbit/s`,
    kilohertz: (value) => `${value} kHz`,
    sound: (line) => `Audio: ${line}`,
    noSound: "Senza audio",
    channels: (count) => (count === 1 ? "mono" : count === 2 ? "stereo" : count === 6 ? "5.1" : `${n(count)} canali`),
    playback: {
      direct: "Si riproduce in Shoebox così com’è",
      convert: "Convertito per la riproduzione con i codec di Windows",
      unsupported: "Shoebox non può riprodurlo",
      missing: "A Windows manca il decodificatore",
    },
    file: "File",
    location: "Luogo",
    modified: "Modificato",
    addedOn: "Aggiunto",
    takenSource: {
      exifOriginal: "Dalla data EXIF della foto",
      exifDigitized: "Dalla data di digitalizzazione EXIF della foto",
      quickTimeCreationDate: "Dalla data di creazione QuickTime del video",
      quickTimeMovieHeader: "Dall’intestazione QuickTime del video",
      fileName: "Dal nome del file",
      fileModified: "Dalla data di ultima modifica del file",
      shoebox: "Tenuta da Shoebox",
    },
    rotateLeft: "Ruota a sinistra",
    rotateRight: "Ruota a destra",
    rotated: {
      done: (count) => pick(count, `${n(count)} foto ruotata`, `${n(count)} foto ruotate`, `${n(count)} di foto ruotate`),
      keptCount: (count) => ` · ${n(count)} ${one(count) ? "tenuta" : "tenute"} da Shoebox`,
      missingCount: (count) => ` · ${n(count)} ora non ${one(count) ? "disponibile" : "disponibili"}`,
      missing: (count) =>
        pick(
          count,
          "Non ruotata: il suo file ora non è disponibile",
          `Non ruotate: i file di ${n(count)} foto ora non sono disponibili`,
          `Non ruotate: i file di ${n(count)} di foto ora non sono disponibili`,
        ),
    },
    rotationKept: "Shoebox tiene la rotazione per sé: il file non può contenerla",
    changeTakenEllipsis: "Cambia la data di acquisizione…",
    takenChange: {
      title: "Cambia la data di acquisizione",
      summary: (count, when) => `${items(count)}, ora ${when}`,
      shift: "Spostali tutti",
      set: "Dai a tutti una data",
      modes: "Come cambiano le date",
      firstOne: (name) => `Il primo, ${name}`,
      now: (when) => `ora ${when}`,
      reallyTaken: "è stato acquisito in realtà il",
      at: "alle",
      dateOfFirst: "Data di acquisizione del primo",
      timeOfFirst: "Ora di acquisizione del primo",
      date: "Data",
      time: "Ora",
      dateTaken: "Data acquisizione",
      timeTaken: "Ora acquisizione",
      keepTimes: "Mantieni l’ora di ciascuno, e così il loro ordine",
      moves: (count, span) =>
        one(count)
          ? `Si sposta ${span}.`
          : `Ognuno dei ${n(count)} si sposta ${span}, e restano distanti come prima.`,
      nothingMoves: "È la data che ha ora: non si sposta niente.",
      later: (parts) => `${parts} dopo`,
      earlier: (parts) => `${parts} prima`,
      days: (count) => (one(count) ? `${n(count)} giorno` : `${n(count)} giorni`),
      hours: (count) => (one(count) ? `${n(count)} ora` : `${n(count)} ore`),
      minutes: (count) => (one(count) ? `${n(count)} minuto` : `${n(count)} minuti`),
      seconds: (count) => (one(count) ? `${n(count)} secondo` : `${n(count)} secondi`),
      item: "Elemento",
      nowColumn: "Ora",
      thenColumn: "Dopo",
      moreShifted: (count) => `e altri ${n(count)}, spostati allo stesso modo`,
      moreSet: (count) => `e altri ${n(count)}, tutti nello stesso giorno`,
      written: (count) =>
        one(count)
          ? "La nuova data viene scritta nel file, nell’EXIF di una foto o nella data di creazione di un video, e la sua data di modifica diventa oggi. Ripristina, nei dettagli, la riporta com’era."
          : `Le nuove date vengono scritte nei ${n(count)} file, nell’EXIF delle foto e nella data di creazione dei video, e la loro data di modifica diventa oggi. Ripristina, nei dettagli, le riporta com’erano.`,
      manyOfThem: (count) => `${n(count)} di questi`,
      kept: {
        raw: (names, count) =>
          one(count)
            ? `${names} è un file RAW, che Shoebox non modifica: tiene la data per sé.`
            : `${names} sono file RAW, che Shoebox non modifica: tiene le date per sé.`,
        format: (names, count) =>
          one(count)
            ? `${names} non ha una data che Shoebox possa scrivere: tiene la data per sé.`
            : `${names} non hanno una data che Shoebox possa scrivere: tiene le date per sé.`,
        noDateField: (names, count) =>
          one(count)
            ? `${names} non ha un campo data da scrivere: Shoebox tiene la data per sé.`
            : `${names} non hanno un campo data da scrivere: Shoebox tiene le date per sé.`,
        readOnly: (names, count) =>
          one(count)
            ? `${names} è di sola lettura: Shoebox tiene la data per sé.`
            : `${names} sono di sola lettura: Shoebox tiene le date per sé.`,
        offline: (names, count) =>
          one(count)
            ? `${names} è solo online, e Shoebox non lo scarica: tiene la data per sé.`
            : `${names} sono solo online, e Shoebox non li scarica: tiene le date per sé.`,
        failed: (names, count) =>
          one(count)
            ? `${names} non si è potuto scrivere perché era in uso: Shoebox tiene la data per sé.`
            : `${names} non si sono potuti scrivere perché erano in uso: Shoebox tiene le date per sé.`,
      },
      confirm: (count) => (one(count) ? "Cambia la data" : `Cambia ${n(count)} date`),
      moved: (count, day, written) =>
        `${items(count)} ${one(count) ? "spostato" : "spostati"} a ${day}` + (written > 0 ? ` · scritto in ${files(written)}` : ""),
      keptCount: (count) => ` · ${n(count)} tenuti da Shoebox`,
      undo: "Annulla",
      putBack: "Ripristina",
      putBackDone: (count) => (one(count) ? "Data ripristinata" : `${n(count)} date ripristinate`),
      putBackFailed: (count) =>
        one(count)
          ? "Non è stato possibile riscrivere la data nel file"
          : `Non è stato possibile riscrivere ${n(count)} date nei loro file`,
      change: "Cambia",
      writtenBy: "scritta da Shoebox",
      before: (when) => `Prima: ${when}`,
      writes: "Shoebox la scrive nel file. La sua data di modifica diventa oggi.",
      keptBecause: {
        raw: "Shoebox la tiene per sé: non modifica i file RAW.",
        format: "Shoebox la tiene per sé: il file non ha una data che possa scrivere.",
        noDateField: "Shoebox la tiene per sé: il file non ha un campo data da scrivere.",
        readOnly: "Shoebox la tiene per sé: il file è di sola lettura.",
        offline: "Shoebox la tiene per sé: il file è solo online.",
        failed: "Shoebox la tiene per sé: non è stato possibile scrivere il file.",
      },
      invalidDay: "Non è un giorno",
      invalidTime: "Non è un’ora",
    },
    calendar: {
      open: "Scegli dal calendario",
      previousMonth: "Mese precedente",
      nextMonth: "Mese successivo",
      previousYear: "Anno precedente",
      nextYear: "Anno successivo",
      chooseMonth: "Scegli un mese",
      today: "Oggi",
      typeIt: (example) => `Oppure scrivila, come ${example}`,
    },
    aboveSeaLevel: (height) => `${height} sul livello del mare`,
    belowSeaLevel: (depth) => `${depth} sotto il livello del mare`,
    openInMap: "Apri in una mappa",
    copyPath: "Copia il percorso",
    add: "Aggiungi",
    compass: { north: "N", south: "S", east: "E", west: "O" },
    detailsFailed: "Impossibile leggere i dettagli.",
    megapixels: (value) => `${value} MP`,

    albumCount: albums,
    albumsMatch: (count, query) =>
      pick(count, `${albums(count)} corrisponde a “${query}”`, `${albums(count)} corrispondono a “${query}”`),
    allAlbums: "Tutti",
    myAlbums: "I miei album",
    fromFolders: "Dalle cartelle",
    albumSort: { newest: "Più recenti prima", oldest: "Meno recenti prima", name: "Nome" },
    showAllAlbums: (count) => `Mostra tutti (${n(count)})`,
    fromFoldersNote:
      "Trovati da soli: uno per ogni cartella con foto o video, con il suo nome. Ognuno cambia con la sua cartella.",
    moreFor: (name) => `Altro per “${name}”`,
    rename: "Rinomina",
    deleteAlbum: "Elimina album",
    hideAlbum: "Nascondi album",
    showAlbumAgain: "Mostra di nuovo",
    showHidden: (count) => pick(count, `Mostra ${n(count)} album nascosto`, `Mostra ${n(count)} album nascosti`),
    hideHidden: "Nascondi gli album nascosti",
    hidden: "Nascosto",
    searchHelp: "La ricerca trova gli album per nome, cartella e date.",
    noOwnAlbumsTitle: "Ancora nessun album tuo",
    noOwnAlbumsText: "Seleziona foto e video nella cronologia, poi scegli Aggiungi all’album.",
    folderAlbumsOff: "Gli album dalle cartelle sono disattivati nelle Impostazioni.",
    noFolderAlbums: "Ancora nessuna cartella con foto o video.",
    albumMeta: (count, span) => (span ? `${items(count)} · ${span}` : items(count)),
    emptyAlbumTitle: "Questo album è vuoto",
    emptyAlbumText: "Seleziona foto e video nella cronologia, poi scegli Aggiungi all’album.",
    emptyFolderAlbumText: "Ora la cartella non contiene foto né video.",
    albumName: "Nome",
    create: "Crea",
    renameAlbum: "Rinomina album",
    save: "Salva",
    deleteAlbumQuestion: (name) => `Eliminare l’album “${name}”?`,
    deleteAlbumDetail: "Foto e video restano dove sono: viene eliminato solo l’album.",

    foldersTitle: "Cartelle",
    whereLabel: "Dove",
    folderSummary: (folderCount, itemCount, fileCount) =>
      f.list(
        [
          folderCount > 0 ? folders(folderCount) : null,
          itemCount > 0 ? items(itemCount) : null,
          fileCount > 0 ? files(fileCount) : null,
        ].filter((part): part is string => part !== null),
      ) || "Vuota",
    itemsAndFiles,
    folderTileMeta: (itemCount, fileCount, folderCount, span) => {
      const holds =
        itemCount + fileCount > 0 ? itemsAndFiles(itemCount, fileCount) : folderCount > 0 ? folders(folderCount) : "Vuota";
      return span ? `${holds} · ${span}` : holds;
    },
    emptyFolder: "Niente in questa cartella",
    noFoldersTitle: "Ancora nessuna cartella",
    noFoldersText: "Aggiungi una cartella, e Shoebox la mostra qui con tutto ciò che contiene.",
    selectFolder: (name) => `Seleziona ${name}`,
    deselectFolder: (name) => `Deseleziona ${name}`,
    expandFolder: (name) => `Mostra le cartelle in “${name}”`,
    collapseFolder: (name) => `Nascondi le cartelle in “${name}”`,
    resizeFolders: "Ridimensiona le cartelle",
    openInFolders: "Apri in Cartelle",
    newFolderInIt: "Nuova cartella al suo interno",
    removeFromLibrary: "Rimuovi dalla raccolta…",

    library: "Raccolta",
    libraryNote: "Le cartelle che Shoebox mostra, ognuna con tutte le sue sottocartelle.",
    folderIndexing: (fraction) => (fraction === null ? "Indicizzazione" : `Indicizzazione · ${f.percent(fraction)}`),
    folderMissing: "Non trovata",
    readItAgain: "Rileggila",
    libraryFolderMeta: (itemCount, fileCount, folderCount) => `${itemsAndFiles(itemCount, fileCount)} in ${folders(folderCount)}`,
    removeFolderQuestion: (path) => `Rimuovere ${path} dalla raccolta?`,
    removeFolderDetail: "I suoi file restano dove sono; Shoebox non li mostra più.",
    filesStay: "I suoi file restano dove sono.",
    phoneFoldersShown: "Anche ciò che invia un telefono è mostrato: le sue cartelle sono sotto Dal telefono.",
    remove: "Rimuovi",
    addFolder: "Aggiungi una cartella",
    noLibraryFolders: "Ancora nessuna cartella.",
    folderAlbumsSetting: "Album dalle cartelle",
    folderAlbumsDetail: "Ogni cartella con foto o video è un album a sé, con il suo nome.",
    watchFolders: "Controlla le cartelle",
    watchFoldersDetail: "File e cartelle nuovi, modificati o eliminati compaiono da soli.",
    pauseOnBattery: "Sospendi a batteria",
    pauseOnBatteryDetail: "L’indicizzazione attende che il PC sia collegato alla corrente.",
    thumbnails: "Miniature",
    thumbnailsNote: "Create in background, prima le più recenti, e conservate in un unico file.",
    forItems: (count) => `per ${items(count)}`,
    openTheFolder: "Apri la cartella",
    makeThemAgain: "Ricrea",
    convertedVideos: "Video convertiti",
    convertedVideosNote: (limit) =>
      `I video che la finestra non riproduce così come sono, Shoebox li converte una volta con i codec di Windows e li tiene qui, fino a ${limit}; quelli riprodotti meno di recente fanno posto. I file restano come sono.`,
    forVideos: (count) => `per ${n(count)} video`,
    deleteThem: "Eliminali",
    convertedDeleted: "I video convertiti sono stati eliminati. Vengono riconvertiti quando li riproduci.",
    appearance: "Aspetto",
    theme: "Tema",
    accent: "Colore principale",
    themes: {
      system: "Come Windows",
      graphite: "Grafite",
      onyx: "Onice",
      charcoal: "Antracite",
      midnight: "Mezzanotte",
      light: "Carta",
    },
    accents: {
      blue: "Blu",
      violet: "Viola",
      teal: "Verde acqua",
      lime: "Lime",
      amber: "Ambra",
      rose: "Rosa",
    },
    language: "Lingua",
    languageNote: "Le parole dell’app. Date e numeri seguono il formato regionale di Windows.",
    settingsTabs: {
      general: "Generale",
      library: "Raccolta",
      clicks: "Clic e selezione",
      phone: "Dal telefono",
      appearance: "Aspetto",
      storage: "Archiviazione",
    },
    readingTitle: "Lettura delle cartelle",
    readingNote: "Come Shoebox segue ciò che contengono.",
    arrivesTitle: "Dove arriva",
    receivingTitle: "Ricezione",
    receivingNote: "Quando Shoebox ascolta un telefono, e cosa chiede prima.",
    openFromPhonePage: "Apri la pagina Dal telefono",
    themeNote: "Foto e video si aprono sempre su nero, qualunque sia il tema.",
    accentNote: "Segna l’azione principale, ciò che è selezionato, la pagina in cui sei e lo stato attivo.",
    clicksTitle: "Clic e selezione",
    clicksNote: "Come funzionano un clic, una pressione e un trascinamento su foto, file e cartelle, ovunque in Shoebox.",
    clickPresets: { explorer: "Come in Esplora file", phone: "Come sul telefono", own: "Personalizzate" },
    clickPresetDetails: {
      explorer: "Un clic seleziona, un doppio clic apre, Ctrl + clic ne aggiunge un altro.",
      phone: "Un clic apre. Tenere premuto seleziona, e poi un clic ne aggiunge un altro.",
      own: "Ogni scelta come preferisci, per foto, file e cartelle separatamente.",
    },
    clickGroups: { clicking: "Clic su un riquadro", dragging: "Trascinamento", touch: "Su un touchscreen" },
    clickRows: {
      photoClick: {
        label: "Un clic su una foto o un video",
        detail: "Nella cronologia, in un album, nella ricerca e in Cartelle",
      },
      fileClick: { label: "Un clic su un altro file", detail: "Un PDF, un documento, musica, un archivio" },
      folderClick: { label: "Un clic su una cartella", detail: "Il riquadro di una sottocartella nella pagina Cartelle" },
      whileSelected: {
        label: "Un clic mentre qualcosa è selezionato",
        detail: "Quando uno è selezionato, il clic successivo",
      },
      pressAndHold: { label: "Tenere premuto", detail: "Il pulsante del mouse tenuto premuto su un riquadro" },
      holdTime: { label: "Per quanto tenere premuto", detail: "Prima che una pressione conti come tenuta" },
      rightClick: { label: "Clic destro", detail: "Su un riquadro" },
      circles: { label: "Il cerchio su ogni riquadro", detail: "Un clic lì ne aggiunge o ne toglie uno" },
      emptyClickClears: { label: "Un clic dove non c’è nulla", detail: "Annulla la selezione" },
      drag: { label: "Trascinare su una cartella", detail: "Un riquadro o una cartella dell’albero" },
      fromExplorer: { label: "Rilasciato da Esplora file", detail: "File e cartelle da fuori Shoebox, su ogni pagina" },
      toExplorer: { label: "Trascinato in Esplora file", detail: "Fuori dalla finestra, su una cartella o sul desktop" },
      dragKey: { label: "Il tasto che lo cambia", detail: "Tenuto premuto trascinando, o quando lascia la finestra" },
      tap: { label: "Un tocco", detail: "Con un dito o una penna" },
      touchHold: { label: "Tocca e tieni premuto", detail: "Un dito tenuto su un riquadro" },
    },
    clickOptions: {
      selectIt: "Lo seleziona",
      openIt: "Lo apre",
      selectOnly: "Seleziona solo quello",
      addOrTakeAway: "Aggiunge o toglie",
      stillOpens: "Apre comunque",
      openMenu: "Apre il menu",
      nothing: "Niente",
      short: "Breve",
      normal: "Normale",
      long: "Lungo",
      underPointer: "Sotto il puntatore",
      always: "Sempre",
      never: "Mai",
      moves: "Sposta",
      copies: "Copia",
      askEachTime: "Chiede ogni volta",
      copyIn: "Lo copia dentro",
      moveIn: "Lo sposta dentro",
      copyThere: "Lo copia lì",
      moveThere: "Lo sposta lì",
      ctrlShift: "Ctrl copia · Maiusc sposta",
      ctrl: "Ctrl",
      shift: "Maiusc",
      alt: "Alt",
    },
    clicksFixed:
      "Qualunque cosa sia impostata, un doppio clic apre, Ctrl + clic ne aggiunge o ne toglie uno, Maiusc + clic seleziona tutto ciò che sta in mezzo, Invio apre ciò che ha lo stato attivo e la barra spaziatrice lo seleziona. Quanto è rapido un doppio clic, lo decide Windows.",
    clicksOpen: (kinds, count) =>
      count >= 3
        ? "Un clic apre"
        : count <= 0
          ? "Un clic seleziona, un doppio clic apre"
          : `Un clic apre ${kinds} e seleziona il resto`,
    clickKinds: { photos: "foto e video", files: "altri file", folders: "cartelle" },
    clicksHold: { select: "tenere premuto seleziona", menu: "tenere premuto apre il menu" },
    clicksThen: { add: "poi un clic aggiunge", open: "un clic apre comunque" },
    tryIt: "Prova",
    tryNames: { alps: "Alpi.jpg", lake: "Lago.jpg", tickets: "Biglietti.pdf", trips: "Viaggi" },
    tryWays: {
      click: "Clic",
      doubleClick: "Doppio clic",
      ctrlClick: "Ctrl + clic",
      shiftClick: "Maiusc + clic",
      circle: "Il cerchio",
      hold: "Tenere premuto",
      rightClick: "Clic destro",
      tap: "Un tocco",
      touchHold: "Tocca e tieni premuto",
      key: "La tastiera",
      nothing: "Un clic dove non c’è nulla",
    },
    tryDid: {
      opensPhoto: (name) => `${name} si apre nel visualizzatore`,
      opensFile: (name) => `${name} si apre nel suo programma`,
      opensFolder: (name) => `si apre la cartella ${name}`,
      selected: (name) => `selezionato ${name}`,
      selectedOnly: (name) => `selezionato solo ${name}`,
      added: (name) => `aggiunto ${name}`,
      tookAway: (name) => `tolto ${name}`,
      range: "selezionato tutto ciò che sta in mezzo",
      menu: "si apre il menu di Shoebox",
      cleared: "ora non è selezionato nulla",
      kept: "la selezione resta",
    },
    sameAsWindows: "Come Windows",
    about: "Informazioni",
    version: (version) => `Shoebox ${version}`,
    openSourceLicenses: "Licenze open source",

    welcome: "Benvenuto in Shoebox",
    welcomeIntro:
      "Scegli le cartelle in cui si trovano le tue foto e i tuoi video. Shoebox le esamina tutte, con tutte le loro sottocartelle, e mostra i file dove sono: non ne sposta, rinomina o modifica nessuno.",
    oneDriveNote: "I file salvati solo online restano esclusi finché non sono su questo PC.",
    files,
    inFolders: (count) => `in ${folders(count)}`,
    counting: "Conteggio…",
    chooseAnotherFolder: "Scegli un’altra cartella…",
    makeFolderAlbums: "Crea un album per ogni cartella",
    makeFolderAlbumsDetail: "Ogni cartella con foto o video diventa un album, con il suo nome.",
    watchTheseFolders: "Controlla queste cartelle",
    watchTheseFoldersDetail: "Nuove foto, nuovi video e nuove cartelle compaiono da soli.",
    start: "Inizia",
    startSummary: (folderCount, fileCount) => `${folders(folderCount)} · circa ${files(fileCount)}`,
    chooseAtLeastOne: "Scegli almeno una cartella.",
    dataNote: (directory) =>
      `Shoebox conserva la raccolta e le miniature in ${directory}. L’indicizzazione avviene in background: puoi già sfogliare mentre lavora.`,

    // Dal telefono
    fromPhone: "Dal telefono",
    receivingState: { on: "In ricezione", off: "Spenta", failed: "Non è partita" },
    receive: "Ricevi",
    receiveSwitch: "Ricevi dal telefono",
    scanCode: "Inquadra questo codice con la fotocamera del telefono",
    scanCodeDetail:
      "Apre nel browser del telefono una pagina per inviare foto, video e qualsiasi altro file. Niente da installare.",
    qrCodeLabel: "Codice che apre la pagina di Shoebox sul telefono",
    sameNetwork: "Anche il telefono deve essere su questo Wi-Fi, oppure questo PC sull’hotspot del telefono.",
    sameWiredNetwork: "Anche il telefono deve essere sulla rete di questo PC, sul suo Wi-Fi.",
    networkKinds: { wifi: "Wi-Fi", ethernet: "Ethernet", other: "Rete" },
    publicNetwork: "Windows la considera pubblica",
    noNetwork:
      "Questo PC non è su nessuna rete che un telefono possa raggiungere. Collegalo all’hotspot del telefono o a un Wi-Fi.",
    cantConnect: "Il telefono non si collega?",
    onlyThisNetwork: "Solo i telefoni su questa rete possono inviare, e non vedono nulla di questo PC.",
    passwordOnce: "Il telefono chiede la password una volta sola.",
    offTitle: "Invia dal telefono a questo PC",
    offDetail:
      "Foto, video e qualsiasi altro file, direttamente dal browser del telefono e sul tuo Wi-Fi. Niente da installare, niente passa da internet.",
    turnOnReceiving: "Attiva la ricezione",
    receivingOn: "Ricezione attiva",
    showCode: "Mostra il codice",
    hideCode: "Nascondi il codice",
    helpTitle: "Se il telefono non si collega",
    helpNetworkTitle: "Una rete per entrambi",
    helpNetwork:
      "Il telefono sullo stesso Wi-Fi di questo PC, oppure questo PC sull’hotspot del telefono. Un Wi-Fi ospiti tiene separati i suoi dispositivi: usa quello principale.",
    helpFirewallTitle: "La domanda di Windows",
    helpFirewall:
      "La prima volta su una rete, Windows chiede se Shoebox può ricevere su di essa: scegli Consenti, anche per le reti pubbliche. L’hotspot di un telefono conta come una di queste.",
    helpAddressTitle: "Scrivi l’indirizzo",
    helpAddress: "Niente fotocamera, o il codice non si legge? Scrivi questo nel browser del telefono:",
    codeIsFor: "Il codice vale per",
    networkKindDetails: { wifi: "Wi-Fi", ethernet: "Cavo al router", other: "Rete" },
    done: "Fatto",
    devices: { iPhone: "iPhone", iPad: "iPad", android: "Telefono Android", other: "Un telefono" },
    phoneSending: (device, total) => `${device} sta inviando ${files(total)}`,
    sendingProgress: (done, total, bytes) => `${n(done)} di ${n(total)} · ${bytes}`,
    bytesOf: (done, total) => `${done} di ${total}`,
    timeLeft: (seconds) => {
      const minutes = Math.round(seconds / 60);
      return seconds < 60
        ? "meno di un minuto"
        : one(minutes)
          ? "circa 1 minuto"
          : `circa ${n(minutes)} minuti`;
    },
    arrived: "Arrivato",
    waiting: "In attesa",
    alreadyThere: "Già su questo PC",
    moreToCome: (count) => (one(count) ? `ancora ${files(count)} in arrivo` : `ancora ${files(count)} in arrivo`),
    sendingNoteFiles: (folder) =>
      `I file vanno in ${folder} e compaiono in Cartelle. La pagina sul telefono deve restare aperta finché non ha finito.`,
    sendingNotePhotos:
      "Foto e video compaiono nella cronologia man mano che arrivano. La pagina sul telefono deve restare aperta finché non ha finito.",
    arrivals: "Arrivi",
    thisWeek: "questa settimana",
    photoCount: (count) => pick(count, `${n(count)} foto`, `${n(count)} foto`, `${n(count)} di foto`),
    videoCount: (count) => pick(count, `${n(count)} video`, `${n(count)} video`, `${n(count)} di video`),
    fileCount: files,
    more: (count) => `+${n(count)}`,
    showInTimeline: "Mostra nella cronologia",
    open: "Apri",
    nothingArrived: "Questa settimana non è arrivato nulla. Ciò che il telefono invia compare qui man mano che arriva.",
    arrivalsNote:
      "Ciò che è arrivato questa settimana. Un file eliminato su questo PC sparisce anche da questo elenco. Tutto il resto rimane nella cronologia e in Cartelle.",
    receivedThisWeek: (count) =>
      count === 0
        ? "Ancora niente ricevuto"
        : pick(count, `${files(count)} ricevuto questa settimana`, `${files(count)} ricevuti questa settimana`),
    changeFolder: "Cambia…",
    receiveFailures: {
      portInUse: (port) =>
        `Un altro programma, o un secondo Shoebox, usa la porta ${port}. Chiudilo, poi riattiva la ricezione.`,
      folder: "Una cartella per ciò che arriva non può essere creata o scritta. Scegline un’altra nelle Impostazioni.",
      other: "La ricezione non è partita. Riattivala.",
    },
    receiveFolders: "Ciò che un telefono invia arriva in queste due cartelle, entrambe nella raccolta: la pagina Cartelle le mostra.",
    photosAndVideos: "Foto e video",
    everythingElse: "Tutto il resto",
    receiveAtStart: "Ricevi dal telefono all’avvio",
    receiveAtStartDetail: "Altrimenti accendi la ricezione nella pagina Dal telefono.",
    askPassword: "Chiedi una password",
    askPasswordDetail: "Il telefono la chiede una volta, prima di inviare. Serve su un Wi-Fi che condividi con altri.",
    password: "Password",
    newPassword: "Nuova password",
    passwordSet: "È impostata una password. Scrivine una nuova per cambiarla.",
    showPassword: "Mostra",
    hidePassword: "Nascondi",
    savePassword: "Salva",
    passwordSaved: "Ora i telefoni danno questa password una volta.",
    passwordRemoved: "Ora i telefoni inviano senza password.",
    windowCard: "Finestra",
    windowNote: "Quando Shoebox è attivo e cosa fa quando chiudi la sua finestra.",
    stayInTray: "Resta nell’area di notifica",
    stayInTrayDetail: "Chiudendo la finestra, Shoebox continua a ricevere e a seguire le cartelle. Lo chiudi dalla sua icona.",
    closeHintTitle: "Shoebox resta nell’area di notifica",
    closeHintDetail:
      "Continua a ricevere dal tuo telefono e a seguire le tue cartelle. La sua icona e il menu Start riaprono la finestra; Esci da Shoebox, sulla sua icona, lo chiude.",
    closeHintOk: "OK",
    startWithWindows: "Avvia con Windows",
    startWithWindowsDetail:
      "All’accesso Shoebox si avvia nell’area di notifica, senza finestra, e tiene aggiornate le cartelle. Windows lo elenca in Impostazioni > App > Avvio.",
    closeHintStartWithWindows: "Avvia Shoebox anche con Windows",
    quitShoebox: "Esci da Shoebox",

    // File
    fileKinds: {
      photo: "Foto",
      video: "Video",
      pdf: "PDF",
      document: "Documento",
      spreadsheet: "Foglio di calcolo",
      presentation: "Presentazione",
      audio: "Audio",
      archive: "Archivio",
      program: "Programma",
      other: "File",
    },
    fileTypes: {
      doc: "Documento di Word",
      docx: "Documento di Word",
      odt: "Documento",
      txt: "Testo",
      md: "Testo",
      rtf: "Testo RTF",
      xls: "Cartella di lavoro di Excel",
      xlsx: "Cartella di lavoro di Excel",
      csv: "Tabella",
      ppt: "Presentazione di PowerPoint",
      pptx: "Presentazione di PowerPoint",
      zip: "Archivio ZIP",
      rar: "Archivio RAR",
      "7z": "Archivio 7-Zip",
      vcf: "Scheda contatto",
      ics: "Evento di calendario",
      gpx: "Traccia GPS",
      kml: "Mappa",
      epub: "E-book",
      exe: "Programma",
      msi: "Programma di installazione",
      apk: "App Android",
    },
    otherFileType: (extension) => `File ${extension}`,
    fileFacts: (kind, size) => `${kind} · ${size}`,
    addedWhen: (when, folder) => `Aggiunto ${when} · ${folder}`,

    // Ricerca
    search: "Cerca",
    searchPlaceholder: "Cerca album, foto, video e file",
    searchKinds: { all: "Tutto", albums: "Album", photos: "Foto", videos: "Video", files: "File" },
    recentSearches: "Recenti",
    goTo: "Vai a",
    searchBy: "Cerca per",
    filters: "Filtri",
    thisMonth: "Questo mese",
    aYearAgo: "Un anno fa",
    periodCount: (period, count) => `${period} · ${items(count)}`,
    itemCount: items,
    searchByName: "Un nome o una cartella",
    searchByDate: "Un giorno, un mese o un anno",
    searchByCamera: "Una fotocamera",
    searchByKind: "Un tipo",
    kindWords: { photos: "foto", videos: "video", files: "file", albums: "album" },
    searchFooter: (itemCount, albumCount, fileCount) =>
      `Cerca tra ${items(itemCount)}, ${albums(albumCount)} e ${files(fileCount)} su questo PC. Nulla esce da qui.`,
    keyChoose: "scegli",
    keyOpen: "apri",
    keyOpenInProgram: "apri nel suo programma",
    keyAddFilter: "aggiungi come filtro",
    keyRemoveFilter: "togli l’ultimo filtro",
    anyPage: "Ctrl K, da qualsiasi pagina",
    albumsSection: "Album",
    itemsSection: "Foto e video",
    filesSection: "File",
    showAllResults: "Mostra tutti i risultati",
    showAllCount: (count) => `Mostra tutti i ${n(count)}`,
    nothingFound: (query) => `Nessun risultato per «${query}»`,
    nothingFoundDetail: "Prova con meno parole, un’altra grafia o un filtro in meno.",
    onlyExtension: (extension) => `Solo file ${extension}`,
    takenIn: (period) => `scattati a ${period}`,
    removeFilter: (filter) => `Togli il filtro ${filter}`,
    searchResults: "Risultati della ricerca",
    resultCount: (count) => pick(count, `${n(count)} risultato`, `${n(count)} risultati`, `${n(count)} di risultati`),
    resultsNote:
      "La ricerca guarda nomi, cartelle, date, fotocamere e tipi, solo su questo PC. Il cerchio di un giorno seleziona l’intero giorno, come nella cronologia.",
    inAlbumsFound: "dal più recente",
    backToSearch: "Indietro",
  };
}
