//! Windows: the regional format, the known folders with the names Explorer gives them in Windows' language
//! (*Bilder*, *Immagini*), the current user's startup entries, and drag and drop with Explorer: the Shell's own drag of
//! files out of the window, and the keys held while Explorer drags into it.

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use shoebox_core::{SuggestedFolder, SuggestedFolderKind};
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx,
};
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_MOVE, IDropSource, OleInitialize, OleUninitialize};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_ROUTINE_FLAGS, REG_SZ, REG_VALUE_TYPE,
    RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegGetValueW, RegSetValueExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, FOLDERID_Pictures, FOLDERID_Videos, ILCreateFromPathW, ILFree, IShellItem, KF_FLAG_DEFAULT,
    SHCreateItemFromParsingName, SHCreateShellItemArrayFromIDLists, SHDoDragDrop, SHGetKnownFolderItem,
    SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};
use windows::core::{GUID, PCWSTR, PWSTR};

use super::{Keys, StartupEntry};

/// Where Windows keeps the current user's startup entries, and what its *Startup apps* noted about each.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// `LOCALE_NAME_MAX_LENGTH`, with the closing NUL.
const LOCALE_NAME_MAX_LENGTH: usize = 85;

/// The variables OneDrive sets to its folders: the one it started with, the personal one and the work or school one.
const ONE_DRIVE_VARIABLES: [&str; 3] = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"];

/// The names OneDrive gives its pictures folder, in the languages Shoebox speaks.
const ONE_DRIVE_PICTURES: [&str; 3] = ["Pictures", "Bilder", "Immagini"];

/// The user's regional format (*Settings → Time & language → Region*), which may differ from the display language.
pub fn region_locale() -> Option<String> {
    let mut buffer = [0u16; LOCALE_NAME_MAX_LENGTH];
    // SAFETY: the call writes at most the buffer's length, which it is given.
    let written = unsafe { GetUserDefaultLocaleName(&mut buffer) };
    // The count includes the closing NUL; 0 is a failure.
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    String::from_utf16(&buffer[..length])
        .ok()
        .filter(|name| !name.is_empty())
}

/// Pictures and Videos where the user keeps them, and OneDrive's pictures when it has a folder of its own for them.
/// Pictures moved into OneDrive (its backup of the PC's folders) are OneDrive's pictures.
pub fn suggested_folders() -> Vec<SuggestedFolder> {
    let _com = Com::initialize();
    let one_drive_roots = one_drive_roots();
    let in_one_drive = |path: &Path| one_drive_roots.iter().any(|root| path.starts_with(root));

    let mut folders = Vec::new();
    if let Some((path, display_name)) = known_folder(&FOLDERID_Pictures) {
        let kind = if in_one_drive(&path) {
            SuggestedFolderKind::OneDrivePictures
        } else {
            SuggestedFolderKind::Pictures
        };
        add(&mut folders, kind, &path, display_name);
    }
    if let Some((path, display_name)) = known_folder(&FOLDERID_Videos) {
        add(&mut folders, SuggestedFolderKind::Videos, &path, display_name);
    }
    for root in &one_drive_roots {
        let suggested = folders.iter().any(|folder: &SuggestedFolder| {
            folder.kind == SuggestedFolderKind::OneDrivePictures && Path::new(&folder.path).starts_with(root)
        });
        if suggested {
            continue;
        }
        if let Some(path) = ONE_DRIVE_PICTURES
            .iter()
            .map(|name| root.join(name))
            .find(|path| path.is_dir())
        {
            let display_name = display_name(&path).unwrap_or_else(|| file_name(&path));
            add(&mut folders, SuggestedFolderKind::OneDrivePictures, &path, display_name);
        }
    }
    folders
}

fn add(folders: &mut Vec<SuggestedFolder>, kind: SuggestedFolderKind, path: &Path, display_name: String) {
    let path = path.display().to_string();
    if !folders.iter().any(|folder| folder.path.eq_ignore_ascii_case(&path)) {
        folders.push(SuggestedFolder {
            kind,
            path,
            display_name,
        });
    }
}

/// OneDrive's folders on this PC, each once.
fn one_drive_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for variable in ONE_DRIVE_VARIABLES {
        let Some(root) = std::env::var_os(variable)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
        else {
            continue;
        };
        let known = roots
            .iter()
            .any(|known| known.as_os_str().eq_ignore_ascii_case(root.as_os_str()));
        if root.is_dir() && !known {
            roots.push(root);
        }
    }
    roots
}

