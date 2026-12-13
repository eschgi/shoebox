//! What each platform does its own way.
//!
//! On Windows the Shell makes the thumbnails of what the core cannot decode itself: HEIC and HEIF (with Windows' HEIF
//! and HEVC extensions), RAW files (with the Raw Image Extension) and videos (Media Foundation). Elsewhere these get
//! no thumbnail yet; macOS's QuickLook and Linux's ffmpeg are for later (`docs/architecture.md`).
//!
//! Receiving from a phone asks for the PC's network addresses and a few things of the file system: free space, the
//! largest file a drive takes, a rename that never replaces a file, and hiding a folder. Which of Windows' adapters are
//! virtual machines', VPNs' and tunnels' is told by their descriptions alone (`adapters.rs`), tested on any system.
//!
//! A video the WebView does not play as it is, Windows' Media Foundation reads and converts (`media_foundation.rs`);
//! macOS and Linux do without for now.

#[cfg(any(windows, test))]
mod adapters;
#[cfg(windows)]
mod media_foundation;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::io;
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::model::NetworkKind;

/// An IPv4 address of this PC on a network a phone may share: Wi-Fi or Ethernet, up, not a virtual machine's, a
/// container's or a VPN's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalAddress {
    pub address: Ipv4Addr,
    /// The adapter's name, as the system shows it: *WLAN*, *Ethernet*, `wlan0`.
    pub interface: String,
    /// The network's name, a Wi-Fi's SSID as a rule, when the system tells it.
    pub network: Option<String>,
    pub kind: NetworkKind,
    /// Whether the network has a default gateway: a phone's hotspot and a home's Wi-Fi do.
    pub gateway: bool,
    /// Whether Windows treats the network as public, where its firewall asks separately.
    pub public: Option<bool>,
}

/// A thumbnail the system makes for a file, as RGBA, at most `max_edge` pixels on its long edge. `None` when the
/// system has no thumbnail for it.
pub fn system_thumbnail(path: &Path, max_edge: u32) -> Option<image::RgbaImage> {
    #[cfg(windows)]
    {
        windows::shell_thumbnail(path, max_edge)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, max_edge);
        None
    }
}

/// What the system's media framework reads of a video, and whether it decodes its picture and its sound: Media
/// Foundation on Windows; none elsewhere yet.
pub(crate) fn probe_video(path: &Path) -> crate::video::SystemProbe {
    #[cfg(windows)]
    {
        media_foundation::probe(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        crate::video::SystemProbe::Unavailable {
            missing_features: false,
        }
    }
}

/// Converts a video with the system's codecs into an MP4 file of H.264 and AAC, which the WebView plays, telling how
/// far it came, and giving up (`Interrupted`) once `cancel` is set.
pub(crate) fn convert_video(
    source: &Path,
    destination: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32),
) -> io::Result<()> {
    #[cfg(windows)]
    {
        media_foundation::convert(source, destination, cancel, progress)
    }
    #[cfg(not(windows))]
    {
        let _ = (source, destination, cancel, progress);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "converting a video takes Windows' Media Foundation",
        ))
    }
}

/// Runs the calling thread at the system's priority for background work, or at the normal one again: Windows' background
/// mode. Linux and macOS keep the normal priority.
pub fn background_thread(on: bool) {
    #[cfg(windows)]
    {
        windows::background_thread(on);
    }
    #[cfg(not(windows))]
    {
        let _ = on;
    }
}

/// Whether the computer runs on battery now. `false` where it cannot tell.
pub fn on_battery() -> bool {
    #[cfg(windows)]
    {
        windows::on_battery()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The PC's addresses on its networks, in no particular order.
pub fn local_addresses() -> Vec<LocalAddress> {
    #[cfg(windows)]
    {
        windows::local_addresses()
    }
    #[cfg(unix)]
    {
        unix::local_addresses()
    }
    #[cfg(not(any(windows, unix)))]
    {
        Vec::new()
    }
}

/// The bytes the user may still write on the drive that holds `path`.
pub fn free_space(path: &Path) -> io::Result<u64> {
    #[cfg(windows)]
    {
        windows::free_space(path)
    }
    #[cfg(unix)]
    {
        unix::free_space(path)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = path;
        Ok(u64::MAX)
    }
}

/// The largest file the drive that holds `path` takes: 4 GiB less a byte on FAT32. `None` when there is no such limit.
pub fn max_file_size(path: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        windows::max_file_size(path)
    }
    #[cfg(unix)]
    {
        unix::max_file_size(path)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = path;
        None
    }
}

/// Whether two existing paths are on the same volume, so that renaming moves a file from one to the other.
pub fn same_volume(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        windows::same_volume(a, b)
    }
    #[cfg(unix)]
    {
        unix::same_volume(a, b)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (a, b);
        false
    }
}

