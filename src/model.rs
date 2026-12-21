//! File-system model: locations, entries, sorting, formatting and search.

use std::cmp::Ordering;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::time::SystemTime;

use gio::prelude::*;
use serde::Deserialize;

use crate::i18n::{self, ext_file, t, Lang, Msg};

pub const SEARCH_LIMIT: usize = 5000;

const ATTRS: &str = "standard::name,standard::display-name,standard::type,standard::icon,\
standard::content-type,standard::size,time::modified,standard::is-hidden,standard::is-symlink,\
trash::orig-path,trash::deletion-date";

const TRASH_URI: &str = "trash:///";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Location {
    Local(PathBuf),
    /// The "This PC" overview: home folders and drives.
    ThisPc,
    Trash,
}

impl Location {
    pub fn from_config(s: &str) -> Location {
        if s == "trash" {
            Location::Trash
        } else if s == "thispc" || s == "this pc" || s == "computer" {
            Location::ThisPc
        } else if s.is_empty() {
            Location::Local(glib::home_dir())
        } else {
            Location::Local(PathBuf::from(s))
        }
    }

    pub fn to_config(&self) -> String {
        match self {
            Location::Local(p) => p.to_string_lossy().to_string(),
            Location::ThisPc => "thispc".to_string(),
            Location::Trash => "trash".to_string(),
        }
    }

    pub fn local_path(&self) -> Option<&Path> {
        match self {
            Location::Local(p) => Some(p),
            Location::ThisPc | Location::Trash => None,
        }
    }

