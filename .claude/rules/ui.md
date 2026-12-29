---
paths:
  - "ui/**"
---

# The UI

- React 19 and TypeScript 7 (strict), built by Vite and linted by oxlint (`.oxlintrc.json`): `npm run lint`,
  `npm run typecheck`, `npm test` and `npm run build` in `ui/` are clean before a change is done.
- The UI reaches the app only through `src/api/backend.ts`: `tauriBackend.ts` in the window, `mock.ts` (over
  `mockLibrary.ts`) in a browser and in the tests. A new method is answered in both, and in `app/src/commands.rs`;
  `src/api/types.ts` mirrors `core/src/model.rs` field for field.
- Every word comes from `src/i18n/`: `en.ts` is the source, `de.ts` and `it.ts` are typed by it, and a new string
  lands in all three in the same change. A string with a number is a function that picks its plural; dates and numbers
  go through `src/i18n/format.ts` (`Intl`, in the language and Windows' region), never by hand. German says *Sie*,
  Italian *tu*, and both keep Windows' own names (`docs/ui.md`, *Words*).
- Colours come from the tokens of `src/styles/tokens.css` (`docs/ui.md`, *Themes and accents*); the accent marks only
  the primary action, the selection, the active page and focus.
- No pop-up the browser draws (`select`, date pickers): the UI's own menus and popovers (`src/components/`), and for
  a date `DateField` (`src/taken/DateField.tsx`: typed in the region's order, or chosen on its own calendar). An icon
  button names itself with `aria-label` and a `title`, except in the slideshow, which draws its own labels
  (`data-tip`). A header's named actions (`btn-collapsible`) become icons where
  their names do not fit, as `useCompactActions` in `TimelineView.tsx` measures (`data-compact`); where even then the
  bar is short, the menus Show and Sort (`btn-iconed`) keep their icons alone (`data-compact="more"`): a new action
  needs no width of its own, and a title that shortens itself marks its parts `data-fit`.
- Full screen is the window's, through `useFullscreen` (`src/state/fullscreen.tsx`), never the DOM's
  `requestFullscreen`, which fills only the WebView. Esc leaves it first, unless a dialog, a popover or the slideshow is
  open: those close themselves. On Windows the page stops a pixel short of the screen's bottom edge there
  (`keep_page_short_of_the_screen` in `app/src/lib.rs`): over a page that fills the screen, AMD's drivers freeze the
  pointer.
- A video plays as it is where the WebView's `canPlayType` takes the type the core gives (`src/viewer/playback.ts`),
  converted where it does not and the core says Windows decodes it, else the viewer says what Windows lacks: the
  decision is `decidePlayback`, a pure function, and the player `useVideoPlayer` with `VideoPlayer.tsx`. A frame is
  drawn from a `<video>` of its own with `crossOrigin` (`src/viewer/frame.ts`), never the one on the screen. jsdom
  plays nothing and lays nothing out: the player's tests stub `canPlayType`, the stage's size and `captureFrame`.
- A photo rotated in the viewer (`src/viewer/useRotation.ts`) is turned by CSS until the turned file's picture has
  loaded; the core gives every picture turned as it is to be shown (`viewable` is false where the WebView would not turn
  the original itself), so nothing else in the UI turns one. An address of a thumbnail or a photo's original carries the
  item's stamp, or the WebView shows the picture it holds of the file before.
- Layout runs in WebView2 on Windows and in WebKitGTK on Linux: check what WebKit does differently (a block's margin
  carried over a column break, animation frames that stop in a hidden window) as well as Chromium.
- The timeline is laid out by `src/layout/justified.ts` from the items' aspect ratios and only the rows near the
  viewport are in the page: keep it so at 100,000 items.
- The phone's page is a build of its own (`vite.phone.config.ts`, entry `phone/index.html`, code in `src/phone/`), with
  its own dictionaries (`src/phone/words.ts`, by the phone's language) and Uppy as in Share; `npm run build` makes both
  and writes what each holds of npm to `dist-packages/`, which the license list reads. It runs over plain HTTP on a home
  network: no service worker, no wake lock, no `crypto.randomUUID`.
- Tests sit beside the code (`*.test.ts`, `*.test.tsx`); `App.test.tsx` drives whole screens on the mock. The mock takes
  `?lang=de|it`, `?firstRun=1`, `?tick=0`, `?theme=` and `?accent=` for looking at a screen by hand, and
  `scripts/screenshots.mjs` captures the key screens.
- The search window (`src/search/SearchPalette.tsx`) is the app's, over any page (Ctrl K is caught once, in `App.tsx`);
  what words could mean beyond a name is read in the UI's language by `src/search/query.ts` and handed to the core as
  filters. Its page of results reuses `TimelineView` (`search`, a fixed `show`, `openItem`).
- The page From phone groups what arrived into deliveries (`src/receive/deliveries.ts`) and asks for the status again
  when it opens: with the folders not watched, nothing else tells it what was deleted meanwhile.
- One selection holds items by their ids and files that are no photo or video by their keys (`fileKey`, the id made
  negative), and on the page Folders the subfolders in a set of their own; `operandsOf` turns them into the core's
  `Selection`. The viewer and the slideshow go through items alone (`order`), a range and Ctrl+A through everything
  shown (`selectable`). The operations and their dialogs are `src/folders/Operations.tsx` (`useOperations`), wherever
  they are offered.
- Drag and drop, on every page, is the pointer's (`src/folders/drag.tsx`, `DragProvider` around the pages), never the
  browser's: on Windows the window takes the drag and drop of files from Explorer (`onExplorerDrag`, with the keys the
  app reads from Windows, then `copyDropped` or `moveDropped` by the folder's id, or a menu that asks), and a drag that
  leaves the window goes on as Windows' own into Explorer (`dragOut`, its effect decided as it leaves, `canDragOut`).
  What each drag does is one pure decision in `src/clicks/clicks.ts` (`dragAct`, `dropAct`, `outAct`) from the
  settings and the key set (`dragKey`). A drop element names its folder (`data-drop-folder`, `data-drop-place`), a page
  tells the drag the rest (`useDropPage`: a closed folder that opens, the folder a page stands for), and a drag resting
  on `data-drop-open` (Folders in the sidebar) opens the page Folders; the drag's state is a small store, so that only
  the ghost follows the pointer. Copies and moves run as transfers
  (`src/folders/transfers.tsx`): the card at the bottom follows them by id and stops them.
- A tile goes as Settings › *Clicks and selection* says (`settings.clicks`), Explorer's way by default: a tile tells
  what was done to it (`tileEvents` in `src/timeline/Cells.tsx`: a click, a double-click, Enter, Space, a press, a
  right-click, the menu key) and the view decides by `src/clicks/clicks.ts`, one pure decision that Settings' *Try it*
  shares, so a new tile or a new way to click goes through both. Ctrl, Shift, the double-click, Enter and Space stay as
  they are whatever is set. A double-click counts only where both of its clicks were (`countsHere`,
  `src/components/doubleClick.ts`): a second click on what the first one opened does nothing. A press held is
  `holdPress` (`src/clicks/press.ts`), which swallows the click its release makes. Shoebox's menu is
  `src/components/ContextMenu.tsx`; a tile's entries are made in `TimelineView.tsx`, a folder's in
  `src/folders/folderMenu.tsx`; the browser's own menu shows only in fields and in `.selectable` text (`App.tsx`).
- A day's files follow its items as tiles of one size (`cellFor`), their padding reaching into the margin so that
  previews line up with the photos, each kind under a subtitle where the day holds more than one: the layout
  (`layoutTimeline`) places them, the grid (`TimelineGrid.tsx`, `Cells.tsx`) only draws what it is given.
- The page Duplicates (`src/pages/DuplicatesPage.tsx`) keeps the user's choices by group (`keptOf`, the one suggested
  until one chooses, at least one kept) and hands the core the members to keep and to recycle; the core merges the
  albums. The mock's groups are `src/api/mockDuplicates.ts`, made from the stand-in photos items share.
