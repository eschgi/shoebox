# Installation

Shoebox is installed from a ZIP with a PowerShell script: no installer, no admin rights, nothing outside the user's own
profile. The scripts are in `packaging/`; `packaging/package.ps1` puts the ZIP together, and CI builds it on every pull
request (`.github/workflows/build.yml`).

## The release ZIP

`Shoebox-<version>-windows-x64.zip` holds:

| File | Is |
| --- | --- |
| `Shoebox.exe` | the app, with its UI inside it |
| `install.ps1` | installs it for the current user, or updates an installed one |
| `uninstall.ps1` | removes it |
| `en\install.psd1`, `de\install.psd1`, `it\install.psd1` | the two scripts' words in English, German and Italian |
| `README.txt` | how to install, in three lines, in English, German and Italian |
| `LICENSES.txt` | Shoebox's own license (MIT), then the open-source components it ships and their licenses |

Beside it, `Shoebox-<version>-windows-x64.zip.sha256` holds its SHA-256 checksum.

## Installing

1. Unzip the file.
2. Right-click `install.ps1` and choose *Run with PowerShell*, or in a PowerShell window:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\install.ps1
   ```

`install.ps1`:

- checks for 64-bit Windows 10 or 11 and for the WebView2 runtime (the `EdgeUpdate` client key
  `{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` under `HKLM` or `HKCU`), which Windows 10 and 11 normally have; where it is
  missing, it says so and offers Microsoft's download page;
- asks to close Shoebox if it is running, and ends it with `Shoebox.exe --quit` (closing its window would only hide it
  in the notification area), by force if it has not ended 15 seconds later;
- removes an installed Gallery, which is what Shoebox was called in its first version (see *Coming from Gallery*);
- copies the files to `%LOCALAPPDATA%\Programs\Shoebox` and unblocks them (`Unblock-File`), so that Windows does not stop
  a program it installed as one downloaded from the internet;
- creates a Start menu shortcut, and a desktop shortcut with `-DesktopShortcut`;
- registers Shoebox under *Settings → Apps* (`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Shoebox`) with its
  name, version, icon and uninstall command, so that it is removed like any other app;
- leaves the library and the thumbnails in `%LOCALAPPDATA%\Shoebox` alone;
- offers to start Shoebox.

Options: `-InstallDirectory <path>`, `-DesktopShortcut`, `-NoStartMenuShortcut`, and `-Quiet`, which asks nothing (a
running Shoebox stops the installation, and Shoebox is not started at the end).

## The firewall, when a phone sends

Receiving from a phone (*From phone*) listens on port 27330. The first time it does on a network, Windows Defender
Firewall asks whether Shoebox may receive on it: *Allow access* (an administrator confirms it). Windows treats a
phone's hotspot as a public network, so the public networks need allowing too: tick both kinds in that question, or
later in *Windows Security → Firewall & network protection → Allow an app through firewall → Shoebox*. Choosing
*Cancel* makes Windows block Shoebox without asking again; the same place allows it then. The installation itself
changes nothing in the firewall: it needs no administrator.

## Updating

Run the new ZIP's `install.ps1`. It replaces the program and keeps the library, the albums and the thumbnails.

### Coming from Gallery

Shoebox's first version was called Gallery, with `Gallery.exe` in `%LOCALAPPDATA%\Programs\Gallery` and its data in
`%LOCALAPPDATA%\Gallery`. Running `install.ps1` of Shoebox on a PC that has it:

- closes Gallery if it is running (it asks first, and ends it with its own `--quit`);
- runs Gallery's own `uninstall.ps1 -Quiet`, which removes its program, its shortcuts, its entry under *Settings → Apps*
  and its startup entry, and keeps its library;
- gives Shoebox the startup entry Gallery had, as Windows' *Startup apps* had it switched on or off, so that Shoebox
  starts with Windows if Gallery did.

At its first start Shoebox moves the data folder `Gallery` to `Shoebox` (`Gallery Development` to `Shoebox Development`
in a development build), so that the library, the albums and the settings are as they were; only the settings the UI
keeps in the WebView, the collapsed sidebar, the details of the viewer and the time left of a video, are chosen again.
Where the move fails, because a Gallery still runs, Shoebox uses the former folder and tries again at the next start.
Nothing is moved where a folder `Shoebox` is already there.

## Uninstalling

*Settings → Apps → Shoebox → Uninstall*, or `uninstall.ps1`. It ends a running Shoebox as `install.ps1` does, removes
the program, its shortcuts, its entry under Apps and, when it starts with Windows, its startup entry, and asks whether
to delete the library and the thumbnails too: `-RemoveData` deletes them without asking, `-KeepData` keeps them without
asking, and `-Quiet` asks nothing and keeps them unless `-RemoveData` is given. Of the install directory it removes only
the files `install.ps1` put there, and the directory once it is empty. The photos and videos themselves are never
touched.

## Portable

Unzip anywhere and put an empty file named `portable` beside `Shoebox.exe`: the library, the thumbnails, the log and the
WebView's data are then kept in a `data` folder beside it, and nothing is written to the profile or the registry. For a
USB stick.

## Where the data lives

`%LOCALAPPDATA%\Shoebox\` holds `library.sqlite`, `thumbnails.sqlite`, `logs\shoebox.log`, `webview\`, WebView2's cache
and storage, and `receiving\`, what receiving from a phone keeps: the phones' sessions and the password's hash, the
week's list of what arrived and the uploads on their way. The files a phone sends are in the upload folder,
`Pictures\From phone`, and the files folder, `Downloads\From phone`, unless others were chosen, and stay there whatever
the uninstall does. A development build keeps its data in `%LOCALAPPDATA%\Shoebox Development\`, so that it never opens
the library of an installed Shoebox, and runs beside it; the variable `SHOEBOX_DATA_DIR` names another folder, as CI's
start of the program does. A folder `Gallery` there is Shoebox's from its first version: it becomes `Shoebox` at the
first start (*Coming from Gallery*, above).

## Building the ZIP

```powershell
npm ci                         # once, at the repository's root
cargo install cargo-about --locked --features cli
./packaging/package.ps1        # out\Shoebox-<version>-windows-x64.zip
```

`package.ps1` builds the program (`npx tauri build --no-bundle` in `app/`, which builds the UI first), lists the
licenses (`packaging/licenses/licenses.mjs`: Shoebox's own `LICENSE`, the Rust crates through cargo-about, offline once
`cargo fetch` has every crate of the lockfile, with the licenses `about.toml` accepts, the UI's npm packages from
`package-lock.json`, Inter and the image model of `core/models`), checks that the scripts and their words have the
encodings and line ends Windows PowerShell 5.1 needs, and zips the lot. `-SkipBuild` takes a program already built.

## Rules for the scripts

- They run in Windows PowerShell 5.1, which every Windows 10 and 11 has, and in PowerShell 7. CI parses them in both,
  installs with 5.1 and uninstalls with 7.
- They speak English, German or Italian, as Windows does for the user: their sentences live beside them in
  `en\install.psd1`, `de\install.psd1` and `it\install.psd1`, read with `Import-LocalizedData`. The folders are named
  after the neutral cultures, so that `de-CH` and `de-AT` find German as `de-DE` does; English is read first and stays
  for any other language.
- ASCII only, or UTF-8 with a BOM: Windows PowerShell 5.1 reads UTF-8 without a BOM in the ANSI code page and garbles
  every other character. CRLF line endings (`.gitattributes`). `package.ps1` refuses a file that breaks either.
- They change nothing outside the install directory, the two shortcuts and the one registry key, and say what they do.
- They stop with a sentence that says what went wrong and what to do, never with a bare exception.
- Started from Explorer or from *Settings → Apps*, they wait for Enter at the end, so that the window does not close
  before it is read.
