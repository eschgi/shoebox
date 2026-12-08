//! What the app asks of the operating system itself: the regional format, the folders the first start suggests, the
//! startup entry, and dragging files out of the window and the keys held while Explorer drags into it. Windows asks
//! Windows; elsewhere the locale variables and the XDG user folders stand in until macOS and Linux get their turn,
//! nothing starts with the system, nothing is dragged out and no key is told.

use std::path::PathBuf;

use serde::Serialize;
use shoebox_core::SuggestedFolder;

#[cfg(windows)]
mod windows;

/// One of the current user's startup entries, as Windows keeps it: the command it runs, and what *Startup apps* noted
/// about it when it was switched there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupEntry {
    pub command: String,
    pub approval: Option<Vec<u8>>,
}

/// The current user's startup entry of this name.
pub fn startup_entry(name: &str) -> Option<StartupEntry> {
    #[cfg(windows)]
    {
        windows::startup_entry(name)
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        None
    }
}

/// Writes the current user's startup entry of this name, or removes it with `None`; either way what *Startup apps*
/// noted about it goes, so that an entry written here runs.
pub fn set_startup_entry(name: &str, command: Option<&str>) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        windows::set_startup_entry(name, command)
    }
    #[cfg(not(windows))]
    {
        let _ = (name, command);
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

/// The regional format dates and numbers follow, as the system names it (`de-CH`, `de_CH.UTF-8`).
pub fn region_locale() -> Option<String> {
    #[cfg(windows)]
    {
        windows::region_locale()
    }
    #[cfg(not(windows))]
    {
        ["LC_ALL", "LC_TIME", "LANG"]
            .into_iter()
            .find_map(|variable| std::env::var(variable).ok().filter(|value| !value.is_empty()))
    }
}

/// The folders the first start suggests, those that exist: Pictures and Videos, and OneDrive's pictures on Windows.
pub fn suggested_folders() -> Vec<SuggestedFolder> {
    #[cfg(windows)]
    {
        windows::suggested_folders()
    }
    #[cfg(not(windows))]
    {
        use shoebox_core::SuggestedFolderKind;

        let mut folders: Vec<SuggestedFolder> = Vec::new();
        for (kind, folder) in [
            (SuggestedFolderKind::Pictures, dirs::picture_dir()),
            (SuggestedFolderKind::Videos, dirs::video_dir()),
        ] {
            let Some(folder) = folder.filter(|folder| folder.is_dir()) else {
                continue;
            };
            let path = folder.display().to_string();
            if folders.iter().any(|suggested| suggested.path == path) {
                continue;
            }
            let display_name = folder
                .file_name()
                .map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
            folders.push(SuggestedFolder {
                kind,
                path,
                display_name,
            });
        }
        folders
    }
}

/// The keys that change what a drag does, held or not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Keys {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// The keys held now, whichever window has the keyboard: while Explorer drags files over Shoebox, the WebView is told
/// none.
pub fn keys_held() -> Keys {
    #[cfg(windows)]
    {
        windows::keys_held()
    }
    #[cfg(not(windows))]
    {
        Keys::default()
    }
}

/// Drags these files and folders out of the window, `window` being its handle, as Explorer drags its own: with its
/// picture of them, to any folder of Explorer or the desktop, which then copies them there, or moves them when `moving`,
/// and nothing else. Call it on the window's thread, with the left mouse button still down; it returns once they are
/// dropped or the drag is cancelled. What Explorer does with them it does on its own, and the library's watching sees.
pub fn drag_out(window: isize, paths: &[PathBuf], moving: bool) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        windows::drag_out(window, paths, moving)
    }
    #[cfg(not(windows))]
    {
        let _ = (window, paths, moving);
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}