    pub fn display_name(&self, lang: Lang) -> String {
        match self {
            Location::Trash => i18n::t(lang, Msg::Trash).to_string(),
            Location::ThisPc => i18n::t(lang, Msg::ThisPC).to_string(),
            Location::Local(p) => path_display_name(p, lang),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Details,
    Icons,
    List,
}

impl ViewMode {
    pub fn from_str(s: &str) -> ViewMode {
        match s {
            "icons" => ViewMode::Icons,
            "list" => ViewMode::List,
            _ => ViewMode::Details,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ViewMode::Details => "details",
            ViewMode::Icons => "icons",
            ViewMode::List => "list",
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            ViewMode::Details => i18n::t(lang, Msg::Details),
            ViewMode::Icons => i18n::t(lang, Msg::LargeIcons),
            ViewMode::List => i18n::t(lang, Msg::List),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    DateModified,
    Type,
    Size,
}

impl SortKey {
    pub fn from_str(s: &str) -> SortKey {
        match s {
            "date" => SortKey::DateModified,
            "type" => SortKey::Type,
            "size" => SortKey::Size,
            _ => SortKey::Name,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SortKey::Name => "name",
            SortKey::DateModified => "date",
            SortKey::Type => "type",
            SortKey::Size => "size",
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            SortKey::Name => i18n::t(lang, Msg::Name),
            SortKey::DateModified => i18n::t(lang, Msg::DateModified),
            SortKey::Type => i18n::t(lang, Msg::Type),
            SortKey::Size => i18n::t(lang, Msg::Size),
        }
    }
}

#[derive(Clone)]
pub struct Entry {
    pub file: gio::File,
    /// Local path. `None` for items inside the Recycle Bin.
    pub path: Option<PathBuf>,
    pub name: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub modified: Option<i64>,
    pub content_type: String,
    pub icon: gio::Icon,
    /// For trashed items: where the item originally lived.
    pub orig_path: Option<PathBuf>,
    pub deletion_date: Option<i64>,
}

impl Entry {
    pub fn is_trashed(&self) -> bool {
        self.path.is_none()
    }
}

#[derive(Clone, Debug)]
pub enum FsError {
    NotFound,
    Permission,
    Exists,
    Generic(String),
}

impl FsError {
    pub fn message(&self, lang: Lang) -> String {
        match self {
            FsError::NotFound => i18n::t(lang, Msg::ErrNotFound).to_string(),
            FsError::Permission => i18n::t(lang, Msg::ErrPermission).to_string(),
            FsError::Exists => i18n::t(lang, Msg::ErrExists).to_string(),
            FsError::Generic(detail) => {
                if detail.trim().is_empty() {
                    i18n::t(lang, Msg::ErrGeneric).to_string()
                } else {
                    format!("{}\n\n{}", i18n::t(lang, Msg::ErrGeneric), detail)
                }
            }
        }
    }
}

pub fn map_gio_error(err: &glib::Error) -> FsError {
    if err.matches(gio::IOErrorEnum::NotFound) {
        FsError::NotFound
    } else if err.matches(gio::IOErrorEnum::PermissionDenied) {
        FsError::Permission
    } else if err.matches(gio::IOErrorEnum::Exists) {
        FsError::Exists
    } else {
        FsError::Generic(err.message().to_string())
    }
}

fn entry_from_info(file: gio::File, info: &gio::FileInfo, from_trash: bool) -> Option<Entry> {
    let name = info.display_name().to_string();
    let is_dir = info.file_type() == gio::FileType::Directory;
    let content_type = info
        .content_type()
        .map(|s| s.to_string())
        .unwrap_or_default();
    let icon = info.icon().unwrap_or_else(|| {
        gio::content_type_get_icon(if is_dir {
            "inode/directory"
        } else if content_type.is_empty() {
            "text/plain"
        } else {
            &content_type
        })
    });
    let deletion_date = if from_trash {
        let d = info.attribute_uint64("trash::deletion-date") as i64;
        if d > 0 {
            Some(d)
        } else {
            None
        }
    } else {
        None
    };
    let orig_path = if from_trash {
        info.attribute_string("trash::orig-path")
            .map(|s| PathBuf::from(s.to_string()))
    } else {
        None
    };
    let path = if from_trash { None } else { file.path() };
    if !from_trash && path.is_none() {
        return None;
    }
    Some(Entry {
        file,
        path,
        name,
        is_dir,
        is_symlink: info.is_symlink(),
        size: if is_dir {
            0
        } else {
            info.size().max(0) as u64
        },
        modified: info
            .modification_date_time()
            .map(|dt| dt.to_unix())
            .filter(|t| *t > 0),
        content_type,
        icon,
        orig_path,
        deletion_date,
    })
}

pub fn entry_from_path(path: &Path) -> Option<Entry> {
    let file = gio::File::for_path(path);
    let info = file
        .query_info(ATTRS, gio::FileQueryInfoFlags::NONE, None::<&gio::Cancellable>)
        .ok()?;
    entry_from_info(file, &info, false)
}

pub fn read_local(dir: &Path, show_hidden: bool) -> Result<Vec<Entry>, FsError> {
    let file = gio::File::for_path(dir);
    let enumerator = file
        .enumerate_children(
            ATTRS,
            gio::FileQueryInfoFlags::NONE,
            None::<&gio::Cancellable>,
        )
        .map_err(|e| map_gio_error(&e))?;
    let mut entries = Vec::new();
    loop {
        match enumerator.next_file(None::<&gio::Cancellable>) {
            Ok(Some(info)) => {
                if !show_hidden && (info.is_hidden() || is_hidden_name(&info.name().to_string_lossy()))
                {
                    continue;
                }
                let child = enumerator.child(&info);
                if let Some(entry) = entry_from_info(child, &info, false) {
                    entries.push(entry);
                }
            }
            Ok(None) => break,
            Err(e) => return Err(map_gio_error(&e)),
        }
    }
    Ok(entries)
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Parse a freedesktop `.trashinfo` file into (original path, deletion time).
fn parse_trashinfo(text: &str) -> (Option<PathBuf>, Option<i64>) {
    let mut orig = None;
    let mut deleted = None;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("Path=") {
            orig = Some(PathBuf::from(percent_decode(v.trim())));
        } else if let Some(v) = line.strip_prefix("DeletionDate=") {
            deleted = glib::DateTime::from_iso8601(v.trim(), None)
                .ok()
                .map(|dt| dt.to_unix());
        }
    }
    (orig, deleted)
}

/// Directory holding the user's Freedesktop Recycle Bin (`$XDG_DATA_HOME/Trash`).
pub fn trash_dir() -> PathBuf {
    glib::user_data_dir().join("Trash")
}

/// List the user's Recycle Bin by reading the Freedesktop trash directory
/// directly (works even when no GVfs trash daemon is running).
pub fn read_trash(show_hidden: bool) -> Result<Vec<Entry>, FsError> {
    let trash = trash_dir();
    let info_dir = trash.join("info");
    let files_dir = trash.join("files");
    let rd = match std::fs::read_dir(&info_dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return Err(FsError::Permission)
        }
        Err(e) => return Err(FsError::Generic(e.to_string())),
    };
    let mut entries = Vec::new();
    for item in rd.flatten() {
        let info_path = item.path();
        if info_path
            .extension()
            .map(|e| e != "trashinfo")
            .unwrap_or(true)
        {
            continue;
        }
        let stored_name = info_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let stored = files_dir.join(&stored_name);
        let Some(mut entry) = entry_from_path(&stored) else {
            continue;
        };
        let (orig, deleted) = std::fs::read_to_string(&info_path)
            .map(|t| parse_trashinfo(&t))
            .unwrap_or((None, None));
        let display_name = orig
            .as_ref()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| stored_name.clone());
        if !show_hidden && is_hidden_name(&display_name) {
            continue;
        }
        entry.path = None;
        entry.name = display_name;
        entry.orig_path = orig.clone();
        entry.deletion_date = deleted;
        entry.file = gio::File::for_path(&stored);
        entry.icon = gio::content_type_get_icon(&entry.content_type);
        entries.push(entry);
    }
    Ok(entries)
}

pub fn read_location(location: &Location, show_hidden: bool) -> Result<Vec<Entry>, FsError> {
    match location {
        Location::Local(p) => read_local(p, show_hidden),
        // This PC draws its own folders and drives page; it has no flat listing.
        Location::ThisPc => Ok(Vec::new()),
        Location::Trash => read_trash(show_hidden),
    }
}

/// Standard home folder for a user directory, falling back to the default
/// English folder name in `$HOME` when `user-dirs.dirs` is missing (fresh
/// accounts, isolated test environments, ...).
pub fn special_dir_path(dir: glib::UserDirectory) -> Option<PathBuf> {
    if let Some(p) = glib::user_special_dir(dir) {
        if p.is_dir() {
            return Some(p);
        }
    }
    let name = match dir {
        glib::UserDirectory::Desktop => "Desktop",
        glib::UserDirectory::Documents => "Documents",
        glib::UserDirectory::Downloads => "Downloads",
        glib::UserDirectory::Music => "Music",
        glib::UserDirectory::Pictures => "Pictures",
        glib::UserDirectory::Videos => "Videos",
        _ => return None,
    };
    let p = glib::home_dir().join(name);
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

/// Label shown for an item, hiding the extension when the user turned
/// "Show file name extensions" off (Windows default).
pub fn visible_name(entry: &Entry, show_extensions: bool) -> String {
    if entry.is_dir || show_extensions {
        return entry.name.clone();
    }
    let (stem, ext) = crate::fsops::split_name_ext(&entry.name);
    if ext.is_empty() || stem.is_empty() {
        entry.name.clone()
    } else {
        stem
    }
}

/// Find the stored file in `$XDG_DATA_HOME/Trash/files` for an item that was
/// trashed from `orig` (used to undo a delete).
pub fn find_trashed_stored(orig: &Path) -> Option<PathBuf> {
    let trash = trash_dir();
    let info_dir = trash.join("info");
    let files_dir = trash.join("files");
    let rd = std::fs::read_dir(info_dir).ok()?;
    let mut best: Option<(i64, PathBuf)> = None;
    for item in rd.flatten() {
        let info_path = item.path();
        if info_path
            .extension()
            .map(|e| e != "trashinfo")
            .unwrap_or(true)
        {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&info_path) else {
            continue;
        };
        let (p, deleted) = parse_trashinfo(&text);
        if p.as_deref() != Some(orig) {
            continue;
        }
        let stem = info_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let stored = files_dir.join(stem);
        if std::fs::symlink_metadata(&stored).is_ok() {
            let key = deleted.unwrap_or(0);
            if best.as_ref().map(|(k, _)| key >= *k).unwrap_or(true) {
                best = Some((key, stored));
            }
        }
    }
    best.map(|(_, path)| path)
}

// ----------------------------------------------------------------------
// Drives (used by the This PC view and the sidebar)
// ----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveKind {
    HardDisk,
    Removable,
    Optical,
}

/// A drive or partition shown in This PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveInfo {
    /// "/" for the system drive, otherwise the block device (e.g. "/dev/sda1").
    pub id: String,
    pub name: String,
    pub device: Option<String>,
    pub mount_point: Option<PathBuf>,
    pub fstype: String,
    pub size: u64,
    /// Free bytes; only known while the drive is mounted.
    pub free: Option<u64>,
    pub removable: bool,
    pub kind: DriveKind,
    pub chip: Option<Msg>,
    pub model: Option<String>,
    pub is_root: bool,
}

impl DriveInfo {
    pub fn is_mounted(&self) -> bool {
        self.mount_point.is_some()
    }

    pub fn can_unmount(&self) -> bool {
        self.is_mounted() && !self.is_root
    }

    /// Fraction of the drive that is in use, when mounted and sized.
    pub fn usage(&self) -> Option<f64> {
        if !self.is_mounted() || self.size == 0 {
            return None;
        }
        let free = self.free?;
        Some((1.0 - (free as f64 / self.size as f64)).clamp(0.0, 1.0))
    }

    pub fn icon_name(&self) -> &'static str {
        match self.kind {
            DriveKind::Optical => "media-optical-symbolic",
            DriveKind::Removable => "drive-removable-media-symbolic",
            DriveKind::HardDisk => "drive-harddisk-symbolic",
        }
    }