/// Renames a file, failing with `AlreadyExists` instead of replacing one, and with `CrossesDevices` between volumes.
pub fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        windows::rename_no_replace(from, to)
    }
    #[cfg(unix)]
    {
        unix::rename_no_replace(from, to)
    }
    #[cfg(not(any(windows, unix)))]
    {
        if to.exists() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        std::fs::rename(from, to)
    }
}

/// Puts a file in place of another, under its name, at once: on Windows `ReplaceFileW`, which keeps the replaced
/// file's attributes, ACLs and creation time; elsewhere a rename, the replacement carrying the permissions already.
pub fn replace_file(replaced: &Path, replacement: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        windows::replace_file(replaced, replacement)
    }
    #[cfg(not(windows))]
    {
        std::fs::rename(replacement, replaced)
    }
}

/// Copies a file's bytes to a path, made or replaced, telling `watch` the bytes copied so far as they go; when `watch`
/// answers false the copy ends with `Interrupted` and leaves no file behind. On Windows it is the system's own copy,
/// which brings the file's alternate streams (the Mark of the Web) and attributes along, as Explorer's does.
pub fn copy_file_watched(from: &Path, to: &Path, watch: &mut dyn FnMut(u64) -> bool) -> io::Result<()> {
    #[cfg(windows)]
    {
        windows::copy_file_watched(from, to, watch)
    }
    #[cfg(not(windows))]
    {
        copy_in_chunks(from, to, watch)
    }
}

/// A copy a chunk at a time, which the system's own copy is elsewhere: the bytes and the permissions.
#[cfg(not(windows))]
fn copy_in_chunks(from: &Path, to: &Path, watch: &mut dyn FnMut(u64) -> bool) -> io::Result<()> {
    use std::io::{Read, Write};
    let mut source = std::fs::File::open(from)?;
    let permissions = source.metadata()?.permissions();
    let mut target = std::fs::File::create(to)?;
    let mut buffer = vec![0u8; 1 << 20];
    let mut done = 0u64;
    let copied = loop {
        let read = match source.read(&mut buffer) {
            Ok(0) => break Ok(()),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => break Err(error),
        };
        if let Err(error) = target.write_all(&buffer[..read]) {
            break Err(error);
        }
        done += read as u64;
        if !watch(done) {
            break Err(io::Error::new(io::ErrorKind::Interrupted, "stopped"));
        }
    };
    drop(target);
    match copied.and_then(|()| std::fs::set_permissions(to, permissions)) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = std::fs::remove_file(to);
            Err(error)
        }
    }
}

/// Marks a file a phone sent as from elsewhere, as a browser marks a download (the *Mark of the Web*: the stream
/// `Zone.Identifier`, zone 3): Windows asks before it runs a program, and Office opens a document protected. A drive
/// without streams (FAT32, exFAT) takes no mark; other systems have none.
pub fn mark_from_elsewhere(path: &Path) {
    #[cfg(windows)]
    {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        if let Err(error) = std::fs::write(&stream, b"[ZoneTransfer]\r\nZoneId=3\r\n") {
            log::info!("{} takes no mark of where it came from: {error}", path.display());
        }
    }
    #[cfg(not(windows))]
    let _ = path;
}

/// Whether Explorer hides a file: one with the hidden or the system attribute (`desktop.ini`, `Thumbs.db`), or one
/// whose name starts with a dot.
pub fn is_hidden(name: &str, metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
        if metadata.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
            return true;
        }
    }
    #[cfg(not(windows))]
    let _ = metadata;
    name.starts_with('.')
}

/// Hides a folder in Explorer; elsewhere its leading dot hides it.
pub fn hide(path: &Path) {
    #[cfg(windows)]
    windows::hide(path);
    #[cfg(not(windows))]
    let _ = path;
}

/// The computer's name, as the phone's page shows it.
pub fn computer_name() -> String {
    #[cfg(windows)]
    {
        std::env::var("COMPUTERNAME").unwrap_or_default()
    }
    #[cfg(unix)]
    {
        unix::computer_name()
    }
    #[cfg(not(any(windows, unix)))]
    {
        String::new()
    }
}
