//! Windows: the Shell's thumbnails, the power state, the PC's network addresses and what receiving needs of the file
//! system.

use std::collections::HashMap;
use std::ffi::c_void;
use std::io;
use std::mem::size_of;
use std::net::Ipv4Addr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, HANDLE, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
    HGDIOBJ, ReleaseDC,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::NetworkListManager::{
    INetworkListManager, NLM_NETWORK_CATEGORY_PUBLIC, NetworkListManager,
};
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows::Win32::Storage::FileSystem::{
    COPYFILE_FLAGS, COPYPROGRESSROUTINE_PROGRESS, CopyFileExW, FILE_ATTRIBUTE_HIDDEN, FILE_FLAGS_AND_ATTRIBUTES,
    GetDiskFreeSpaceExW, GetFileAttributesW, GetVolumeInformationW, GetVolumePathNameW, INVALID_FILE_ATTRIBUTES,
    LPPROGRESS_ROUTINE_CALLBACK_REASON, MOVEFILE_WRITE_THROUGH, MoveFileExW, PROGRESS_CANCEL, PROGRESS_CONTINUE,
    REPLACEFILE_IGNORE_ACL_ERRORS, REPLACEFILE_IGNORE_MERGE_ERRORS, REPLACEFILE_WRITE_THROUGH, ReplaceFileW,
    SetFileAttributesW,
};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, IBindCtx};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY,
};
use windows::core::GUID;
use windows::core::PCWSTR;

/// The Shell's thumbnail of a file, as Explorer shows it, at most `max_edge` on its long edge. Only a thumbnail: where
/// the Shell has none (no codec, a damaged file), it would give the file type's icon, which is no picture of the item.
pub fn shell_thumbnail(path: &Path, max_edge: u32) -> Option<image::RgbaImage> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let edge = i32::try_from(max_edge).ok()?;
    // SAFETY: plain Win32 and COM calls. The path is NUL-terminated and outlives the call, the bitmap is read through
    // a buffer of the size GetObjectW reported and deleted once read.
    unsafe {
        // The Shell wants an apartment-threaded COM. A thread that has COM already (RPC_E_CHANGED_MODE) can go on.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None::<&IBindCtx>).ok()?;
        let bitmap = factory
            .GetImage(
                SIZE { cx: edge, cy: edge },
                SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK | SIIGBF_THUMBNAILONLY,
            )
            .ok()?;
        let image = read_bitmap(bitmap);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        image.map(|image| fit(image, max_edge))
    }
}

/// Copies a 32-bit bitmap's pixels into an RGBA image, top row first.
unsafe fn read_bitmap(bitmap: HBITMAP) -> Option<image::RgbaImage> {
    let mut header = BITMAP::default();
    // SAFETY: `header` is a BITMAP of the size given.
    let read = unsafe {
        GetObjectW(
            HGDIOBJ(bitmap.0),
            size_of::<BITMAP>() as i32,
            Some(&mut header as *mut BITMAP as *mut c_void),
        )
    };
    if read == 0 || header.bmWidth <= 0 || header.bmHeight == 0 {
        return None;
    }
    let width = header.bmWidth;
    let height = header.bmHeight.abs();
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    // A negative height asks for the rows top-down.
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB.0;
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    // SAFETY: the buffer holds `height` rows of `width` 32-bit pixels, as the header asks for.
    let lines = unsafe {
        let screen = GetDC(None);
        let lines = GetDIBits(
            screen,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr() as *mut c_void),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, screen);
        lines
    };
    if lines == 0 {
        return None;
    }
    // GDI gives BGRA. Most thumbnails leave the alpha at 0 although they are opaque: then it is made opaque.
    let opaque = pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0);
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        if opaque {
            pixel[3] = 255;
        }
    }
    image::RgbaImage::from_raw(width as u32, height as u32, pixels)
}

