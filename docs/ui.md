# The UI

What Shoebox shows and how it behaves, as decided from the mockups and built in `ui/`. The mockups are on a Design
canvas, [Shoebox app mockups](https://claude.ai/artifact/TCgcnp7jcrReMvxND62YEh), private to its owner, the screens as
built on its page [Final](https://claude.ai/artifact/TCgcnp7jcrReMvxND62YEh#page-final); the timeline plays as a
prototype ([play it](https://claude.ai/artifact/TCgcnp7jcrReMvxND62YEh#play-Main)). Mockups are drafts and stay out of
the repository; what was decided is written down here.

## Screens

- **Timeline**, the home page. Months with their days, newest first; each day a heading (*Saturday, 28 November · 9
  items*) and its items in justified rows. Grouped by month, for an overview, each month has one heading with its circle
  and count (*November 2026 · 72 items*) and all its days' items run on in the same rows, without a heading or a
  half-empty row for each day. The top bar has the title and the count (*1,947 items and 13 files*), *Slideshow*,
  *Show*, the sort (with *Group by*) and the thumbnail size; a year scrubber runs down the right edge. A video shows its
  length on its thumbnail. *Show* is a menu of what the timeline shows, each with how many there are (those with none
  left out): *Photos and videos* (the first), *Photos*, *Videos*; *Documents* (PDFs, documents, spreadsheets,
  presentations), *Audio*, *Archives*, *Other*; and *Everything*, with the note *Everything, sorted by Date added, is
  what came lately*. A day then lists its other files after its photos and videos (*9 items, 2 files*), as tiles of one
  size whose previews line up with the photos: the file's first page where Windows draws one, else its kind's icon, its
  name on up to two lines, *PDF · 180 KB · 09:10* and the folder it is in (*Photos › 2026 › 2026-11 Alps weekend*), a
  click on which shows it in Folders. Where a day holds more than one kind, each comes under a subtitle (*Photos and
  videos*, *Documents*, *Audio*, *Archives*, *Other*). A file goes by its date modified when the sort is by the date
  taken. Sorted by name or size, items and files share one grid of such tiles, each named. An album and a search show
  photos and videos alone, and *Show* offers only those.
- **Sidebar**: *Search* (Ctrl K), Timeline (with how many items), Albums, Folders, Duplicates, From phone (with a green
  dot while Shoebox receives), the recent albums, how far the library is, then Settings and *Collapse* (Ctrl B). While
  Shoebox indexes, a card says *Indexing* (or *Making thumbnails*, *Looking for duplicates*, or *Paused*) with a pause
  button, *Indexed · 1,532 of 2,010 files* and *Thumbnails · 1,240 of 1,953*, each with a bar, and the folder being
  read; up to date, *Up to date · 2,010 files in 4 folders · Watching for new files*. *Collapse* narrows the sidebar to
  a rail of icons, each named beside it under the pointer, the progress a ring whose tooltip says it; the rail is kept
  for the next start.
- **The search window**, centered over any page, opened by Ctrl K or *Search*: *Search albums, photos, videos and
  files*, the chips *All · Albums · Photos · Videos · Files* with how many each finds, then the results on the left and,
  on the right, the one chosen: an album's cover, an item's picture, date and facts with *Play* (or *Open*) and *Show in
  the timeline*, a file's first page with *Open*, *Show in Folders* and *Copy to…*. Opened empty, it offers *Recent*,
  *Go to* (*This month*, *A year ago*, *Videos*, each with its count, and *Files*, the timeline showing *Everything*)
  and *Search by* with examples from the library (a name or a folder, a day, a month or a year, a camera, a kind), and
  says how much it searches, on this PC alone. Typing finds albums (*Albums · 2*, the match marked), photos and videos
  by day (the latest 24) and files (*Boarding pass.pdf · PDF · 230 KB · Downloads › From phone*); what the words could
  mean beyond a name comes first under *Filters* (*November 2026 · 72 items*, *PDF · Only PDF files*, *iPhone 15 Pro ·
  842 items*, *Videos*), and Tab adds it as a filter before the text, which Backspace takes off again. ↑ ↓ choose, Enter
  opens (a file in its own program, an item in the page of results with the viewer on it), Esc closes; *Show all
  results* (Ctrl Enter) opens the page.
- **Search results**: the search as the title (a click changes it in the window), *240 results*, the chips, the albums
  found as cards, the first files found with *Open* and *Show in Folders* (*Show all 7*), then *Photos and videos · 236
  · newest first* as a timeline of its own, with circles, selection, slideshow and viewer. A search that finds nothing
  says so and suggests fewer words.
- **A selection** turns the top bar into the selection's: ✕, *9 selected · from Saturday, 28 November*, then, for photos
  and videos alone, *Add to album* and *Slideshow* (and *Remove from album* on an album of one's own), then *Copy to…*,
  *Move to…*, *Rename…* (for one), *Move to the Recycle Bin* and ⋯ with *Show in Folders* (not on the page Folders) and
  *Show in Explorer*, which show the first, and *Rotate left*, *Rotate right* and *Change the date taken…*. *Add to
  album* opens a popover: *Find or name an album*, then *New album* (named after the day when one day is selected, after
  the month when a whole month is, *November 2026*, which the top bar names too, *72 selected · from November 2026*, or
  after what was typed), then the user's own albums, the most recently changed first. Albums from folders are not
  offered: they follow their folder, and *Copy to…* or *Move to…* puts items into one. Adding confirms in a toast with
  *Open album*. *Copy to…* and *Move to…* ask where (*Move 9 items and 2 files to*): the library folders and every
  folder in them as a tree to open, a folder moved neither into itself nor below it, *Another folder…* for the system's
  picker, and *A name taken there gets a number: nothing is replaced*; then a toast says what was done, *Moved 9 items
  to D:\Photos\Sorted* (or *2 of 3*), with how many were there already or could not be moved, and, for a folder outside
  the library, that Shoebox no longer shows them. *Rename…* edits the name before the ending (*Boarding pass* | *.pdf*),
  refusing a name Windows does not take or another there has. *Move to the Recycle Bin* asks first (*Move 2 items and 1
  folder to the Recycle Bin?*, a folder going with everything in it). Where the actions' names do not fit beside the
  count (a narrow window, a long language), they become icons named in their tooltips, and where even then the bar is
  short, *Show* and the sort keep their icons alone: measured rather than at a fixed width, so that German fits a window
  of 960 px.
- **Sort and show**: Date taken (from the item's own data), Date modified, Date added, Name, File size, in the order the
  field suggests: *Newest first* or *Oldest first* for the dates, *A to Z* or *Z to A* for the name (which starts at A),
  *Largest first* or *Smallest first* for the size (which starts at the largest). The dates group the timeline into
  days, or into months under *Group by* (*Day* or *Month*, below the order in the same menu, kept as a setting and used
  by albums too); name and size show one grid, and *Group by* waits, greyed, for a date. Switching between days and
  months keeps the item at the top where it was.
- **Viewer**, always on black. The top bar has the way back, the file name, the date and the item's place in its day (*4
  of 9*), for a photo *Rotate left* and *Rotate right*, *Add to album*, *Slideshow* (from this item on), *Open in the
  default app*, *Move to the Recycle Bin*, ⋯ (*Copy to…*, *Move to…*, *Rename…*, *Change the date taken…*, *Show in
  Folders*, *Show in Explorer*), *Full screen* and *Details*. Arrows to either side; the day's items in a strip below, a
  thumbnail that could not be made marked quietly in its place. *Details*: Taken (with where the date comes from),
  Camera, File (with *Show in Explorer* and *Copy path*), Location (with *Open in a map*, which opens OpenStreetMap in
  the system's browser), Albums (the album of its folder and the user's own it is in), Modified and Added. Where the
  date comes from is marked in a neutral tone, not the accent. A video has the player's controls in place of the strip,
  and its details a *Video* section: its length, size and frames a second; its codec, HDR and bit rate; its sound; and
  how Shoebox plays it (*Plays in Shoebox as it is*, *Converted for playback with Windows' codecs*, *Windows lacks its
  decoder*). In full screen the item fills the screen, and the bars float over it and fade away with the arrows while
  the mouse rests.
- **Rotating photos** (`architecture.md`, *Rotating photos*): a quarter turn at each press, in the viewer (its two
  buttons, R and Shift+R) or for the photos selected (⋯ and Shoebox's menu; the videos among them stay as they are, and
  all stay selected). In the viewer the photo turns at once, by a short move, and Shoebox saves it without asking; a
  selection's toast counts, *Rotated 8 photos*, with *· 2 kept by Shoebox* and *· 1 not there now* where that is so.
  Where the file cannot take the rotation, a toast in the viewer and a line under File in the details say *Shoebox keeps
  the rotation for itself: the file can’t take it*. Videos offer no rotation.
- **The date taken, changed.** In the details, Taken has *Change*, which turns it into a date field and a time field in
  place, with a line on what happens (*Shoebox writes it into the file. Its date modified becomes today.*, or why Shoebox
  keeps it for itself) and *Save* and *Cancel*. A date changed since shows *· written by Shoebox* or, as its source,
  *Kept by Shoebox* with why, then *Before: 28 Nov 2026, 14:03* and *Put back*, which undoes the last change.
  For many, *Change the date taken…* (in the selection bar's ⋯, a tile's menu and the viewer's ⋯) opens a dialog: *9
  items, now Saturday 28 November, 08:12 – 19:40*, then two ways: *Shift them all* (*The first of them, IMG_0931.jpg,
  was really taken on* a date *at* a time; *Each of the 9 moves 1 day later, and they stay as far apart as they were.*)
  or *Give them one date* (a date, and a time greyed while *Keep each one's time of day, and so their order* is on).
  Below, the first four as *Now* and *Then*, *and 5 more…*, and which files keep their date in Shoebox and why (a RAW
  file, a format with no date to write, read-only, online only). The primary button counts: *Change 9 dates*. The toast
  says *Moved 9 items to Sunday 29 November · written into 9 files* (*· 2 kept by Shoebox*) with *Undo*.
- **A date field** is a text field in the order of Windows' region (*28/11/2026*, *28.11.2026*, *11/28/2026*) with a
  calendar button beside it: the app's own calendar, Monday first, a month of days (a click on its title shows the
  year's months), *Previous month* and *Next month*, *Today*, and *Or type it, as 28/11/2026*. A day that is no day,
  or outside the years a photo can be from, is said under the field and nothing is changed.
- **The video player**: the track across the bottom, with what is read ahead and, under the pointer, the frame there
  and its time; below it *Back 10 seconds*, *Play*, *Forward 10 seconds*, the time (*0:12 / 0:42*, or the time left,
  *−0:30*, at a click, which is kept), and on the right *Speed* (a menu of 0.25× to 2×, *Normal* checked), *Repeat*,
  *Save this frame as a photo* (a new JPEG beside the video, which a toast names), the sound with its slider (the
  volume and the mute are settings), *Keyboard shortcuts* and *Full screen*. Speed and repeat hold while the viewer is
  open. A video the WebView does not play shows its preview, dimmed, under *Preparing for playback…* with its percent,
  a bar, what it is and that the file stays as it is, and *Open in the default app*; then it plays. One Windows cannot
  decode says so: *Windows can't play this video yet*, what it is and which of Microsoft's extensions plays it, with
  *Get them in the Microsoft Store* (*Open Settings* for a Windows N's Media Feature Pack) and *Open in the default
  app*.
- **Full screen** is the window's, and the same everywhere: F11 or the viewer's button fill the screen with Shoebox and
  give it its size back, a slideshow plays in it, and Esc leaves it before it closes anything else.
- **Slideshow**, from the top bar of the timeline or an album (all their items, as sorted and shown), from a selection
  (the items selected) or from the viewer (from the item shown on). It plays full screen on black: each photo for the
  seconds chosen from when it is there, each video to its end with its sound, the next fading in over the one before,
  and from the end at the start again. While the mouse moves, a bar at the bottom shows the item's place and date,
  back, pause, forward, the seconds per photo (3, 5, 10 or 20, 5 at first), *Shuffle* and *End the slideshow*; the
  seconds and shuffle are kept for the next one. An item that cannot be shown at all is named a moment and passed,
  never shown as a broken picture. The screen stays on while it plays; ending it gives the window its size back, and
  the viewer, where it started there, comes back at the item on screen.
- **Albums**: *All*, *My albums* and *From folders*, newest first, with *New album*. *My albums* are those made in
  Shoebox; *All* shows their first row and *Show all*. *From folders* are found by themselves (`architecture.md`, *Albums*),
  grouped under their parent folder (*D:\Photos\2026 · 10 albums*), each cover marked *Folder*. A card has the cover,
  the name, the items and the span. An album only lists items: the files stay where they are, and deleting an album of
  one's own keeps every file. A search that finds nothing says so and offers *Clear the search*. The sort menu offers
  Newest first, Oldest first and Name. Hidden albums from folders come back through *Show 3 hidden albums* at the end
  of *From folders*.
- **First start**: *Welcome to Shoebox*, in Windows' language, with *English | Deutsch | Italiano* to switch; the
  folders to show (Pictures, Videos, OneDrive's Pictures and any other, known folders by Windows' names for them), each
  with its files and folders counted through all its subfolders; *Make an album of each folder* and *Watch these
  folders*, both on; *Start*. Browsing starts at once while indexing runs. Beside them, a mosaic of horizons drawn in
  the theme's colours: the app has no photos of the user's yet, and ships none.
- **Folders**: the library folders and every folder in them as a tree on the left (*Folders*), each with how many items
  and files it holds itself, those on the way to the folder shown open, and *Add a folder* below. The line between the
  tree and the folder shown moves, as in Explorer, so that long names show in full: 9 px wide to the pointer, which
  becomes ↔ over it, drawn 3 px in the text's grey while pointed at or dragged and in the accent when focused; from 200
  px to the widest that leaves the folder shown 480 px. A double-click makes the tree just wide enough for its widest
  name shown, the next one gives it back its default width; Tab reaches it (*Resize the folders*), the arrow keys move
  it 16 px, Home and End to its ends. This PC remembers the width; a window too small for it narrows the tree for the
  time being. A folder's menu (a right-click on its row, the menu key, or its ⋯) offers *Open*, *New folder in it*,
  *Show in Explorer*, *Copy to…*, *Move to…*, *Rename…*, *Copy path* and *Move to the Recycle Bin*; a library folder's
  *Open*, *New folder in it*, *Show in Explorer*, *Copy path* and *Remove from the library…*, which asks first. Beside
  the tree the folder chosen: where it is (*Photos › 2026 › 2026-11 Alps weekend*, each step a way back up) with what it
  holds (*2 folders, 9 items and 2 files*), *New folder*, *Show in Explorer*, the sort and the size; its subfolders as
  tiles, each as an album's card: its newest photo or video (that of its album from a folder; with none of its own, the
  newest of the folders below) with a folder's mark in its corner, else the folder's icon, its name, and what it holds
  with the span of its dates taken (*Camera Roll · 963 items · 2023 – 2026*, or with nothing of its own its folders,
  *2026 · 10 folders · Feb – Nov 2026*), which a click selects and a double-click opens, unless *Clicks and selection*
  says otherwise; then its photos, videos
  and other files as the timeline shows a day, all of them. The selection holds subfolders too, with the same bar. *Show
  in Folders*, from the timeline, the viewer, the search or From phone, opens the folder with what it showed selected
  and in view. A folder with nothing in it says *Nothing in this folder*. What is selected, a tile pressed, or a
  folder's row in the tree, dragged onto a folder (a row of the tree, a subfolder's tile, or the folder shown) moves
  there, as in Explorer; with Ctrl it is copied and with Shift moved. Set to *Copies* a drag copies; set to *Asks each
  time*, a menu where it is dropped asks: *Saved Pictures into Videos*, *Move here* (in bold), *Copy here*, *Cancel*.
  *The key that changes it* may instead be one key, Ctrl, Shift or Alt, that does the other of what is set (asking stays
  asking), for every drag below too. Beside the pointer go its thumbnails with how many, and what a drop does: *Move to
  Trips* (*Ctrl: copy instead*), *Copy to Trips* (*Shift: move instead*), *Move or copy to Trips* (*Ctrl: copy · Shift:
  move*), with the key held *Without Ctrl: move*, *A folder cannot go into itself*, *Already here*, or *Onto a folder in
  the tree, or a folder's tile*; the folder under it is marked in the accent. Held over a closed folder of the tree for
  a moment, it opens; near the edge of the tree or the grid, they scroll; Esc cancels. A library folder is not dragged.
- **Dragging with Explorer**, on every page (the timeline, albums, the search's results and Folders). A tile, or what is
  selected, dragged out of the window goes on as Windows' own drag (on Windows; elsewhere it stays in the window), with
  Windows' picture of it: Explorer copies it into the folder or onto the desktop where it is dropped, or moves it there,
  as *Dragged to Explorer* says (*Moves it there* by default) and as the key set says, held as it leaves the window
  (*Out of the window: move to Explorer*, *Ctrl: copy instead*): decided then, so that Explorer's own keys do not
  change it. Explorer does the copy or the move, with its own progress and its own question where a name is taken;
  watching the folders shows the library what changed. Files and folders dragged from Explorer onto a folder are moved
  in (*Move to Screenshots*, then *Moved what you dropped to …*, by default), copied in (*Copied what you dropped to …*),
  or a menu asks, as *Dropped from Explorer* says and as the key set says, held when they are dropped (the window reads it from
  Windows). On a page without folders a folder's album takes them into its folder; elsewhere they are dropped anywhere
  (*Drop it, then choose the folder to move it into*) and a menu asks *Into which folder?* among the library folders.
  Held over *Folders* in the sidebar for a moment (*Hold here to open Folders*), a drag from any page, Shoebox's or
  Explorer's, opens the page Folders, to drop it on a folder there.
- **Shoebox's menu**, at the pointer: a right-click on a tile (unless set to select), the menu key or Shift+F10, a press
  held or a finger held where set so. It is for the tile, which it selects alone first unless it is selected, or for all
  that is selected with it, as in Explorer. For a photo or a video: *Open* (in bold, with *Enter*), *Slideshow from
  here*, *Open in the default app*, *Add to album ›* (the picker beside it), *Show in Folders* (on the page Folders
  *Show in the timeline*), *Show in Explorer*, for a photo *Rotate left* and *Rotate right*, *Change the date taken…*,
  *Copy to…*, *Move to…*, *Rename…* (*F2*), *Copy path* (*Ctrl+Shift+C*) and *Move to the Recycle Bin* (*Del*); for
  another file *Open*, *Show in Folders*, *Show in Explorer* and the same operations; for a subfolder the folder's menu;
  for several, under *3 selected*, *Slideshow of these* and *Add to album ›*, *Rotate left*, *Rotate right* and *Change
  the date taken…* while only photos and videos are selected, *Copy to…*, *Move to…* and *Move to the Recycle Bin*. Up
  and Down go through it, Right opens the submenu; a press elsewhere, Esc or a scroll closes it. The browser's own menu
  shows nowhere but in a field and in text that can be selected.
- **A copy or a move that takes long** (to another drive, or many bytes) shows a card at the bottom of the window once
  it has taken more than a moment: *Moving Camera Roll to Photos*, how far in percent, *Stop*, a bar, *181 of 963 files
  · 1.3 GB of 6.9 GB · less than a minute left*, and for a folder going to another drive *Another drive: all of it is
  copied first, and only then does Camera Roll leave its place.* The folder on its way fades in the tree and on its tile
  (*On its way · 20%*). *Stop* stops it between files: what is done stays, a folder half copied goes again, so that
  *Stopped: the folder is where it was, whole* (or *Stopped: copied 2 of 5 to …*). Shoebox goes on meanwhile; a toast
  shows above the card.
- **Duplicates** (`architecture.md`, *Duplicates*): the title with *6 groups · 110 MB to free* (what goes as chosen) and
  *Resolve all…*; one column. At its top, *Photos and videos that look alike* with *Off | Strict | Normal | Loose* (the
  setting, *Normal* by default), a line on what the choice finds, *Shoebox compares on this PC alone…*, and, while there
  is more to compare, *Still comparing: 438 files and photos to go*. Then a card for each group, the newest first, 40 at
  a time and *Show 40 more*: *Same byte for byte* or *Look alike*, *2 files · 22.7 MB*, *Keep all* and *Move 1 to the
  Recycle Bin* (red); its members side by side, each a picture (its thumbnail, or its kind's icon) marked *Keep* (in the
  accent, framed) or *To the Recycle Bin* (dimmed, red), the one suggested also *Suggested*; a click turns one into the
  other, and the last one kept stays kept. Under it, its name with *Open in the default app*, then *File · JPEG · 11.2
  MB*, the pixels (and a video's length), *Taken*, *Camera*, *Folder* (a click shows it in Folders, selected),
  *Modified* and *In 2 albums · 7 details of its own*; a fact that differs between the members is stronger. *Resolve
  all…* asks first (*Move 12 duplicates to the Recycle Bin?*). *Keep all* says *Kept all of them: they won’t be shown
  together again.* With none, *No duplicates* (or, while comparing, *None found yet*).
- **From phone**: the title with the state (*Receiving*, *Off*, *Could not start*, the first in green) and, at the
  right, *Receive* and its switch; one column. Off, a card says what it does: *Send from your phone to this PC*, photos,
  videos and any other file over one's own Wi-Fi, *Turn on receiving*, and that only phones on this network can send and
  see nothing on the PC. On, the code: *Scan this code with the phone's camera* beside the QR code on white, the network
  the PC is on (its name, its kind, *Windows treats it as public* where it does, the address), that the phone needs to
  be on it too, *The phone asks for the password once* when there is one, and *Phone can't connect?*, which opens *If
  the phone can't connect*: one network for both (a guest Wi-Fi keeps devices apart), Windows' question (*Allow*, for
  public networks too), the address to type instead, and, with several networks, *The code is for* to choose another.
  While a phone sends, the code folds into one line (*Receiving on · Home · Wi-Fi · 192.168.1.23:27330*, *Show the
  code*, *Phone can't connect?*) and a card shows the sending: *iPhone is sending 6 files · about 1 minute left · 2 of 6
  · 7.5 of 59.5 MB*, a bar, the photos and videos as thumbnails (those on their way with their share), the files as rows
  (*Arrived* with *Open*, their share, *2 files more to come*), and where they go. Then *Arrivals · this week*: one card
  for each delivery, the files a phone chose at once (*iPhone · today, 16:42 · 12 photos, 2 videos and 3 files*, *Show
  in the timeline*, *Show in Folders*), its thumbnails (*+6*), its files, a program among them as any other (a click
  opens one; Windows asks before a program runs, as for a download). A file deleted or moved away on the PC, in Explorer
  as in Shoebox, leaves the list, and a delivery with nothing left goes. A start that failed says why at the top (the
  port taken, a folder not writable).
- **The phone's page**, which the QR code opens in the phone's browser, in the phone's language and its light or dark,
  with the blue accent: Shoebox and the PC's name at the top; *Send to ANNA-PC*, *Any file on this phone, as it is and
  in full size*, where things go (*Photos and videos: Pictures › From phone, in Shoebox's timeline*, *Everything else:
  Downloads › From phone*), the password when Shoebox asks for one (*Asked once: this phone keeps it until Shoebox's
  password changes*), *Choose files* and *Photos, videos, documents: anything*; at the bottom *Keep this page open while
  sending*. Sending, *5 of 8 sent*, the bytes and the time left, a bar, each file with its preview or its kind and its
  state (*Waiting*, its share, *Sent*, or why not: *The PC's drive is full*), and *Choose more*; when the PC stops
  answering, *Waiting for ANNA-PC: is Receive still on there, and this phone on the same network?* At the end *8 files
  sent*, where they are, and *Send more*. After the page closed, the files to choose again (*Choose them again*, *Leave
  them out*); when Shoebox does not answer at all, *Shoebox is not answering* and *Try again*.
- **Settings**: tabs across the top, under the title: *General*, *Library*, *Clicks and selection*, *From phone*,
  *Appearance* and *Storage*, each with its icon, the one shown marked in the accent; ← → go to the tab before and
  after, Home and End to the first and the last, and in a narrow window the tabs take a second row, all of them in
  sight. Settings shows the tab it was left on, while Shoebox runs; at first *General*. A tab's cards stand in two
  columns where the window is wide enough, one below the other where it is not. *General*: *Language* (*Same as
  Windows*, English, Deutsch, Italiano); *Window* (*Start with Windows*, off, where Shoebox can: not portable, not a
  development build; *Stay in the notification area*, on); *About* (the version and the platform, *Open source
  licenses*). *Library*: *Folders* (each library folder with its name, its path, what it holds and its state, and ⋯ with
  *Open in Folders*, *Read it again* and *Remove*; *Add a folder*; that what a phone sends shows too, its folders under
  From phone); *Reading the folders* (*Albums from folders*, *Watch the folders*, *Pause on battery*). *Clicks and
  selection*, one card as wide as both columns: *How a click, a press and a drag work on photos, files and folders,
  everywhere in Shoebox.* Three presets as cards, *As in Explorer* (the default), *As on a phone* and *My own*; beside
  them every choice behind them, each a segmented control: under *Clicking a tile* one click on a photo or a video, on
  another file and on a folder (*Selects it* or *Opens it*), one click while something is selected (*Selects only it*,
  *Adds or takes away*, *Still opens*), *Press and hold* (*Selects it*, *Opens the menu*, *Nothing*) and, unless
  *Nothing*, *How long to hold* (*Short* 0.3 s, *Normal* 0.5 s, *Long* 0.8 s), *Right-click* (*Opens the menu*, *Selects
  it*), *The circle on each tile* (*Under the pointer*, *Always*, *Never*) and *A click where there is nothing* (a
  switch, *Clears the selection*); under *Dragging* *Dragging onto a folder* (*Moves*, *Copies*, *Asks each time*),
  *Dropped from Explorer* (*Copies it in*, *Moves it in*, *Asks each time*), on Windows *Dragged to Explorer* (*Copies
  it there*, *Moves it there*) and *The key that changes it* (*Ctrl copies · Shift moves*, *Ctrl*, *Shift*, *Alt*); under
  *On a touchscreen* *A tap* (*Selects it*, *Opens it*) and *Touch and hold* (*Selects it*, *Opens the menu*). A choice
  changed makes the preset *My own*, or the preset it now matches. Below them what holds whatever is set: a double-click
  opens, Ctrl + click adds or takes away one, Shift + click selects all between, Enter opens and Space selects. Under
  the presets *Try it*: what is set in a line (*One click selects, a double-click opens*), four tiles (*Alps.jpg* and
  *Lake.jpg*, drawn, *Tickets.pdf* and *Trips*) that do what is set, and what happened (*Press and hold: selected
  Lake.jpg*). *From phone*: *Where it arrives* (the two folders, *Photos and videos* and *Everything else*, each with
  *Open the folder* and *Change…*); *Receiving* (*Receive from the phone at start*, off; *Ask for a password*, off,
  which on shows a field with *Show* and *Save*; *Open the page From phone*). *Appearance*: *Theme* (*Same as Windows*
  and the five themes, each a small picture of Shoebox in it) and *Accent* (the six colours). *Storage*: *Thumbnails*
  (their size and place, *Open the folder*, *Make them again*) and *Converted videos* (their space, how many, *Delete
  them*; up to 10 GB, the ones played longest ago making way).
- **The notification area**: Shoebox's icon, which a click opens, with *Open Shoebox*, *Receive from phone* (ticked
  while receiving) and *Quit Shoebox*, in the UI's language. Closing the window the first time while Shoebox stays there
  asks nothing but says so: *Shoebox stays in the notification area*, with *OK* and *Quit Shoebox*, and, where Shoebox
  can start with Windows and does not yet, *Also start Shoebox with Windows*, unticked.

## Selecting and keys

| Input | Does |
| --- | --- |
| Click a day's circle (a month's, grouped by month) | selects the whole day or month, or deselects it when all of it is selected; a dash shows one partly selected |
| Click an item, a file's tile or a subfolder's | selects it alone, as in Explorer; or opens it, or adds it while something is selected, as *Clicks and selection* says |
| Ctrl-click, or a tile's circle | selects or deselects it, keeping the rest; the circle shows on hover, and on every tile while something is selected (or always, or never, as set) |
| Shift-click | selects every item between the last one clicked and this one |
| Double-click, or Enter | opens it: an item in the viewer, a file in its own program, a subfolder on the page Folders |
| Space | selects the tile that has the focus; with Ctrl one more or one less, with Shift a range |
| Right-click, the menu key, Shift+F10 | Shoebox's menu for the tile, or for all that is selected with it; a right-click selects instead where set so |
| Press and hold, touch and hold | as set: selects the tile, or opens Shoebox's menu; the mouse's does nothing by default |
| Click where there is nothing | clears the selection, unless set otherwise |
| Drag onto a folder (Folders) | moves what is selected, or the tile dragged, into it, copies it, or asks, as set; Ctrl copies and Shift moves, or the key set does the other; Esc cancels |
| Drag out of the window (every page) | Explorer copies it where it is dropped, or moves it, as set and as the key held as it leaves the window says |
| F2 | renames the one item, file or folder selected |
| Ctrl+Shift+C | copies the paths of what is selected, one a line (*Strg+Umschalt+C*, *Ctrl+Maiusc+C*) |
| Ctrl+A, Esc | selects everything shown, files and subfolders too; clears the selection (in the viewer: back to the timeline) |
| Ctrl+B | collapses the sidebar to a rail of icons, and opens it again (*Strg B* in German) |
| Ctrl+K | goes to *Search albums* (the German UI writes *Strg K*, as German keyboards do); in its list ↑ ↓ choose, Enter opens, Esc closes |
| ← →, Home, End | the previous, next, first and last item in the viewer; on Settings' tabs, the tab before and after, the first and the last |
| I | shows or hides the details |
| R, Shift+R | a photo in the viewer: rotates it to the right, to the left |
| F11 | full screen, anywhere; Esc leaves it before it closes anything else |
| F | full screen, in the viewer |
| Space or K, J and L, Shift + ← → | a video: plays and pauses; 10 seconds back and forward; 5 seconds back and forward |
| , and . | a video, paused: one frame back and forward |
| ↑ ↓, M, < >, R | a video: the volume; the sound off and on; slower and faster; repeat |
| ? | a video: its keyboard shortcuts |
| Space, ← →, Esc | in a slideshow: pauses and plays on; the previous and next item; ends it |
| Delete | moves the selection, or the item shown, to the Recycle Bin, after asking |
| Ctrl + mouse wheel, Ctrl + plus or minus | the thumbnail size in the timeline; zooms in the viewer |

## Themes and accents

Five themes and six accents, chosen apart from each other. *Same as Windows* shows Paper by day and the chosen dark theme
at night. The viewer is black in every theme.

| Token | Graphite (default) | Onyx | Charcoal | Midnight | Paper |
| --- | --- | --- | --- | --- | --- |
| `--bg` | `#0c0c0e` | `#000000` | `#232327` | `#0a0f1d` | `#f5f5f6` |
| `--sidebar` | `#0c0c0e` | `#000000` | `#1a1a1d` | `#0a0f1d` | `#fafafa` |
| `--surface` | `#1f1f24` | `#16161a` | `#111113` | `#111a2d` | `#ffffff` |
| `--surface-2` | `#26262b` | `#202026` | `#2c2c31` | `#162038` | `#ececef` |
| `--surface-3` | `#2f2f35` | `#2b2b32` | `#36363c` | `#1d2945` | `#e2e2e6` |
| `--raised` | `#28282e` | `#1c1c21` | `#36363c` | `#18233c` | `#ffffff` |
| `--line` | `#1d1d22` | `#1a1a1f` | `#2e2e33` | `#141c31` | `#e6e6e9` |
| `--border` | `#323238` | `#3a3a42` | `#3a3a40` | `#26324f` | `#e2e2e6` |
| `--text` | `#e5e7eb` | `#f8f8fa` | `#e5e7eb` | `#e4e9f5` | `#0b0b0d` |
| `--text-2` | `#a8a8b1` | `#c8c8d0` | `#b0b0b9` | `#a6b1cd` | `#52525b` |
| `--text-3` | `#878790` | `#a2a2ac` | `#95959f` | `#8995b6` | `#6b6b74` |
| `--ok` | `#4ade80` | `#4ade80` | `#4ade80` | `#4ade80` | `#15803d` |

Onyx keeps its edges quiet, as a gallery's black is for OLED screens rather than the sun, and Midnight is a deep blue.
Charcoal's mid grey is the neutral ground photo editors use to judge colour.

| Accent | Dark themes: accent, text, on the accent | Paper: accent, text, on the accent |
| --- | --- | --- |
| Blue (default) | `#6ea8fe`, `#8ab8ff`, `#06142e` | `#2563eb`, `#1d4ed8`, `#ffffff` |
| Violet | `#a78bfa`, `#b8a2fb`, `#170b30` | `#7c3aed`, `#6d28d9`, `#ffffff` |
| Teal | `#2dd4bf`, `#4fe0cc`, `#032b26` | `#0f766e`, `#0f766e`, `#ffffff` |
| Lime | `#a3e635`, `#a3e635`, `#0b1400` | `#84cc16`, `#3f6212`, `#0b1400` |
| Amber | `#fbbf24`, `#fcc94d`, `#2b1d00` | `#f59e0b`, `#b45309`, `#1f1400` |
| Rose | `#fb7185`, `#fd8a9b`, `#3a0712` | `#e11d48`, `#be123c`, `#ffffff` |

- The accent marks the primary action, the selection, the active page and focus; never an ordinary icon. Green (`--ok`)
  says only that something runs that the user turned on: receiving from a phone.
- Text keeps 4.5:1 against its surface in every theme and accent, and an edge that has to be seen 3:1.
- A selected item shrinks inside a tile of the accent's soft tint and gets a filled circle with a tick; a selected day's
  circle is filled the same way.
- Inter is the type, bundled; figures are tabular. Icons are Lucide's, 2 px strokes.

## The name and the icon

Shoebox, the family's box where photos, letters and papers end up, which says what the app has become: not only photos
and videos, but every file, by day or by month. It was called Gallery in its first version, a name that said photos
and left out the rest. The options and the icons drawn for them are on the Design canvas's page *Icon*.

The icon is that box in kraft cardboard with its lid leaning back, a photo and a calendar page standing in it, the day
marked in amber, and three tiles on its label, as the timeline lays out a day. It is one drawing for 48 px and up
(`app/icons/icon.svg`) and a plainer one for 16, 24 and 32 px, with bolder shapes and no tiles on the label
(`app/icons/icon-small.svg`); the files of `app/icons/` are made from them by `ui/scripts/icons.mjs`. The brand mark in
the sidebar, on the first start and on the phone's page is the same drawing (`Logo`), without a tile of the accent: its
colours are its own and do not follow the theme or the accent.

## Languages

English, German and Italian (`architecture.md`, *Languages*). *Language* in Settings lists *Same as Windows* with the
language it comes to, then *English*, *Deutsch* and *Italiano*, each in its own language, with its name in the language
shown beside it (*Italiano · Italienisch*). The first start offers the three as a switch above its heading. Dates,
numbers and plurals follow the language and Windows' region: *Samstag, 28. November* and *18.207 Elemente*; *Sabato 28
novembre* and *18.207 elementi*; *Saturday 28 November* and *18,207 items*. A day or month heading starts with a capital
in every language, though Italian writes its weekdays and months small inside a sentence.

## Words

| English | Deutsch | Italiano | Means |
| --- | --- | --- | --- |
| item, *9 items*, *9 selected* | Element, *9 Elemente*, *9 ausgewählt* | elemento, *9 elementi*, *9 selezionati* | a photo or a video |
| date taken, *Taken* | Aufnahmedatum, *Aufnahme* | data acquisizione, *Acquisizione* | the date from the item's own data (`docs/architecture.md`), with where it came from |
| *Change the date taken…*, *Shift them all*, *Give them one date* | *Aufnahmedatum ändern…*, *Alle verschieben*, *Ein Datum für alle* | *Cambia la data di acquisizione…*, *Spostali tutti*, *Dai a tutti una data* | the dialog that changes the date taken of many, and its two ways |
| *Rotate left*, *Rotate right* | *Nach links drehen*, *Nach rechts drehen* | *Ruota a sinistra*, *Ruota a destra* | turns a photo by a quarter turn and saves it |
| *Kept by Shoebox*, *Put back* | *Von Shoebox behalten*, *Zurücksetzen* | *Tenuta da Shoebox*, *Ripristina* | a date the file cannot take, which Shoebox keeps; undoes the last change of a date taken |
| date modified, date added | Änderungsdatum, hinzugefügt am | ultima modifica, data di aggiunta | the file's last change; when Shoebox first found it |
| *Timeline* | *Zeitachse* | *Cronologia* | the home page |
| *Group by*, *Day*, *Month* | *Gruppieren nach*, *Tag*, *Monat* | *Raggruppa per*, *Giorno*, *Mese* | how the timeline groups its dates, in the sort menu |
| library, library folder, *Add a folder* | Bibliothek, Ordner, *Ordner hinzufügen* | raccolta, cartella, *Aggiungi una cartella* | the folders Shoebox shows, with their subfolders |
| album, *New album*, *Add to album* | Album, *Neues Album*, *Zum Album hinzufügen* | album, *Nuovo album*, *Aggiungi all’album* | a list of items; the files stay where they are |
| *My albums* | *Meine Alben* | *I miei album* | the albums made in Shoebox |
| *From folders*, *Folder* | *Aus Ordnern*, *Ordner* | *Dalle cartelle*, *Cartella* | the albums found by themselves: each a folder with photos or videos, named after it |
| *Search*, *Show all results* | *Suchen*, *Alle Ergebnisse zeigen* | *Cerca*, *Mostra tutti i risultati* | the search window (Ctrl K) and its page of results |
| *Filters* | *Filter* | *Filtri* | what the words could mean beyond a name: a day, a month, a year, a camera, an extension |
| file | Datei | file | any file; one that is no photo or video shows under *Show* by its kind |
| *Show*, *Everything*, *Documents*, *Audio*, *Archives*, *Other* | *Anzeigen*, *Alles*, *Dokumente*, *Audio*, *Archive*, *Andere* | *Mostra*, *Tutto*, *Documenti*, *Audio*, *Archivi*, *Altro* | what the timeline shows: photos and videos, one kind of file, or everything |
| *Folders*, *Show in Folders* | *Ordner*, *Unter Ordner zeigen* | *Cartelle*, *Mostra in Cartelle* | the page of the library's folders, and the way to a file or an item there |
| *Rename…*, *New folder* | *Umbenennen…*, *Neuer Ordner* | *Rinomina…*, *Nuova cartella* | renames an item, a file or a folder where it is; makes a folder in one |
| files folder | Ordner für Dateien | cartella dei file | where what a phone sends that is no photo or video arrives (`From phone` in Downloads), a library folder of its own |
| *Arrivals*, delivery | *Angekommen*, Lieferung | *Arrivi*, consegna | what arrived this week; the files a phone chose at once |
| *Copy to…* | *Kopieren nach…* | *Copia in…* | copies the selection into a folder |
| *Move here*, *Copy here* | *Hierher verschieben*, *Hierher kopieren* | *Sposta qui*, *Copia qui* | the choices where a folder is chosen, and where a drop asks |
| *Dropped from Explorer*, *Dragged to Explorer*, *The key that changes it* | *Aus dem Explorer abgelegt*, *In den Explorer gezogen*, *Die Taste, die es ändert* | *Rilasciato da Esplora file*, *Trascinato in Esplora file*, *Il tasto che lo cambia* | the drags with Explorer, in Settings; Ctrl, Shift and Alt are *Strg*, *Umschalt*, *Alt* and *Ctrl*, *Maiusc*, *Alt* |
| *Copy path* | *Pfad kopieren* | *Copia il percorso* | puts the paths of what is selected on the clipboard |
| *General*, *Library*, *Storage* | *Allgemein*, *Bibliothek*, *Speicher* | *Generale*, *Raccolta*, *Archiviazione* | Settings' tabs, with *Clicks and selection*, *From phone* and *Appearance* |
| *Clicks and selection*, *As in Explorer*, *As on a phone*, *My own* | *Klicken und Auswählen*, *Wie im Explorer*, *Wie auf dem Handy*, *Eigene* | *Clic e selezione*, *Come in Esplora file*, *Come sul telefono*, *Personalizzate* | how a click, a press and a drag work, in Settings, and its presets |
| *Press and hold*, *Touch and hold*, *Try it* | *Gedrückt halten*, *Berühren und halten*, *Ausprobieren* | *Tenere premuto*, *Tocca e tieni premuto*, *Prova* | a press held with the mouse, a finger held; the tiles in Settings that do what is set |
| *Move to…* | *Verschieben nach…* | *Sposta in…* | moves the selection's files and folders into a folder, as Explorer's *Move to* |
| *Stop* | *Stoppen* | *Interrompi* | ends a long copy or move between files, keeping what is done |
| *Move to the Recycle Bin* | *In den Papierkorb verschieben* | *Sposta nel Cestino* | delete: the file can be put back from the Recycle Bin |
| *Duplicates*, *Same byte for byte*, *Look alike* | *Duplikate*, *Byte für Byte gleich*, *Sehen gleich aus* | *Duplicati*, *Identici byte per byte*, *Si somigliano* | the page of files that are copies of each other, and its two kinds of group |
| *Keep*, *Keep all*, *Suggested*, *Resolve all…* | *Behalten*, *Alle behalten*, *Vorgeschlagen*, *Alle auflösen…* | *Tieni*, *Tieni tutti*, *Consigliato*, *Risolvi tutti…* | what stays of a group of duplicates; the rest goes to the Recycle Bin |
| *Off*, *Strict*, *Normal*, *Loose* | *Aus*, *Streng*, *Normal*, *Großzügig* | *No*, *Rigoroso*, *Normale*, *Ampio* | how alike photos and videos must look to be duplicates |
| *Show in Explorer* | *Im Explorer anzeigen* | *Mostra in Esplora file* | opens the folder with the file selected (*Show in Finder* on a Mac) |
| *Open in the default app* | *In der Standard-App öffnen* | *Apri nell’app predefinita* | opens the file in the program Windows opens it with |
| *Indexing*, *Up to date* | *Indizierung*, *Aktuell* | *Indicizzazione*, *Aggiornata* | the library's state |
| *Same as Windows* | *Wie Windows* | *Come Windows* | follows Windows' choice (theme, language) |
| *From phone*, *Receive* | *Vom Handy*, *Empfangen* | *Dal telefono*, *Ricevi* | receiving any file a phone sends; the page and its switch |
| upload folder | Ordner für Empfangenes | cartella dei file ricevuti | where photos and videos arrive, a library folder of its own (`From phone`, `Vom Handy`, `Dal telefono` in Pictures) |
| hotspot, Wi-Fi | Hotspot, WLAN | hotspot, Wi-Fi | the networks phone and PC share |
| notification area | Infobereich | area di notifica | where Shoebox's icon stays while its window is closed, as Windows calls it |
| *Start with Windows* | *Mit Windows starten* | *Avvia con Windows* | Shoebox starts at sign-in, in the notification area, without its window |
| *Settings > Apps > Startup* | *Einstellungen > Apps > Autostart* | *Impostazioni > App > Avvio* | Windows' page that lists the startup apps and switches them, with its names |
| *Speed*, *Normal*, *Repeat* | *Geschwindigkeit*, *Normal*, *Wiederholen* | *Velocità*, *Normale*, *Ripeti* | the video player's |
| *Save this frame as a photo* | *Dieses Bild als Foto speichern* | *Salva questo fotogramma come foto* | a new photo beside the video, never over a file |
| *Keyboard shortcuts* | *Tastenkombinationen* | *Tasti di scelta rapida* | the keys a video answers |
| *Preparing for playback…* | *Wird zum Abspielen vorbereitet …* | *Preparazione per la riproduzione…* | converting a video once with Windows' codecs |
| *Converted videos* | *Umgewandelte Videos* | *Video convertiti* | the copies Shoebox keeps of them, in its data folder |
| *HEVC Video Extensions*, *Microsoft Store* | *HEVC-Videoerweiterungen*, *Microsoft Store* | *Estensioni video HEVC*, *Microsoft Store* | what Windows lacks for HEVC, by the Store's names (*AV1-Videoerweiterung*, *VP9-Videoerweiterungen*, *MPEG-2-Videoerweiterung*; *Estensione video AV1*, …) |
| *Media Feature Pack*, *Optional features* | *Media Feature Pack*, *Optionale Features* | *Media Feature Pack*, *Funzionalità facoltative* | what a Windows N lacks for every video, where Windows' Settings add it |

The themes are *Graphit*, *Onyx*, *Anthrazit*, *Mitternacht* and *Papier* in German and *Grafite*, *Onice*,
*Antracite*, *Mezzanotte* and *Carta* in Italian; the accents *Blau*, *Violett*, *Petrol*, *Limette*, *Bernstein* and
*Rosé*, and *Blu*, *Viola*, *Verde acqua*, *Lime*, *Ambra* and *Rosa*.

- German addresses the user as *Sie*, Italian as *tu*, as Windows does in each.
- A heading names a state (*Up to date*, *Indexing*), a button its action (*Add a folder*, *Make them again*), a
  sentence what is so and what to do.
- Nothing the app cannot know: *Files kept only online are left out until they are on this PC*, not a guess at why.
- No pop-up the browser draws: menus, selects and date pickers are the app's own, in the theme's colours.
- Lists do not reorder themselves while the user looks at them: new items take their place when they arrive, the view
  stays where it is.