    pub fn type_label(&self, lang: Lang) -> &'static str {
        t(
            lang,
            match self.kind {
                DriveKind::Optical => Msg::DriveOptical,
                DriveKind::Removable => Msg::DriveRemovable,
                DriveKind::HardDisk => Msg::DriveLocalDisk,
            },
        )
    }

    /// Card subtitle: free space when mounted, otherwise "Not mounted • FS • size".
    pub fn subtitle(&self, lang: Lang) -> String {
        if self.mount_point.is_some() {
            let size = if self.size > 0 {
                self.size
            } else {
                self.free.unwrap_or(0)
            };
            match self.free {
                Some(free) => i18n::free_of(
                    lang,
                    &format_size(free, lang),
                    &format_size(size, lang),
                ),
                None => format_size(size, lang),
            }
        } else {
            i18n::not_mounted_detail(lang, &format_size(self.size, lang), &self.fstype)
        }
    }

    /// Stable signature of the drive topology (ignores changing free space).
    pub fn signature(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.id,
            self.name,
            self.mount_point
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
            self.size,
            self.is_mounted()
        )
    }
}

fn is_user_mount_path(p: &str) -> bool {
    if p.starts_with("/run/media/") || p.starts_with("/media/") || p.starts_with("/mnt/") {
        return true;
    }
    // Self-test hook: lets the built-in test mount fake drives in a temporary
    // directory instead of touching real block devices. Unset in normal use.
    if let Some(root) = std::env::var_os("LRFILES_SELFTEST_MOUNT_ROOT") {
        let root = PathBuf::from(root);
        if !root.as_os_str().is_empty() {
            return Path::new(p).starts_with(&root);
        }
    }
    false
}

#[derive(Deserialize, Default)]
struct LsblkOut {
    #[serde(default)]
    blockdevices: Vec<LsblkDev>,
}

#[derive(Deserialize, Default, Clone)]
struct LsblkDev {
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    fstype: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    mountpoints: Vec<Option<String>>,
    #[serde(default)]
    rm: Option<bool>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    tran: Option<String>,
    #[serde(default)]
    hotplug: Option<bool>,
    #[serde(default)]
    parttype: Option<String>,
    #[serde(default)]
    children: Vec<LsblkDev>,
}

#[derive(Clone, Default)]
struct DevCtx {
    rm: bool,
    hotplug: bool,
    tran: String,
    model: String,
}

#[derive(Default)]
struct RootProbe {
    device: Option<String>,
    fstype: String,
    model: Option<String>,
}

fn lsblk_walk(dev: &LsblkDev, parent: &DevCtx, root: &mut RootProbe, out: &mut Vec<(LsblkDev, DevCtx)>) {
    let ctx = DevCtx {
        rm: dev.rm.unwrap_or(false) || parent.rm,
        hotplug: dev.hotplug.unwrap_or(false) || parent.hotplug,
        tran: match dev.tran.as_deref() {
            Some(s) if !s.trim().is_empty() => s.to_string(),
            _ => parent.tran.clone(),
        },
        model: match dev.model.as_deref() {
            Some(s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => parent.model.clone(),
        },
    };
    let mps: Vec<String> = dev
        .mountpoints
        .iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect();
    if mps.iter().any(|m| m == "/") {
        root.device = dev
            .path
            .clone()
            .or_else(|| Some(format!("/dev/{}", dev.name)));
        root.fstype = dev.fstype.clone().unwrap_or_default();
        root.model = if ctx.model.is_empty() {
            None
        } else {
            Some(ctx.model.clone())
        };
    }
    let leaf = dev.children.is_empty();
    let candidate = leaf
        && matches!(
            dev.kind.as_str(),
            "part" | "disk" | "md" | "lvm" | "crypt"
        );
    if candidate {
        out.push((dev.clone(), ctx.clone()));
    }
    for child in &dev.children {
        lsblk_walk(child, &ctx, root, out);
    }
}

fn drive_from_dev(dev: &LsblkDev, ctx: &DevCtx, lang: Lang, show_unmounted: bool) -> Option<DriveInfo> {
    let mps: Vec<String> = dev
        .mountpoints
        .iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect();
    // Anything mounted as part of the system (/, /boot, /home, /var, ...) is
    // hidden just like Windows hides its hidden system partitions.
    if mps.iter().any(|m| !is_user_mount_path(m)) {
        return None;
    }
    let mount_point = mps.into_iter().next().map(PathBuf::from);
    let fstype = dev.fstype.clone().unwrap_or_default().trim().to_string();
    let lower = fstype.to_lowercase();
    let mut size = dev.size.unwrap_or(0);
    let mut free = None;
    if mount_point.is_none() {
        if !show_unmounted {
            return None;
        }
        if lower.is_empty()
            || lower == "swap"
            || lower == "squashfs"
            || lower == "none"
            || lower.starts_with("crypto")
            || lower == "lvm2_member"
            || lower == "linux_raid_member"
            || lower == "zfs_member"
        {
            return None;
        }
        // EFI system partitions are part of the system, never user drives.
        if dev
            .parttype
            .as_deref()
            .map(|p| p.eq_ignore_ascii_case("c12a7328-f81f-11d2-ba4b-00a0c93ec93b"))
            .unwrap_or(false)
        {
            return None;
        }
        // Hide Windows recovery/tool partitions (small unlabelled NTFS volumes).
        let labelled = dev
            .label
            .as_deref()
            .map(|l| !l.trim().is_empty())
            .unwrap_or(false);
        if lower.contains("ntfs") && size < 2_000_000_000 && (!labelled || size < 900_000_000) {
            return None;
        }
    } else if let Some(mp) = &mount_point {
        if let Some((total, avail)) = free_space(mp) {
            if total > 0 {
                size = total;
            }
            free = Some(avail);
        }
    }
    let removable = ctx.rm
        || ctx.hotplug
        || ctx.tran.eq_ignore_ascii_case("usb")
        || dev.kind == "rom";
    let optical = dev.kind == "rom"
        || lower == "iso9660"
        || lower == "udf";
    let kind = if optical {
        DriveKind::Optical
    } else if removable {
        DriveKind::Removable
    } else {
        DriveKind::HardDisk
    };
    let chip = if removable && !optical {
        Some(Msg::ChipRemovable)
    } else if lower.contains("ntfs") {
        Some(Msg::ChipWindows)
    } else {
        None
    };
    let label = dev
        .label
        .as_deref()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty());
    let name = if let Some(label) = label {
        label
    } else if let Some(mp) = &mount_point {
        mp.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| i18n::drive_default_name(lang, size))
    } else {
        i18n::drive_default_name(lang, size)
    };
    let device = dev
        .path
        .clone()
        .filter(|p| !p.is_empty())
        .or_else(|| Some(format!("/dev/{}", dev.name)));
    let model = if ctx.model.trim().is_empty() {
        None
    } else {
        Some(ctx.model.clone())
    };
    Some(DriveInfo {
        id: device.clone().unwrap_or_else(|| name.clone()),
        name,
        device,
        mount_point,
        fstype: lower,
        size,
        free,
        removable: removable && !optical,
        kind,
        chip,
        model,
        is_root: false,
    })
}