/// Scales an image down to `max_edge` on its long edge; the Shell may hand back a larger one.
fn fit(image: image::RgbaImage, max_edge: u32) -> image::RgbaImage {
    let (width, height) = image.dimensions();
    let long = width.max(height);
    if long <= max_edge {
        return image;
    }
    let scale = max_edge as f64 / long as f64;
    let new_width = ((width as f64 * scale).round() as u32).max(1);
    let new_height = ((height as f64 * scale).round() as u32).max(1);
    image::imageops::resize(&image, new_width, new_height, image::imageops::FilterType::Triangle)
}

/// Whether the computer runs on battery: Windows says its AC line is offline (0; 1 is online, 255 unknown).
/// Puts the calling thread into Windows' background mode, its processor, disk and memory priorities lowered, or takes it
/// out. A thread already in the mode asked for stays as it is.
pub fn background_thread(on: bool) {
    let mode = if on {
        THREAD_MODE_BACKGROUND_BEGIN
    } else {
        THREAD_MODE_BACKGROUND_END
    };
    // SAFETY: the pseudo-handle of the calling thread, which needs no closing.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), mode) };
}

pub fn on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a SYSTEM_POWER_STATUS the call fills.
    unsafe { GetSystemPowerStatus(&mut status).is_ok() && status.ACLineStatus == 0 }
}

/// `IF_TYPE_ETHERNET_CSMACD` and `IF_TYPE_IEEE80211`: the adapters a phone's network can be on.
const IF_TYPE_ETHERNET: u32 = 6;
const IF_TYPE_WIFI: u32 = 71;

/// The PC's IPv4 addresses on its Wi-Fi and Ethernet adapters that are up, a Hyper-V external switch's among them
/// (`adapters::is_virtual`), with each network's name and whether Windows treats it as public.
pub fn local_addresses() -> Vec<super::LocalAddress> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut size: u32 = 16 * 1024;
    // u64 for the structures' alignment.
    let mut buffer: Vec<u64> = Vec::new();
    let mut result = ERROR_BUFFER_OVERFLOW.0;
    for _ in 0..4 {
        buffer = vec![0u64; usize::try_from(size).unwrap_or(0).div_ceil(8)];
        // SAFETY: the buffer is `size` bytes or more, aligned for IP_ADAPTER_ADDRESSES_LH.
        result = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_INET.0),
                flags,
                None,
                Some(buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>()),
                &mut size,
            )
        };
        if result != ERROR_BUFFER_OVERFLOW.0 {
            break;
        }
    }
    if result != 0 {
        log::warn!("the network adapters could not be listed: error {result}");
        return Vec::new();
    }
    let networks = network_names();
    let mut addresses = Vec::new();
    let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    while !adapter.is_null() {
        // SAFETY: the list GetAdaptersAddresses wrote into the buffer, which lives until the end of the function.
        let current = unsafe { &*adapter };
        adapter = current.Next;
        let kind = match current.IfType {
            IF_TYPE_WIFI => crate::model::NetworkKind::Wifi,
            IF_TYPE_ETHERNET => crate::model::NetworkKind::Ethernet,
            _ => continue,
        };
        if current.OperStatus != IfOperStatusUp {
            continue;
        }
        // SAFETY: NUL-terminated strings the list holds.
        let (description, interface, guid) = unsafe {
            (
                current.Description.to_string().unwrap_or_default(),
                current.FriendlyName.to_string().unwrap_or_default(),
                current.AdapterName.to_string().unwrap_or_default(),
            )
        };
        let gateway = !current.FirstGatewayAddress.is_null();
        if super::adapters::is_virtual(&description, gateway) {
            continue;
        }
        let network = networks.get(&guid.to_uppercase());
        let mut unicast = current.FirstUnicastAddress;
        while !unicast.is_null() {
            // SAFETY: as above.
            let address = unsafe { &*unicast };
            unicast = address.Next;
            let sockaddr = address.Address.lpSockaddr;
            // SAFETY: a socket address of the family it says; AF_INET ones are SOCKADDR_IN.
            let ip = unsafe {
                if sockaddr.is_null() || (*sockaddr).sa_family != AF_INET {
                    continue;
                }
                let inet = &*sockaddr.cast::<SOCKADDR_IN>();
                Ipv4Addr::from(inet.sin_addr.S_un.S_addr.to_ne_bytes())
            };
            addresses.push(super::LocalAddress {
                address: ip,
                interface: interface.clone(),
                network: network.map(|(name, _)| name.clone()),
                kind,
                gateway,
                public: network.map(|(_, public)| *public),
            });
        }
    }
    addresses
}