/// A known folder's path and the name Explorer shows for it, when it exists.
fn known_folder(id: &GUID) -> Option<(PathBuf, String)> {
    // SAFETY: COM is initialized on this thread (`Com`); the strings the Shell returns are freed once copied.
    unsafe {
        let item: IShellItem = SHGetKnownFolderItem(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = PathBuf::from(take_string(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?)?);
        if !path.is_dir() {
            return None;
        }
        let display_name = item
            .GetDisplayName(SIGDN_NORMALDISPLAY)
            .ok()
            .and_then(|name| take_string(name))
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| file_name(&path));
        Some((path, display_name))
    }
}

/// The name Explorer shows for a folder: `desktop.ini` may give a localized one.
fn display_name(path: &Path) -> Option<String> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: COM is initialized on this thread (`Com`); the path is NUL-terminated and outlives the call, and the
    // string the Shell returns is freed once copied.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None::<&IBindCtx>).ok()?;
        let name = take_string(item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?)?;
        Some(name.to_string_lossy().into_owned())
    }
}

/// Copies a string the Shell allocated and frees it.
///
/// # Safety
/// `text` is null or a NUL-terminated string allocated with `CoTaskMemAlloc`, not used afterwards.
unsafe fn take_string(text: PWSTR) -> Option<OsString> {
    if text.is_null() {
        return None;
    }
    // SAFETY: as the caller promises.
    unsafe {
        let value = OsString::from_wide(text.as_wide());
        CoTaskMemFree(Some(text.0 as *const c_void));
        Some(value)
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// COM on this thread for as long as it lives, as the Shell wants it. A thread that has COM already in another mode
/// goes on with it.
struct Com {
    initialized: bool,
}

impl Com {
    fn initialize() -> Com {
        // SAFETY: balanced by `CoUninitialize` in `drop` when it succeeds.
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Com {
            initialized: result.is_ok(),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: COM was initialized on this thread by `initialize`.
            unsafe { CoUninitialize() };
        }
    }
}

pub fn startup_entry(name: &str) -> Option<StartupEntry> {
    startup_entry_in(RUN_KEY, APPROVED_KEY, name)
}

pub fn set_startup_entry(name: &str, command: Option<&str>) -> std::io::Result<()> {
    set_startup_entry_in(RUN_KEY, APPROVED_KEY, name, command)
}

fn startup_entry_in(run_key: &str, approved_key: &str, name: &str) -> Option<StartupEntry> {
    let data = read_value(run_key, name, RRF_RT_REG_SZ)?;
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let end = units.iter().position(|&unit| unit == 0).unwrap_or(units.len());
    Some(StartupEntry {
        command: String::from_utf16_lossy(&units[..end]),
        approval: read_value(approved_key, name, RRF_RT_REG_BINARY),
    })
}

fn set_startup_entry_in(run_key: &str, approved_key: &str, name: &str, command: Option<&str>) -> std::io::Result<()> {
    match command {
        Some(command) => {
            let data: Vec<u8> = command
                .encode_utf16()
                .chain(std::iter::once(0))
                .flat_map(u16::to_le_bytes)
                .collect();
            write_value(run_key, name, REG_SZ, &data)?;
        }
        None => delete_value(run_key, name)?,
    }
    // Switched off in *Startup apps* before, the entry would not run: turned on here, it is on there too.
    delete_value(approved_key, name)
}

/// A value of the current user's, its data as bytes; `None` when it is not there or not of that type.
fn read_value(key: &str, name: &str, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (key, name) = (wide(key), wide(name));
    let mut size = 0u32;
    // SAFETY: NUL-terminated names. The first call only measures; the second writes at most the size it is given.
    unsafe {
        let measured = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            kind,
            None,
            None,
            Some(&mut size),
        );
        if measured != ERROR_SUCCESS {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        let read = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            kind,
            None,
            Some(data.as_mut_ptr().cast::<c_void>()),
            Some(&mut size),
        );
        if read != ERROR_SUCCESS {
            return None;
        }
        data.truncate(size as usize);
        Some(data)
    }
}

/// Writes a value of the current user's, making its key when it is missing.
fn write_value(key: &str, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> std::io::Result<()> {
    let (key, name) = (wide(key), wide(name));
    let mut handle = HKEY::default();
    // SAFETY: NUL-terminated names; the key opened is closed before returning.
    unsafe {
        os_result(RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut handle,
            None,
        ))?;
        let written = RegSetValueExW(handle, PCWSTR(name.as_ptr()), None, kind, Some(data));
        let _ = RegCloseKey(handle);
        os_result(written)
    }
}

/// Removes a value of the current user's; one that is not there is removed already.
fn delete_value(key: &str, name: &str) -> std::io::Result<()> {
    let (key, name) = (wide(key), wide(name));
    // SAFETY: NUL-terminated names.
    let deleted = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr())) };
    if deleted == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    os_result(deleted)
}