/// Parse the JSON output of `lsblk` into the drives shown in This PC.
/// Always begins with the system drive ("/"). Returns an empty list only
/// when the JSON cannot be parsed.
pub fn parse_lsblk(json: &str, lang: Lang, show_unmounted: bool) -> Vec<DriveInfo> {
    let Ok(parsed) = serde_json::from_str::<LsblkOut>(json) else {
        return Vec::new();
    };
    let mut root_probe = RootProbe::default();
    let mut flat: Vec<(LsblkDev, DevCtx)> = Vec::new();
    for dev in &parsed.blockdevices {
        lsblk_walk(dev, &DevCtx::default(), &mut root_probe, &mut flat);
    }
    let (total, free) = free_space(Path::new("/")).unwrap_or((0, 0));
    let root = DriveInfo {
        id: "/".to_string(),
        name: t(lang, Msg::FileSystem).to_string(),
        device: root_probe.device,
        mount_point: Some(PathBuf::from("/")),
        fstype: root_probe.fstype.trim().to_lowercase(),
        size: total,
        free: if total > 0 { Some(free) } else { None },
        removable: false,
        kind: DriveKind::HardDisk,
        chip: None,
        model: root_probe.model,
        is_root: true,
    };
    let mut drives = vec![root];
    for (dev, ctx) in &flat {
        if let Some(d) = drive_from_dev(dev, ctx, lang, show_unmounted) {
            if drives.iter().any(|x| x.device == d.device && x.mount_point == d.mount_point) {
                continue;
            }
            drives.push(d);
        }
    }
    drives.sort_by(|a, b| {
        b.is_root
            .cmp(&a.is_root)
            .then_with(|| b.is_mounted().cmp(&a.is_mounted()))
            .then_with(|| a.device.cmp(&b.device))
            .then_with(|| a.name.cmp(&b.name))
    });
    drives
}

fn fallback_drives(lang: Lang) -> Vec<DriveInfo> {
    let (total, free) = free_space(Path::new("/")).unwrap_or((0, 0));
    let mut drives = vec![DriveInfo {
        id: "/".to_string(),
        name: t(lang, Msg::FileSystem).to_string(),
        device: None,
        mount_point: Some(PathBuf::from("/")),
        fstype: String::new(),
        size: total,
        free: if total > 0 { Some(free) } else { None },
        removable: false,
        kind: DriveKind::HardDisk,
        chip: None,
        model: None,
        is_root: true,
    }];
    if let Ok(out) = std::process::Command::new("lsblk")
        .args(["-J", "-b", "-o", "NAME,PATH,TYPE,SIZE,FSTYPE,LABEL,MOUNTPOINTS,RM,TRAN,HOTPLUG"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let parsed = parse_lsblk(&text, lang, true);
            if parsed.len() > 1 {
                drives = parsed;
            }
        }
    }
    if drives.len() == 1 {
        // No usable lsblk: fall back to GIO's volume monitor for mounted
        // user volumes so drives still appear on minimal systems.
        let monitor = gio::VolumeMonitor::get();
        for volume in monitor.volumes() {
            let Some(mount) = volume.get_mount() else {
                continue;
            };
            let Some(path) = mount.root().path() else {
                continue;
            };
            if path == Path::new("/") || !path.is_dir() {
                continue;
            }
            let raw_name = volume.name().to_string();
            let name = if raw_name.trim().is_empty() {
                path_display_name(&path, lang)
            } else {
                raw_name
            };
            let (size, free) = match free_space(&path) {
                Some((total, avail)) => (total, Some(avail)),
                None => (0, None),
            };
            let mount_str = path.to_string_lossy().to_string();
            if !(mount_str.starts_with("/run/media/")
                || mount_str.starts_with("/media/")
                || mount_str.starts_with("/mnt/"))
            {
                continue;
            }
            drives.push(DriveInfo {
                id: mount_str.clone(),
                name,
                device: None,
                mount_point: Some(path.clone()),
                fstype: String::new(),
                size,
                free,
                removable: false,
                kind: DriveKind::HardDisk,
                chip: None,
                model: None,
                is_root: false,
            });
        }
        drives.sort_by(|a, b| {
            b.is_root
                .cmp(&a.is_root)
                .then_with(|| b.is_mounted().cmp(&a.is_mounted()))
                .then_with(|| a.name.cmp(&b.name))
        });
    }
    drives
}

/// List the drives connected to this PC. Uses `lsblk`; falls back to the
/// system drive alone when block-device information is unavailable.
pub fn list_drives(lang: Lang, show_unmounted: bool) -> Vec<DriveInfo> {
    let output = std::process::Command::new("lsblk")
        .args([
            "-J",
            "-b",
            "-o",
            "NAME,PATH,TYPE,SIZE,FSTYPE,LABEL,UUID,MOUNTPOINTS,RM,MODEL,PTTYPE,TRAN,HOTPLUG,PARTTYPE",
        ])
        .output();
    if let Ok(out) = output {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let drives = parse_lsblk(&text, lang, show_unmounted);
            if !drives.is_empty() {
                return drives;
            }
        }
    }
    fallback_drives(lang)
}

pub fn drives_signature(drives: &[DriveInfo]) -> String {
    let mut sig = String::new();
    for d in drives {
        sig.push_str(&d.signature());
        sig.push(';');
    }
    sig
}

/// Whether `path` is the root of a mounted drive (including "/").
pub fn is_drive_mount_root(path: &Path) -> bool {
    if path == Path::new("/") {
        return true;
    }
    list_drives(Lang::En, true)
        .iter()
        .any(|d| d.mount_point.as_deref() == Some(path))
}

pub fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.') && name != "." && name != ".."
}

/// Case-insensitive "natural" comparison: `file2` sorts before `file10`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let la: Vec<char> = a.to_lowercase().chars().collect();
    let lb: Vec<char> = b.to_lowercase().chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    while i < la.len() && j < lb.len() {
        let ca = la[i];
        let cb = lb[j];
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let si = i;
            while i < la.len() && la[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < lb.len() && lb[j].is_ascii_digit() {
                j += 1;
            }
            let na: String = la[si..i].iter().collect();
            let nb: String = lb[sj..j].iter().collect();
            let ta = na.trim_start_matches('0');
            let tb = nb.trim_start_matches('0');
            let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            if ca != cb {
                return ca.cmp(&cb);
            }
            i += 1;
            j += 1;
        }
    }
    la.len()
        .cmp(&lb.len())
        .then_with(|| a.cmp(b))
}