/// The names of the networks the adapters are connected to, by the adapter's GUID (`{…}`, upper case), and whether
/// each is public, from the Network List Manager: the name Windows shows, a Wi-Fi's SSID as a rule. The WLAN API
/// would ask for the location since Windows 11 24H2; this does not.
fn network_names() -> HashMap<String, (String, bool)> {
    let mut names = HashMap::new();
    // SAFETY: COM calls on interfaces the calls return; a thread that has COM already (RPC_E_CHANGED_MODE) goes on.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(manager) = CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL) else {
            return names;
        };
        let Ok(connections) = manager.GetNetworkConnections() else {
            return names;
        };
        loop {
            let mut next = [None];
            let mut fetched = 0u32;
            if connections.Next(&mut next, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(connection) = next[0].take() else {
                break;
            };
            let (Ok(adapter), Ok(network)) = (connection.GetAdapterId(), connection.GetNetwork()) else {
                continue;
            };
            let Ok(name) = network.GetName() else {
                continue;
            };
            let public = network
                .GetCategory()
                .is_ok_and(|category| category == NLM_NETWORK_CATEGORY_PUBLIC);
            names.insert(guid_text(&adapter), (name.to_string(), public));
        }
    }
    names
}

fn guid_text(guid: &GUID) -> String {
    let d = guid.data4;
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        guid.data1, guid.data2, guid.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    )
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// The bytes this user may still write on the drive that holds `path`.
pub fn free_space(path: &Path) -> io::Result<u64> {
    let path = wide(path);
    let mut free = 0u64;
    // SAFETY: a NUL-terminated path and a u64 the call fills.
    unsafe { GetDiskFreeSpaceExW(windows::core::PCWSTR(path.as_ptr()), Some(&mut free), None, None) }
        .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))?;
    Ok(free)
}

/// The root of the volume that holds `path`: `C:\`, or a mounted folder.
fn volume_root(path: &Path) -> Option<String> {
    let path = wide(path);
    let mut root = [0u16; 1024];
    // SAFETY: a NUL-terminated path and a buffer of the length given.
    unsafe { GetVolumePathNameW(windows::core::PCWSTR(path.as_ptr()), &mut root) }.ok()?;
    let end = root.iter().position(|&c| c == 0).unwrap_or(root.len());
    Some(String::from_utf16_lossy(&root[..end]))
}

/// The largest file the drive's file system holds: 4 GiB less a byte on FAT32; `None` when there is no such limit.
pub fn max_file_size(path: &Path) -> Option<u64> {
    let root = volume_root(path)?;
    let root: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    let mut name = [0u16; 64];
    // SAFETY: a NUL-terminated root and a buffer of the length given.
    unsafe {
        GetVolumeInformationW(
            windows::core::PCWSTR(root.as_ptr()),
            None,
            None,
            None,
            None,
            Some(&mut name),
        )
    }
    .ok()?;
    let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
    let file_system = String::from_utf16_lossy(&name[..end]);
    (file_system.eq_ignore_ascii_case("FAT32") || file_system.eq_ignore_ascii_case("FAT")).then_some(u32::MAX as u64)
}

/// Whether two existing paths are on the same volume, so that a rename moves a file between them.
pub fn same_volume(a: &Path, b: &Path) -> bool {
    match (volume_root(a), volume_root(b)) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(&b),
        _ => false,
    }
}

/// Renames a file, failing with `AlreadyExists` rather than replacing one, and with `CrossesDevices` between volumes.
pub fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (wide(from), wide(to));
    // SAFETY: two NUL-terminated paths. Without MOVEFILE_REPLACE_EXISTING the call never replaces a file, and without
    // MOVEFILE_COPY_ALLOWED it never copies one.
    unsafe {
        MoveFileExW(
            windows::core::PCWSTR(from.as_ptr()),
            windows::core::PCWSTR(to.as_ptr()),
            MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))
}