pub fn keys_held() -> Keys {
    // SAFETY: no pointers; the high bit says the key is down now.
    let down = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
    Keys {
        ctrl: down(VK_CONTROL),
        shift: down(VK_SHIFT),
        alt: down(VK_MENU),
    }
}

pub fn drag_out(window: isize, paths: &[PathBuf], moving: bool) -> std::io::Result<()> {
    // The window's thread has OLE set up for the drops from Explorer; this only counts one more use of it, and fails
    // on a thread set up multithreaded, where no drag can start.
    // SAFETY: no pointers.
    unsafe { OleInitialize(None) }?;
    let dragged = drag_out_with_ole(window, paths, moving);
    // SAFETY: balances the `OleInitialize` above, on the same thread.
    unsafe { OleUninitialize() };
    dragged
}

fn drag_out_with_ole(window: isize, paths: &[PathBuf], moving: bool) -> std::io::Result<()> {
    let wide_paths: Vec<Vec<u16>> = paths
        .iter()
        .map(|path| path.as_os_str().encode_wide().chain(std::iter::once(0)).collect())
        .collect();
    // SAFETY: NUL-terminated paths; each list made is freed below.
    let lists: Vec<*mut ITEMIDLIST> = wide_paths
        .iter()
        .map(|path| unsafe { ILCreateFromPathW(PCWSTR(path.as_ptr())) })
        .collect();
    let dragged = (|| {
        if lists.is_empty() || lists.iter().any(|list| list.is_null()) {
            return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        }
        let lists: Vec<*const ITEMIDLIST> = lists.iter().map(|list| list.cast_const()).collect();
        // The Shell's own data object of these items, as Explorer drags them: their paths, their picture, and the
        // copy or move done by Explorer on a thread of its own, so that the drop does not wait for it.
        // SAFETY: item ID lists made above, alive until freed below.
        let items = unsafe { SHCreateShellItemArrayFromIDLists(&lists) }?;
        // SAFETY: a valid array; no bind context.
        let data: IDataObject = unsafe { items.BindToHandler(None::<&IBindCtx>, &BHID_DataObject) }?;
        // Only the one effect Shoebox decided: Explorer cannot change it with its own Ctrl and Shift, and falls back
        // to it for every other key, as it does for files on a disc, which it can only copy.
        let effect = if moving { DROPEFFECT_MOVE } else { DROPEFFECT_COPY };
        // SAFETY: the window's handle, on its thread; the Shell's own drop source, which drops where the left button
        // is let go and stops on Esc.
        unsafe { SHDoDragDrop(Some(HWND(window as *mut c_void)), &data, None::<&IDropSource>, effect) }?;
        Ok(())
    })();
    for list in lists {
        if !list.is_null() {
            // SAFETY: made by `ILCreateFromPathW`, freed once.
            unsafe { ILFree(Some(list.cast_const())) };
        }
    }
    dragged
}

fn os_result(result: WIN32_ERROR) -> std::io::Result<()> {
    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(result.0 as i32))
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{REG_BINARY, RegDeleteTreeW};

    #[test]
    fn a_startup_entry_is_written_read_switched_and_removed() {
        // Keys of the test's own, never the user's real startup entries.
        let base = format!(r"Software\Shoebox tests {}", std::process::id());
        let (run, approved) = (format!(r"{base}\Run"), format!(r"{base}\Approved"));
        let command = r#""C:\Program Files\Shoebox\Shoebox.exe" --background"#;
        assert_eq!(startup_entry_in(&run, &approved, "Shoebox"), None);

        set_startup_entry_in(&run, &approved, "Shoebox", Some(command)).unwrap();
        let entry = startup_entry_in(&run, &approved, "Shoebox").unwrap();
        assert_eq!((entry.command.as_str(), entry.approval), (command, None));

        // Switched off in Startup apps, Windows notes it beside the entry; turned on again here, the note goes.
        let switched_off = [3u8, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
        write_value(&approved, "Shoebox", REG_BINARY, &switched_off).unwrap();
        assert_eq!(
            startup_entry_in(&run, &approved, "Shoebox")
                .unwrap()
                .approval
                .as_deref(),
            Some(&switched_off[..])
        );
        set_startup_entry_in(&run, &approved, "Shoebox", Some(command)).unwrap();
        assert_eq!(startup_entry_in(&run, &approved, "Shoebox").unwrap().approval, None);

        set_startup_entry_in(&run, &approved, "Shoebox", None).unwrap();
        assert_eq!(startup_entry_in(&run, &approved, "Shoebox"), None);
        // Removing what is not there is no failure.
        set_startup_entry_in(&run, &approved, "Shoebox", None).unwrap();

        let base = wide(&base);
        // SAFETY: a NUL-terminated name of the test's own key.
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(base.as_ptr())) };
    }
}