fn extension_of(name: &str) -> String {
    let lower = name.to_lowercase();
    if lower.starts_with('.') && lower.matches('.').count() == 1 {
        return String::new();
    }
    for compound in [
        "pkg.tar.zst",
        "pkg.tar.xz",
        "tar.gz",
        "tar.xz",
        "tar.zst",
        "tar.bz2",
        "tar.lz4",
        "tar.lz",
    ] {
        if lower.ends_with(&format!(".{compound}")) {
            return compound.to_string();
        }
    }
    Path::new(&lower)
        .extension()
        .map(|e| e.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub fn type_label(entry: &Entry, lang: Lang) -> String {
    if entry.is_dir {
        return i18n::t(lang, Msg::TypeFolder).to_string();
    }
    let ext = extension_of(&entry.name);
    let known = match ext.as_str() {
        "txt" | "text" | "log" | "nfo" => Some(Msg::TypeText),
        "md" | "markdown" => Some(Msg::TypeMarkdown),
        "pdf" => Some(Msg::TypePdf),
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "tif" | "tiff" | "ico"
        | "heic" | "avif" => Some(Msg::TypeImage),
        "mp3" | "wav" | "flac" | "ogg" | "opus" | "m4a" | "aac" | "wma" | "mid" | "midi" => {
            Some(Msg::TypeAudio)
        }
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "flv" | "m4v" | "mpg" | "mpeg" => {
            Some(Msg::TypeVideo)
        }
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "zst" | "lz4" | "lz" | "tgz"
        | "tbz2" | "txz" | "tar.gz" | "tar.xz" | "tar.zst" | "tar.bz2" | "tar.lz4" | "tar.lz"
        | "pkg.tar.zst" | "pkg.tar.xz" => Some(Msg::TypeArchive),
        "iso" | "img" | "dmg" => Some(Msg::TypeDiscImage),
        "deb" | "rpm" | "apk" | "pkg" | "snap" | "flatpak" | "appimage" => Some(Msg::TypePackage),
        "doc" | "docx" | "odt" | "rtf" | "pages" => Some(Msg::TypeWord),
        "xls" | "xlsx" | "ods" | "numbers" => Some(Msg::TypeExcel),
        "csv" | "tsv" => Some(Msg::TypeCsv),
        "ppt" | "pptx" | "odp" | "key" => Some(Msg::TypePowerPoint),
        "html" | "htm" | "xhtml" | "mhtml" => Some(Msg::TypeHtml),
        "rs" | "py" | "c" | "h" | "cpp" | "hpp" | "cc" | "cxx" | "go" | "java" | "js" | "ts"
        | "jsx" | "tsx" | "css" | "scss" | "json" | "xml" | "yaml" | "yml" | "toml" | "ini"
        | "sh" | "bash" | "zsh" | "fish" | "lua" | "rb" | "php" | "sql" | "vue" | "svelte" => {
            Some(Msg::TypeCode)
        }
        "bin" | "run" | "exe" | "msi" | "bat" | "cmd" | "com" => Some(Msg::TypeApp),
        "desktop" | "lnk" | "url" => Some(Msg::TypeShortcut),
        "ttf" | "otf" | "woff" | "woff2" | "ttc" => Some(Msg::TypeFont),
        _ => None,
    };
    if let Some(msg) = known {
        return i18n::t(lang, msg).to_string();
    }
    if lang == Lang::Ar {
        if ext.is_empty() {
            i18n::t(lang, Msg::TypeFile).to_string()
        } else {
            ext_file(lang, &ext.to_uppercase())
        }
    } else if !entry.content_type.is_empty() {
        let desc = gio::content_type_get_description(&entry.content_type).to_string();
        if !desc.trim().is_empty() && desc != "unknown" && desc != "Unknown" {
            desc
        } else {
            i18n::t(lang, Msg::TypeFile).to_string()
        }
    } else {
        i18n::t(lang, Msg::TypeFile).to_string()
    }
}

pub fn compare_entries(a: &Entry, b: &Entry, key: SortKey) -> Ordering {
    // Folders always come first, in both ascending and descending order.
    if a.is_dir != b.is_dir {
        return b.is_dir.cmp(&a.is_dir);
    }
    let primary = match key {
        SortKey::Name => Ordering::Equal,
        SortKey::DateModified => a
            .modified
            .unwrap_or(0)
            .cmp(&b.modified.unwrap_or(0)),
        SortKey::Type => type_label(a, Lang::En).cmp(&type_label(b, Lang::En)),
        SortKey::Size => a.size.cmp(&b.size),
    };
    if primary == Ordering::Equal {
        natural_cmp(&a.name, &b.name)
    } else {
        primary
    }
}

pub fn sort_entries(entries: &mut Vec<Entry>, key: SortKey, ascending: bool) {
    let (mut dirs, mut files): (Vec<Entry>, Vec<Entry>) =
        entries.drain(..).partition(|e| e.is_dir);
    dirs.sort_by(|a, b| compare_entries(a, b, key));
    files.sort_by(|a, b| compare_entries(a, b, key));
    if !ascending {
        dirs.reverse();
        files.reverse();
    }
    entries.extend(dirs);
    entries.extend(files);
}

pub fn path_display_name(path: &Path, lang: Lang) -> String {
    if path == Path::new("/") {
        return i18n::t(lang, Msg::FileSystem).to_string();
    }
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

/// Breadcrumb trail: `("/", "")` first, then one entry per component.
pub fn breadcrumbs(path: &Path) -> Vec<(PathBuf, String)> {
    let mut out: Vec<(PathBuf, String)> = Vec::new();
    let mut acc = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::RootDir => {
                acc.push("/");
                out.push((acc.clone(), String::new()));
            }
            Component::Normal(name) => {
                acc.push(name);
                out.push((acc.clone(), name.to_string_lossy().to_string()));
            }
            Component::CurDir => {}
            Component::ParentDir => {
                acc.pop();
            }
            Component::Prefix(_) => {}
        }
    }
    if out.is_empty() {
        out.push((PathBuf::from("/"), String::new()));
    }
    out
}

pub fn format_size(bytes: u64, lang: Lang) -> String {
    let units_en = ["bytes", "KB", "MB", "GB", "TB", "PB"];
    let units_ar = ["بايت", "ك.ب", "م.ب", "ج.ب", "ت.ب", "ب.ب"];
    if bytes < 1024 {
        return match lang {
            Lang::En => {
                if bytes == 1 {
                    "1 byte".to_string()
                } else {
                    format!("{bytes} bytes")
                }
            }
            Lang::Ar => format!("{bytes} بايت"),
        };
    }
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < units_en.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let text = if value >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    let text = if let Some(stripped) = text.strip_suffix(".0") {
        stripped.to_string()
    } else {
        text
    };
    let unit_name = match lang {
        Lang::En => units_en[unit],
        Lang::Ar => units_ar[unit],
    };
    format!("{text} {unit_name}")
}

pub fn month_name(lang: Lang, month: i32) -> &'static str {
    const EN: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const AR: [&str; 12] = [
        "يناير",
        "فبراير",
        "مارس",
        "أبريل",
        "مايو",
        "يونيو",
        "يوليو",
        "أغسطس",
        "سبتمبر",
        "أكتوبر",
        "نوفمبر",
        "ديسمبر",
    ];
    let idx = (month.clamp(1, 12) - 1) as usize;
    match lang {
        Lang::En => EN[idx],
        Lang::Ar => AR[idx],
    }
}