/// Puts a file in place of another under its name: the replaced file's attributes, ACLs, creation time and identity
/// stay, as an editor's save keeps them.
pub fn replace_file(replaced: &Path, replacement: &Path) -> io::Result<()> {
    let (replaced, replacement) = (wide(replaced), wide(replacement));
    // SAFETY: two NUL-terminated paths and no backup file.
    unsafe {
        ReplaceFileW(
            windows::core::PCWSTR(replaced.as_ptr()),
            windows::core::PCWSTR(replacement.as_ptr()),
            windows::core::PCWSTR::null(),
            REPLACEFILE_WRITE_THROUGH | REPLACEFILE_IGNORE_MERGE_ERRORS | REPLACEFILE_IGNORE_ACL_ERRORS,
            None,
            None,
        )
    }
    .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))
}

/// What `copy_file_watched` hands its progress routine: whom to tell, and whether that one said to stop.
struct CopyWatch<'a> {
    watch: &'a mut dyn FnMut(u64) -> bool,
    cancelled: bool,
}

/// `CopyFileExW`'s progress routine: tells the bytes copied so far, and cancels the copy when told to stop.
unsafe extern "system" fn copy_progress(
    _total_size: i64,
    transferred: i64,
    _stream_size: i64,
    _stream_transferred: i64,
    _stream: u32,
    _reason: LPPROGRESS_ROUTINE_CALLBACK_REASON,
    _source: HANDLE,
    _destination: HANDLE,
    data: *const c_void,
) -> COPYPROGRESSROUTINE_PROGRESS {
    // SAFETY: `data` is the `CopyWatch` of `copy_file_watched`, alive for the whole call, which runs this routine on its
    // own thread while nothing else touches it.
    let state = unsafe { &mut *(data as *mut CopyWatch<'_>) };
    let done = u64::try_from(transferred).unwrap_or(0);
    // A panic must not unwind into the system's code.
    let go_on = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (state.watch)(done))).unwrap_or(false);
    if go_on {
        PROGRESS_CONTINUE
    } else {
        state.cancelled = true;
        PROGRESS_CANCEL
    }
}

/// Copies a file with the system's own copy, which brings its alternate streams (the Mark of the Web), its attributes
/// and its modified time along, as Explorer's does, telling `watch` the bytes copied so far. When `watch` answers false
/// the copy is cancelled and the system removes what it had written.
pub fn copy_file_watched(from: &Path, to: &Path, watch: &mut dyn FnMut(u64) -> bool) -> io::Result<()> {
    let (from, to) = (wide(from), wide(to));
    let mut state = CopyWatch {
        watch,
        cancelled: false,
    };
    // SAFETY: two NUL-terminated paths, and `state`, which outlives the call; the routine runs on this thread alone.
    let copied = unsafe {
        CopyFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            Some(copy_progress),
            Some((&raw mut state).cast::<c_void>().cast_const()),
            None,
            COPYFILE_FLAGS(0),
        )
    };
    match copied {
        Ok(()) => Ok(()),
        Err(_) if state.cancelled => Err(io::Error::new(io::ErrorKind::Interrupted, "stopped")),
        Err(error) => Err(io::Error::from_raw_os_error(error.code().0 & 0xffff)),
    }
}

/// Hides a file or folder in Explorer, as a dot hides it elsewhere.
pub fn hide(path: &Path) {
    let path = wide(path);
    // SAFETY: a NUL-terminated path.
    unsafe {
        let attributes = GetFileAttributesW(windows::core::PCWSTR(path.as_ptr()));
        if attributes != INVALID_FILE_ATTRIBUTES {
            let _ = SetFileAttributesW(
                windows::core::PCWSTR(path.as_ptr()),
                FILE_FLAGS_AND_ATTRIBUTES(attributes) | FILE_ATTRIBUTE_HIDDEN,
            );
        }
    }
}