pub fn format_datetime(secs: i64, lang: Lang) -> String {
    if secs <= 0 {
        return "—".to_string();
    }
    let dt = match glib::DateTime::from_unix_local(secs) {
        Ok(dt) => dt,
        Err(_) => return "—".to_string(),
    };
    let day = dt.day_of_month();
    let month = month_name(lang, dt.month());
    let year = dt.year();
    let hour24 = dt.hour();
    let minute = dt.minute();
    let hour12 = match hour24 % 12 {
        0 => 12,
        h => h,
    };
    match lang {
        Lang::En => {
            let ampm = if hour24 < 12 { "AM" } else { "PM" };
            format!("{month} {day}, {year}, {hour12}:{minute:02} {ampm}")
        }
        Lang::Ar => {
            let ampm = if hour24 < 12 { "ص" } else { "م" };
            format!("{day} {month} {year}، {hour12}:{minute:02} {ampm}")
        }
    }
}

pub fn system_time_to_unix(t: Option<SystemTime>) -> Option<i64> {
    t.and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
}

pub fn format_permissions(mode: u32) -> String {
    let mut out = String::with_capacity(10);
    let kind = mode & 0o170000;
    out.push(match kind {
        0o040000 => 'd',
        0o120000 => 'l',
        0o060000 => 'b',
        0o020000 => 'c',
        0o010000 => 'p',
        0o140000 => 's',
        _ => '-',
    });
    let triples = [(0o400, 0o200, 0o100), (0o040, 0o020, 0o010), (0o004, 0o002, 0o001)];
    for (r, w, x) in triples {
        out.push(if mode & r != 0 { 'r' } else { '-' });
        out.push(if mode & w != 0 { 'w' } else { '-' });
        out.push(if mode & x != 0 { 'x' } else { '-' });
    }
    // setuid / setgid / sticky
    let mut chars: Vec<char> = out.chars().collect();
    if mode & 0o4000 != 0 {
        chars[3] = if chars[3] == 'x' { 's' } else { 'S' };
    }
    if mode & 0o2000 != 0 {
        chars[6] = if chars[6] == 'x' { 's' } else { 'S' };
    }
    if mode & 0o1000 != 0 {
        chars[9] = if chars[9] == 'x' { 't' } else { 'T' };
    }
    chars.into_iter().collect()
}

pub fn owner_name(uid: u32) -> String {
    lookup_id("/etc/passwd", uid).unwrap_or_else(|| uid.to_string())
}

pub fn group_name(gid: u32) -> String {
    lookup_id("/etc/group", gid).unwrap_or_else(|| gid.to_string())
}

fn lookup_id(file: &str, id: u32) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    for line in text.lines() {
        let mut parts = line.split(':');
        let name = parts.next()?;
        let _pw = parts.next()?;
        if let Some(id_str) = parts.next() {
            if id_str.parse::<u32>().ok() == Some(id) {
                return Some(name.to_string());
            }
        }
    }
    None
}

pub fn free_space(path: &Path) -> Option<(u64, u64)> {
    let file = gio::File::for_path(path);
    let info = file
        .query_filesystem_info(
            "filesystem::size,filesystem::free",
            None::<&gio::Cancellable>,
        )
        .ok()?;
    let total = info.attribute_uint64("filesystem::size");
    let free = info.attribute_uint64("filesystem::free");
    if total == 0 {
        None
    } else {
        Some((total, free))
    }
}

/// Recursively count files, folders and bytes. Symlinked folders are not entered.
pub fn tree_stats(path: &Path, cancel: &AtomicBool) -> (u64, u64, u64) {
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut bytes = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(AtomicOrdering::Relaxed) {
            break;
        }
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => continue,
        };
        for entry in rd.flatten() {
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.is_dir() {
                dirs += 1;
                if !meta.file_type().is_symlink() {
                    stack.push(entry.path());
                }
            } else if meta.is_file() {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    (files, dirs, bytes)
}

/// Like [`search`], but returns the matching paths so the work can run on a
/// worker thread (GIO objects stay on the main thread).
pub fn search_paths(
    root: &Path,
    query: &str,
    show_hidden: bool,
    cancel: &AtomicBool,
    limit: usize,
) -> Vec<PathBuf> {
    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut results: Vec<PathBuf> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(AtomicOrdering::Relaxed) || results.len() >= limit {
            break;
        }
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => continue,
        };
        for entry in rd.flatten() {
            if cancel.load(AtomicOrdering::Relaxed) || results.len() >= limit {
                break;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if !show_hidden && is_hidden_name(&name) {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let is_dir = meta.is_dir();
            if name.to_lowercase().contains(&needle) {
                results.push(path.clone());
            }
            if is_dir && !meta.file_type().is_symlink() {
                stack.push(path);
            }
        }
    }
    results
}

pub fn search(
    root: &Path,
    query: &str,
    show_hidden: bool,
    cancel: &AtomicBool,
    limit: usize,
) -> Vec<Entry> {
    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut results = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(AtomicOrdering::Relaxed) || results.len() >= limit {
            break;
        }
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => continue,
        };
        for entry in rd.flatten() {
            if cancel.load(AtomicOrdering::Relaxed) || results.len() >= limit {
                break;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if !show_hidden && is_hidden_name(&name) {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let is_dir = meta.is_dir();
            if name.to_lowercase().contains(&needle) {
                if let Some(e) = entry_from_path(&path) {
                    results.push(e);
                }
            }
            if is_dir && !meta.file_type().is_symlink() {
                stack.push(path);
            }
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;

    fn temp_dir(tag: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "lrfiles-model-{tag}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path, contents: &[u8]) {
        let mut f = fs::File::create(path).unwrap();
        f.write_all(contents).unwrap();
    }

    #[test]
    fn natural_sorting() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("File2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("a", "A"), Ordering::Greater); // deterministic tie-break
        assert_eq!(natural_cmp("report 01", "report 1"), Ordering::Greater);
        assert_eq!(natural_cmp("image.png", "image.png"), Ordering::Equal);
        assert_eq!(natural_cmp("ملف2", "ملف10"), Ordering::Less);
    }

    #[test]
    fn size_formatting() {
        assert_eq!(format_size(0, Lang::En), "0 bytes");
        assert_eq!(format_size(1, Lang::En), "1 byte");
        assert_eq!(format_size(1024, Lang::En), "1 KB");
        assert_eq!(format_size(1536, Lang::En), "1.5 KB");
        assert_eq!(format_size(5 * 1024 * 1024, Lang::En), "5 MB");
        assert_eq!(format_size(1024, Lang::Ar), "1 ك.ب");
        assert_eq!(format_size(1536, Lang::Ar), "1.5 ك.ب");
        assert_eq!(format_size(1, Lang::Ar), "1 بايت");
    }

    #[test]
    fn date_formatting_has_arabic_months() {
        let tz = glib::TimeZone::local();
        let dt = glib::DateTime::new(&tz, 2024, 3, 15, 13, 45, 0.0).unwrap();
        let ar = format_datetime(dt.to_unix(), Lang::Ar);
        assert!(ar.contains("مارس"), "{ar}");
        assert!(ar.contains("2024"), "{ar}");
        assert!(ar.contains("1:45"), "{ar}");
        assert!(ar.contains('م'), "{ar}");
        let en = format_datetime(dt.to_unix(), Lang::En);
        assert!(en.contains("March"), "{en}");
        assert!(en.contains("1:45"), "{en}");
        assert!(en.contains("PM"), "{en}");
        assert_eq!(format_datetime(0, Lang::En), "—");
    }

    #[test]
    fn type_labels() {
        let dir = temp_dir("types");
        touch(&dir.join("notes.txt"), b"hi");
        touch(&dir.join("photo.PNG"), b"png");
        touch(&dir.join("archive.tar.gz"), b"x");
        touch(&dir.join("blob.xyz"), b"x");
        fs::create_dir(dir.join("folder")).unwrap();

        let folder = entry_from_path(&dir.join("folder")).unwrap();
        assert_eq!(type_label(&folder, Lang::Ar), "مجلد ملفات");
        assert_eq!(type_label(&folder, Lang::En), "File folder");

        let txt = entry_from_path(&dir.join("notes.txt")).unwrap();
        assert_eq!(type_label(&txt, Lang::Ar), "مستند نصي");
        assert_eq!(type_label(&txt, Lang::En), "Text document");

        let png = entry_from_path(&dir.join("photo.PNG")).unwrap();
        assert_eq!(type_label(&png, Lang::Ar), "صورة");

        let tar = entry_from_path(&dir.join("archive.tar.gz")).unwrap();
        assert_eq!(type_label(&tar, Lang::Ar), "مجلد مضغوط");

        let blob = entry_from_path(&dir.join("blob.xyz")).unwrap();
        assert!(type_label(&blob, Lang::Ar).starts_with("ملف "));

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn breadcrumb_trail() {
        let crumbs = breadcrumbs(Path::new("/home/user/Documents"));
        assert_eq!(crumbs[0].0, PathBuf::from("/"));
        assert_eq!(crumbs[0].1, "");
        assert_eq!(crumbs[1].0, PathBuf::from("/home"));
        assert_eq!(crumbs[2].0, PathBuf::from("/home/user"));
        assert_eq!(crumbs[3].0, PathBuf::from("/home/user/Documents"));
        assert_eq!(crumbs[3].1, "Documents");
        assert_eq!(breadcrumbs(Path::new("/")).len(), 1);
    }

    #[test]
    fn directory_listing_and_hidden_files() {
        let dir = temp_dir("listing");
        fs::create_dir(dir.join("beta")).unwrap();
        fs::create_dir(dir.join("alpha")).unwrap();
        touch(&dir.join("file10.txt"), b"10");
        touch(&dir.join("file2.txt"), b"2");
        touch(&dir.join(".hidden"), b"h");

        let visible = read_local(&dir, false).unwrap();
        let names: Vec<String> = visible.iter().map(|e| e.name.clone()).collect();
        assert_eq!(names.len(), 4, "{names:?}");
        assert!(!names.iter().any(|n| n == ".hidden"));

        let all = read_local(&dir, true).unwrap();
        assert_eq!(all.len(), 5);

        let mut sorted = visible;
        sort_entries(&mut sorted, SortKey::Name, true);
        let names: Vec<String> = sorted.iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, vec!["alpha", "beta", "file2.txt", "file10.txt"]);
        assert!(sorted[0].is_dir);
        assert!(sorted[1].is_dir);

        let mut desc = all;
        sort_entries(&mut desc, SortKey::Name, false);
        assert!(desc[0].is_dir, "folders must stay first when descending");
        assert!(desc[1].is_dir);
        assert_eq!(desc[2].name, "file10.txt");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn size_sorting() {
        let dir = temp_dir("sizes");
        touch(&dir.join("small.bin"), b"1");
        touch(&dir.join("big.bin"), &[0u8; 4096]);
        touch(&dir.join("medium.bin"), &[0u8; 100]);
        let mut entries = read_local(&dir, false).unwrap();
        sort_entries(&mut entries, SortKey::Size, true);
        let names: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, vec!["small.bin", "medium.bin", "big.bin"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn recursive_search() {
        let dir = temp_dir("search");
        fs::create_dir_all(dir.join("sub/deeper")).unwrap();
        touch(&dir.join("Report.txt"), b"a");
        touch(&dir.join("sub/report2.txt"), b"b");
        touch(&dir.join("sub/deeper/other.log"), b"c");
        touch(&dir.join("sub/deeper/REPORT-final.txt"), b"d");

        let cancel = AtomicBool::new(false);
        let mut results = search(&dir, "report", false, &cancel, 100);
        sort_entries(&mut results, SortKey::Name, true);
        let names: Vec<String> = results.iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, vec!["REPORT-final.txt", "Report.txt", "report2.txt"]);

        let none = search(&dir, "zzz", false, &cancel, 100);
        assert!(none.is_empty());

        let limited = search(&dir, ".txt", false, &cancel, 2);
        assert_eq!(limited.len(), 2);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn permissions_formatting() {
        assert_eq!(format_permissions(0o040755), "drwxr-xr-x");
        assert_eq!(format_permissions(0o100644), "-rw-r--r--");
        assert_eq!(format_permissions(0o120777), "lrwxrwxrwx");
        assert_eq!(format_permissions(0o104755), "-rwsr-xr-x");
    }

    #[test]
    fn tree_stats_counts() {
        let dir = temp_dir("stats");
        fs::create_dir(dir.join("a")).unwrap();
        fs::create_dir(dir.join("a/b")).unwrap();
        touch(&dir.join("a/one.txt"), &[0u8; 10]);
        touch(&dir.join("two.txt"), &[0u8; 5]);
        let cancel = AtomicBool::new(false);
        let (files, dirs, bytes) = tree_stats(&dir, &cancel);
        assert_eq!(files, 2);
        assert_eq!(dirs, 2);
        assert_eq!(bytes, 15);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn free_space_is_reported() {
        let (total, free) = free_space(Path::new("/")).expect("root filesystem info");
        assert!(total > 0);
        assert!(free <= total);
    }

    #[test]
    fn visible_names_hide_extensions() {
        let dir = temp_dir("visible");
        touch(&dir.join("notes.txt"), b"hi");
        touch(&dir.join("archive.tar.gz"), b"x");
        touch(&dir.join(".bashrc"), b"x");
        fs::create_dir(dir.join("folder.txt")).unwrap();
        let txt = entry_from_path(&dir.join("notes.txt")).unwrap();
        assert_eq!(visible_name(&txt, false), "notes");
        assert_eq!(visible_name(&txt, true), "notes.txt");
        let tar = entry_from_path(&dir.join("archive.tar.gz")).unwrap();
        assert_eq!(visible_name(&tar, false), "archive.tar");
        let hidden = entry_from_path(&dir.join(".bashrc")).unwrap();
        assert_eq!(visible_name(&hidden, false), ".bashrc");
        let folder = entry_from_path(&dir.join("folder.txt")).unwrap();
        assert_eq!(visible_name(&folder, false), "folder.txt");
        fs::remove_dir_all(&dir).ok();
    }

    const LSBLK_FIXTURE: &str = r#"{
      "blockdevices": [
        {"name":"sda","path":"/dev/sda","type":"disk","size":1000000000000,"fstype":null,"label":null,"mountpoints":[],"rm":false,"model":"TEAM SSD","tran":"sata","hotplug":false,"parttype":null,
         "children":[{"name":"sda1","path":"/dev/sda1","type":"part","size":999000000000,"fstype":"ntfs","label":"SSD Data","mountpoints":[],"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":"ebd0a0a2-b9e5-4433-87c0-68b6b72699c7","children":[]}]},
        {"name":"sdb","path":"/dev/sdb","type":"disk","size":64000000000,"fstype":null,"label":null,"mountpoints":[],"rm":false,"model":"USB Stick","tran":"usb","hotplug":true,"parttype":null,
         "children":[
           {"name":"sdb1","path":"/dev/sdb1","type":"part","size":100000000,"fstype":"vfat","label":null,"mountpoints":[],"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":"c12a7328-f81f-11d2-ba4b-00a0c93ec93b","children":[]},
           {"name":"sdb2","path":"/dev/sdb2","type":"part","size":32000000000,"fstype":"exfat","label":"USB","mountpoints":["/run/media/user/USB"],"rm":true,"model":null,"tran":null,"hotplug":false,"parttype":"ebd0a0a2-b9e5-4433-87c0-68b6b72699c7","children":[]}
         ]},
        {"name":"sdc","path":"/dev/sdc","type":"disk","size":500000000000,"fstype":null,"label":null,"mountpoints":[],"rm":false,"model":"NVME","tran":"nvme","hotplug":false,"parttype":null,
         "children":[
           {"name":"sdc1","path":"/dev/sdc1","type":"part","size":800000000,"fstype":"ntfs","label":null,"mountpoints":[],"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":null,"children":[]},
           {"name":"sdc2","path":"/dev/sdc2","type":"part","size":1000000000000,"fstype":"ntfs","label":"SSD Games","mountpoints":["/run/media/user/SSD Games"],"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":"ebd0a0a2-b9e5-4433-87c0-68b6b72699c7","children":[]}
         ]},
        {"name":"sdd","path":"/dev/sdd","type":"disk","size":512000000000,"fstype":null,"label":null,"mountpoints":[],"rm":false,"model":"System SSD","tran":"sata","hotplug":false,"parttype":null,
         "children":[
           {"name":"sdd1","path":"/dev/sdd1","type":"part","size":4000000000,"fstype":"vfat","label":null,"mountpoints":["/boot"],"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":null,"children":[]},
           {"name":"sdd2","path":"/dev/sdd2","type":"part","size":507000000000,"fstype":"btrfs","label":null,"mountpoints":["/var/log","/home","/"],"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":null,"children":[]}
         ]}
      ]
    }"#;

    #[test]
    fn drive_listing_parses_lsblk_and_filters() {
        let all = parse_lsblk(LSBLK_FIXTURE, Lang::En, true);
        assert!(!all.is_empty());
        let root = &all[0];
        assert!(root.is_root && root.is_mounted());
        assert_eq!(root.mount_point.as_deref(), Some(Path::new("/")));
        assert_eq!(root.device.as_deref(), Some("/dev/sdd2"));
        assert_eq!(root.fstype, "btrfs");
        let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
        assert!(names.contains(&"SSD Data"), "{names:?}");
        assert!(names.contains(&"USB"), "{names:?}");
        assert!(names.contains(&"SSD Games"), "{names:?}");
        // EFI partition, recovery partition and system mounts are hidden.
        assert_eq!(names.len(), 4, "{names:?}");
        let data = all.iter().find(|d| d.name == "SSD Data").unwrap();
        assert!(!data.is_mounted());
        assert_eq!(data.chip, Some(Msg::ChipWindows));
        assert!(data.subtitle(Lang::En).contains("Not mounted"));
        assert!(data.usage().is_none());
        let usb = all.iter().find(|d| d.name == "USB").unwrap();
        assert!(usb.is_mounted());
        assert!(usb.removable);
        assert_eq!(usb.kind, DriveKind::Removable);
        assert_eq!(usb.chip, Some(Msg::ChipRemovable));
        assert!(usb.can_unmount());
        assert!(!root.can_unmount());

        let only_mounted = parse_lsblk(LSBLK_FIXTURE, Lang::En, false);
        let names: Vec<&str> = only_mounted.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(!names.contains(&"SSD Data"));
        assert!(names.contains(&"USB") && names.contains(&"SSD Games"));

        // Localisation: unnamed/known names stay stable, chips and subtitles translate.
        let ar = parse_lsblk(LSBLK_FIXTURE, Lang::Ar, true);
        let data_ar = ar.iter().find(|d| d.device.as_deref() == Some("/dev/sda1")).unwrap();
        assert!(data_ar.subtitle(Lang::Ar).contains("غير مُحمَّل"));

        // Invalid JSON yields no drives (caller falls back).
        assert!(parse_lsblk("not json", Lang::En, true).is_empty());
    }

    #[test]
    fn location_this_pc_roundtrips() {
        assert_eq!(Location::from_config("thispc"), Location::ThisPc);
        assert_eq!(Location::ThisPc.to_config(), "thispc");
        assert_eq!(Location::from_config("trash"), Location::Trash);
        assert_eq!(Location::ThisPc.local_path(), None);
        assert_eq!(Location::ThisPc.display_name(Lang::Ar), "هذا الكمبيوتر");
    }

    #[test]
    fn view_and_sort_parsing() {
        assert_eq!(ViewMode::from_str("icons"), ViewMode::Icons);
        assert_eq!(ViewMode::from_str("nonsense"), ViewMode::Details);
        assert_eq!(SortKey::from_str("date"), SortKey::DateModified);
        assert_eq!(SortKey::from_str("nonsense"), SortKey::Name);
        assert_eq!(SortKey::Size.as_str(), "size");
    }
}
