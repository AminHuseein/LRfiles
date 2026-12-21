//! File operations: copy, move, rename, delete, trash, restore and helpers.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use gio::prelude::*;

use crate::i18n::{t, Lang, Msg};
use crate::model::{map_gio_error, FsError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    Slash,
    Invalid,
}

impl NameError {
    pub fn message(self, lang: Lang) -> String {
        match self {
            NameError::Empty => t(lang, Msg::ErrEmptyName).to_string(),
            NameError::Slash => t(lang, Msg::ErrSlash).to_string(),
            NameError::Invalid => t(lang, Msg::ErrInvalidName).to_string(),
        }
    }
}

pub fn validate_name(name: &str) -> Result<(), NameError> {
    if name.trim().is_empty() {
        return Err(NameError::Empty);
    }
    if name.contains('/') || name.contains('\0') {
        return Err(NameError::Slash);
    }
    if name == "." || name == ".." {
        return Err(NameError::Invalid);
    }
    Ok(())
}

/// Split `archive.tar.gz` into (`archive.tar`, `.gz`) and `.bashrc` into (`.bashrc`, "").
pub fn split_name_ext(name: &str) -> (String, String) {
    if name.starts_with('.') && name.matches('.').count() == 1 {
        return (name.to_string(), String::new());
    }
    match name.rfind('.') {
        Some(idx) if idx > 0 => (name[..idx].to_string(), name[idx..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

fn copy_suffix(lang: Lang) -> &'static str {
    match lang {
        Lang::En => " - Copy",
        Lang::Ar => " - نسخة",
    }
}

/// Name to use when pasting an item next to an existing one ("Keep both").
pub fn unique_copy_name(dir: &Path, name: &str, lang: Lang) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let (stem, ext) = split_name_ext(name);
    let base = format!("{stem}{}{ext}", copy_suffix(lang));
    if !dir.join(&base).exists() {
        return base;
    }
    let mut n = 2u32;
    loop {
        let candidate = format!("{stem}{} ({n}){ext}", copy_suffix(lang));
        if !dir.join(&candidate).exists() {
            return candidate;
        }
        n += 1;
    }
}

/// Default name for a new folder, avoiding collisions ("New folder (2)").
pub fn unique_new_folder_name(dir: &Path, lang: Lang) -> String {
    let base = t(lang, Msg::NewFolder);
    if !dir.join(base).exists() {
        return base.to_string();
    }
    let mut n = 2u32;
    loop {
        let candidate = format!("{base} ({n})");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
        n += 1;
    }
}

pub fn new_folder(dir: &Path, name: &str) -> io::Result<PathBuf> {
    let path = dir.join(name);
    fs::create_dir(&path)?;
    Ok(path)
}

pub fn rename_path(path: &Path, new_name: &str) -> io::Result<PathBuf> {
    let parent = path.parent().unwrap_or_else(|| Path::new("/"));
    let dest = parent.join(new_name);
    if dest == path {
        return Ok(dest);
    }
    if dest.exists() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    fs::rename(path, &dest)?;
    Ok(dest)
}

pub fn remove_path(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "operation canceled")
}

fn copy_times(src_meta: &fs::Metadata, dst: &Path) {
    let mut times = fs::FileTimes::new();
    let mut any = false;
    if let Ok(t) = src_meta.modified() {
        times = times.set_modified(t);
        any = true;
    }
    if let Ok(t) = src_meta.accessed() {
        times = times.set_accessed(t);
        any = true;
    }
    if !any {
        return;
    }
    let result = if src_meta.is_dir() {
        fs::File::open(dst)
    } else {
        fs::File::options().write(true).open(dst)
    };
    if let Ok(file) = result {
        let _ = file.set_times(times);
    }
}

fn copy_file(
    src: &Path,
    dst: &Path,
    done: &AtomicU64,
    cancel: &AtomicBool,
) -> io::Result<()> {
    let mut input = fs::File::open(src)?;
    let mut output = fs::File::create(dst)?;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(output);
            let _ = fs::remove_file(dst);
            return Err(cancelled());
        }
        let n = match input.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                drop(output);
                let _ = fs::remove_file(dst);
                return Err(e);
            }
        };
        if let Err(e) = output.write_all(&buf[..n]) {
            drop(output);
            let _ = fs::remove_file(dst);
            return Err(e);
        }
        done.fetch_add(n as u64, Ordering::Relaxed);
    }
    output.flush()?;
    Ok(())
}

pub fn copy_path(
    src: &Path,
    dst: &Path,
    done: &AtomicU64,
    cancel: &AtomicBool,
) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err(cancelled());
    }
    let meta = fs::symlink_metadata(src)?;
    if meta.file_type().is_symlink() {
        let target = fs::read_link(src)?;
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, dst)?;
        }
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            if cancel.load(Ordering::Relaxed) {
                return Err(cancelled());
            }
            let entry = entry?;
            copy_path(
                &entry.path(),
                &dst.join(entry.file_name()),
                done,
                cancel,
            )?;
        }
        fs::set_permissions(dst, meta.permissions())?;
        copy_times(&meta, dst);
    } else {
        copy_file(src, dst, done, cancel)?;
        fs::set_permissions(dst, meta.permissions())?;
        copy_times(&meta, dst);
    }
    Ok(())
}

pub fn move_path(
    src: &Path,
    dst: &Path,
    done: &AtomicU64,
    cancel: &AtomicBool,
) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err(cancelled());
    }
    match fs::rename(src, dst) {
        Ok(()) => {
            if let Ok(meta) = fs::symlink_metadata(dst) {
                done.fetch_add(meta.len(), Ordering::Relaxed);
            }
            Ok(())
        }
        Err(e) => {
            let cross_device = e.kind() == io::ErrorKind::CrossesDevices
                || e.raw_os_error() == Some(18); // EXDEV
            if cross_device {
                copy_path(src, dst, done, cancel)?;
                remove_path(src)?;
                Ok(())
            } else {
                Err(e)
            }
        }
    }
}

/// Lexically normalise a path (no filesystem access, resolves `.` and `..`).
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::RootDir => out.push("/"),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(c) => out.push(c),
            Component::Prefix(_) => {}
        }
    }
    out
}

/// True when `child` is the same as, or inside, `parent`.
pub fn is_same_or_inside(child: &Path, parent: &Path) -> bool {
    let child = normalize(child);
    let parent = normalize(parent);
    child == parent || child.starts_with(&parent)
}

pub fn trash_path(path: &Path) -> Result<(), FsError> {
    let file = gio::File::for_path(path);
    file.trash(None::<&gio::Cancellable>)
        .map_err(|e| map_gio_error(&e))
}

fn map_io_error(e: io::Error) -> FsError {
    match e.kind() {
        io::ErrorKind::NotFound => FsError::NotFound,
        io::ErrorKind::PermissionDenied => FsError::Permission,
        io::ErrorKind::AlreadyExists => FsError::Exists,
        _ => FsError::Generic(e.to_string()),
    }
}

/// For `$XDG_DATA_HOME/Trash/files/<name>` return the matching
/// `$XDG_DATA_HOME/Trash/info/<name>.trashinfo`.
fn trash_info_path_for(file_path: &Path) -> Option<PathBuf> {
    let name = file_path.file_name()?;
    let files_dir = file_path.parent()?;
    if files_dir.file_name()? != "files" {
        return None;
    }
    let trash = files_dir.parent()?;
    if trash.file_name()? != "Trash" {
        return None;
    }
    Some(
        trash
            .join("info")
            .join(format!("{}.trashinfo", name.to_string_lossy())),
    )
}

/// Permanently delete one item from the Recycle Bin (file plus metadata).
pub fn delete_trashed(file: &gio::File) -> Result<(), FsError> {
    if let Some(src) = file.path() {
        let info = trash_info_path_for(&src);
        remove_path(&src).map_err(map_io_error)?;
        if let Some(info) = info {
            match fs::remove_file(&info) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(map_io_error(e)),
            }
        }
        return Ok(());
    }
    file.delete(None::<&gio::Cancellable>)
        .map_err(|e| map_gio_error(&e))
}

pub fn restore_from_trash(
    file: &gio::File,
    orig_path: Option<&Path>,
    lang: Lang,
) -> Result<PathBuf, FsError> {
    let orig = orig_path.ok_or(FsError::NotFound)?;
    let parent = orig.parent().unwrap_or_else(|| Path::new("/"));
    let mut dest = orig.to_path_buf();
    if dest.exists() {
        let name = orig
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "restored".to_string());
        let unique = unique_copy_name(parent, &name, lang);
        dest = parent.join(unique);
    }
    if let Some(p) = dest.parent() {
        if !p.exists() {
            return Err(FsError::NotFound);
        }
    }
    if let Some(src) = file.path() {
        match fs::rename(&src, &dest) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices || e.raw_os_error() == Some(18) => {
                let done = AtomicU64::new(0);
                let cancel = AtomicBool::new(false);
                copy_path(&src, &dest, &done, &cancel).map_err(map_io_error)?;
                remove_path(&src).map_err(map_io_error)?;
            }
            Err(e) => return Err(map_io_error(e)),
        }
        if let Some(info) = trash_info_path_for(&src) {
            let _ = fs::remove_file(info);
        }
        return Ok(dest);
    }
    let target = gio::File::for_path(&dest);
    file.move_(
        &target,
        gio::FileCopyFlags::NONE,
        None::<&gio::Cancellable>,
        None,
    )
    .map_err(|e| map_gio_error(&e))?;
    Ok(dest)
}

pub fn empty_trash() -> Result<u64, FsError> {
    let trash = crate::model::trash_dir();
    let files = trash.join("files");
    let info = trash.join("info");
    let mut count = 0u64;
    let mut first_error: Option<FsError> = None;
    if let Ok(rd) = fs::read_dir(&files) {
        for e in rd.flatten() {
            match remove_path(&e.path()) {
                Ok(()) => count += 1,
                Err(err) => {
                    if first_error.is_none() {
                        first_error = Some(map_io_error(err));
                    }
                }
            }
        }
    }
    if let Ok(rd) = fs::read_dir(&info) {
        for e in rd.flatten() {
            let _ = fs::remove_file(e.path());
        }
    }
    match first_error {
        Some(err) => Err(err),
        None => Ok(count),
    }
}

pub fn open_path(path: &Path) -> Result<(), String> {
    let file = gio::File::for_path(path);
    gio::AppInfo::launch_default_for_uri(&file.uri(), None::<&gio::AppLaunchContext>)
        .map_err(|e| e.message().to_string())
}

pub fn open_in_terminal(dir: &Path) -> Result<(), String> {
    // Terminals commonly shipped across KDE, GNOME, XFCE, MATE, LXQt, etc.
    let candidates: &[(&str, &[&str])] = &[
        ("konsole", &["--workdir"]),
        ("gnome-terminal", &["--working-directory"]),
        ("ptyxis", &["--working-directory"]),
        ("kgx", &["--working-directory"]),
        ("xfce4-terminal", &["--working-directory"]),
        ("mate-terminal", &["--working-directory"]),
        ("tilix", &["--working-directory"]),
        ("terminator", &["--working-directory"]),
        ("qterminal", &["--workdir"]),
        ("lxterminal", &["--working-directory"]),
        ("sakura", &["--working-directory"]),
        ("alacritty", &["--working-directory"]),
        ("kitty", &["--directory"]),
        ("wezterm", &["start", "--cwd"]),
        ("foot", &["--working-directory"]),
        ("xterm", &[]),
    ];
    let dir_str = dir.to_string_lossy().to_string();
    let mut last_err = String::new();
    for (program, args) in candidates {
        let mut cmd = std::process::Command::new(program);
        cmd.args(*args);
        if !args.is_empty() {
            cmd.arg(&dir_str);
        }
        // The child inherits the working directory too (covers xterm and any
        // terminal that ignores its --working-directory flag).
        cmd.current_dir(dir);
        cmd.stdin(std::process::Stdio::null());
        cmd.stdout(std::process::Stdio::null());
        cmd.stderr(std::process::Stdio::null());
        match cmd.spawn() {
            Ok(_) => return Ok(()),
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(last_err)
}

// ----------------------------------------------------------------------
// Archives: "Compress to ZIP" and "Extract here" through installed tools
// ----------------------------------------------------------------------

pub fn find_program(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if let Ok(meta) = fs::metadata(&candidate) {
            if meta.is_file() && meta.permissions().mode() & 0o111 != 0 {
                return Some(candidate);
            }
        }
    }
    None
}

/// 7-Zip executables across distributions (Arch/Debian/Fedora: 7z, 7zz or 7za).
pub(crate) const SEVEN_ZIP_NAMES: &[&str] = &["7z", "7zz", "7za"];

fn first_installed(names: &[&'static str]) -> Option<&'static str> {
    names.iter().copied().find(|n| find_program(n).is_some())
}

pub fn can_compress_zip() -> bool {
    first_installed(SEVEN_ZIP_NAMES).is_some() || find_program("zip").is_some()
}

fn archive_stem(name: &str) -> String {
    let lower = name.to_lowercase();
    for compound in [
        ".tar.gz",
        ".tar.xz",
        ".tar.zst",
        ".tar.bz2",
        ".tar.lz4",
        ".tar.lz",
        ".tgz",
        ".tbz2",
        ".txz",
    ] {
        if lower.ends_with(compound) && name.len() > compound.len() {
            return name[..name.len() - compound.len()].to_string();
        }
    }
    match name.rfind('.') {
        Some(idx) if idx > 0 => name[..idx].to_string(),
        _ => name.to_string(),
    }
}

pub fn is_archive_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    [
        ".zip", ".7z", ".rar", ".tar", ".tar.gz", ".tar.xz", ".tar.zst", ".tar.bz2", ".tar.lz4",
        ".tgz", ".tbz2", ".txz",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

/// Tool that can extract `archive`, or `None` if no suitable tool is installed.
pub fn extract_tool_for(archive: &Path) -> Option<&'static str> {
    let lower = archive
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if lower.ends_with(".zip") {
        if find_program("unzip").is_some() {
            return Some("unzip");
        }
        if let Some(t) = first_installed(SEVEN_ZIP_NAMES) {
            return Some(t);
        }
        if find_program("bsdtar").is_some() {
            return Some("bsdtar");
        }
    } else if lower.ends_with(".tar")
        || lower.ends_with(".tar.gz")
        || lower.ends_with(".tar.xz")
        || lower.ends_with(".tar.bz2")
        || lower.ends_with(".tar.zst")
        || lower.ends_with(".tar.lz4")
        || lower.ends_with(".tgz")
        || lower.ends_with(".tbz2")
        || lower.ends_with(".txz")
    {
        if find_program("tar").is_some() {
            return Some("tar");
        }
        if find_program("bsdtar").is_some() {
            return Some("bsdtar");
        }
        if let Some(t) = first_installed(SEVEN_ZIP_NAMES) {
            return Some(t);
        }
    } else if lower.ends_with(".7z") || lower.ends_with(".rar") {
        if let Some(t) = first_installed(SEVEN_ZIP_NAMES) {
            return Some(t);
        }
        if find_program("bsdtar").is_some() {
            return Some("bsdtar");
        }
    }
    None
}

pub fn can_extract_path(path: &Path) -> bool {
    extract_tool_for(path).is_some()
}

fn run_tool(
    program: &Path,
    args: &[std::ffi::OsString],
    cwd: &Path,
) -> Result<(), String> {
    let out = std::process::Command::new(program)
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let mut detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !stdout.is_empty() {
        if !detail.is_empty() {
            detail.push('\n');
        }
        detail.push_str(&stdout);
    }
    if detail.is_empty() {
        detail = format!("{} exited with {}", program.display(), out.status);
    }
    let lines: Vec<&str> = detail.lines().collect();
    let start = lines.len().saturating_sub(4);
    Err(lines[start..].join("\n"))
}

/// Compress selected items (names relative to `dir`) into a new ZIP archive in `dir`.
pub fn compress_to_zip(dir: &Path, names: &[String], lang: Lang) -> Result<PathBuf, String> {
    if names.is_empty() {
        return Err(t(lang, Msg::ErrCompress).to_string());
    }
    let (program_name, program) = if let Some(name) = first_installed(SEVEN_ZIP_NAMES) {
        ("7z", find_program(name).ok_or_else(|| t(lang, Msg::ErrCompress).to_string())?)
    } else if let Some(p) = find_program("zip") {
        ("zip", p)
    } else {
        return Err(t(lang, Msg::ErrCompress).to_string());
    };
    let stem = if names.len() == 1 {
        // For "sub/file.txt" name the archive after the file itself ("file.zip").
        let base = Path::new(&names[0])
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| names[0].clone());
        archive_stem(&base)
    } else {
        t(lang, Msg::ArchiveName).to_string()
    };
    let stem = if stem.trim().is_empty() {
        t(lang, Msg::ArchiveName).to_string()
    } else {
        stem
    };
    let mut file_name = format!("{stem}.zip");
    let mut n = 2u32;
    while dir.join(&file_name).exists() {
        file_name = format!("{stem} ({n}).zip");
        n += 1;
    }
    let archive_path = dir.join(&file_name);
    let mut args: Vec<std::ffi::OsString> = Vec::new();
    if program_name == "7z" {
        args.push("a".into());
        args.push("-tzip".into());
        args.push("-y".into());
        args.push(archive_path.clone().into_os_string());
        args.push("--".into());
        for name in names {
            args.push(std::ffi::OsString::from(name));
        }
    } else {
        args.push("-r".into());
        args.push("-q".into());
        args.push(archive_path.clone().into_os_string());
        args.push("--".into());
        for name in names {
            args.push(std::ffi::OsString::from(name));
        }
    }
    run_tool(&program, &args, dir).map_err(|detail| {
        if detail.trim().is_empty() {
            t(lang, Msg::ErrCompress).to_string()
        } else {
            format!("{}\n{}", t(lang, Msg::ErrCompress), detail)
        }
    })?;
    if !archive_path.exists() {
        return Err(t(lang, Msg::ErrCompress).to_string());
    }
    Ok(archive_path)
}

/// Extract `archive` into a new folder next to it (named after the archive)
/// and return that folder.
pub fn extract_archive(archive: &Path, lang: Lang) -> Result<PathBuf, String> {
    let tool = extract_tool_for(archive).ok_or_else(|| t(lang, Msg::ErrExtract).to_string())?;
    let program = find_program(tool).ok_or_else(|| t(lang, Msg::ErrExtract).to_string())?;
    let parent = archive.parent().unwrap_or_else(|| Path::new("."));
    let file_name = archive
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let base = archive_stem(&file_name);
    let base = if base.trim().is_empty() {
        t(lang, Msg::ArchiveName).to_string()
    } else {
        base
    };
    let mut dir_name = base.clone();
    let mut n = 2u32;
    while parent.join(&dir_name).exists() {
        dir_name = format!("{base} ({n})");
        n += 1;
    }
    let dest = parent.join(&dir_name);
    fs::create_dir_all(&dest).map_err(|e| format!("{}\n{}", t(lang, Msg::ErrExtract), e))?;
    let mut args: Vec<std::ffi::OsString> = Vec::new();
    let res = match tool {
        "unzip" => {
            args.push("-q".into());
            args.push("-o".into());
            args.push(archive.as_os_str().to_os_string());
            args.push("-d".into());
            args.push(dest.as_os_str().to_os_string());
            run_tool(&program, &args, parent)
        }
        "tar" | "bsdtar" => {
            args.push("-xf".into());
            args.push(archive.as_os_str().to_os_string());
            args.push("-C".into());
            args.push(dest.as_os_str().to_os_string());
            run_tool(&program, &args, parent)
        }
        _ => {
            args.push("x".into());
            args.push("-y".into());
            args.push(format!("-o{}", dest.to_string_lossy()).into());
            args.push(archive.as_os_str().to_os_string());
            run_tool(&program, &args, parent)
        }
    };
    res.map_err(|detail| {
        if detail.trim().is_empty() {
            t(lang, Msg::ErrExtract).to_string()
        } else {
            format!("{}\n{}", t(lang, Msg::ErrExtract), detail)
        }
    })?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "lrfiles-ops-{tag}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, contents: &[u8]) {
        fs::write(path, contents).unwrap();
    }

    #[test]
    fn name_validation() {
        assert_eq!(validate_name(""), Err(NameError::Empty));
        assert_eq!(validate_name("   "), Err(NameError::Empty));
        assert_eq!(validate_name("a/b"), Err(NameError::Slash));
        assert_eq!(validate_name(".."), Err(NameError::Invalid));
        assert!(validate_name("تقرير 2026.txt").is_ok());
        assert_eq!(
            NameError::Slash.message(Lang::Ar),
            "لا يمكن أن يحتوي الاسم على «/»."
        );
    }

    #[test]
    fn extension_splitting() {
        assert_eq!(
            split_name_ext("photo.jpg"),
            ("photo".to_string(), ".jpg".to_string())
        );
        assert_eq!(
            split_name_ext(".bashrc"),
            (".bashrc".to_string(), String::new())
        );
        assert_eq!(
            split_name_ext("archive.tar.gz"),
            ("archive.tar".to_string(), ".gz".to_string())
        );
        assert_eq!(
            split_name_ext("README"),
            ("README".to_string(), String::new())
        );
    }

    #[test]
    fn unique_names() {
        let dir = temp_dir("unique");
        write(&dir.join("report.txt"), b"x");
        write(&dir.join("report - Copy.txt"), b"x");
        let name = unique_copy_name(&dir, "report.txt", Lang::En);
        assert_eq!(name, "report - Copy (2).txt");

        let ar = unique_copy_name(&dir, "report.txt", Lang::Ar);
        assert_eq!(ar, "report - نسخة.txt");

        let folder = unique_new_folder_name(&dir, Lang::En);
        assert_eq!(folder, "New folder");
        fs::create_dir(dir.join("New folder")).unwrap();
        assert_eq!(unique_new_folder_name(&dir, Lang::En), "New folder (2)");
        assert_eq!(unique_new_folder_name(&dir, Lang::Ar), "مجلد جديد");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn copy_files_and_folders() {
        let dir = temp_dir("copy");
        let src = dir.join("src");
        fs::create_dir_all(src.join("nested")).unwrap();
        write(&src.join("a.txt"), b"hello");
        write(&src.join("nested/b.bin"), &[7u8; 300_000]);

        let dst = dir.join("dst");
        let done = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        copy_path(&src, &dst, &done, &cancel).unwrap();

        assert_eq!(fs::read_to_string(dst.join("a.txt")).unwrap(), "hello");
        assert_eq!(fs::read(dst.join("nested/b.bin")).unwrap().len(), 300_000);
        assert!(done.load(Ordering::Relaxed) >= 300_005);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn copy_can_be_canceled() {
        let dir = temp_dir("cancel");
        let src = dir.join("src.bin");
        write(&src, &[0u8; 1024]);
        let dst = dir.join("dst.bin");
        let done = AtomicU64::new(0);
        let cancel = AtomicBool::new(true);
        let err = copy_path(&src, &dst, &done, &cancel).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert!(!dst.exists());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn move_and_rename() {
        let dir = temp_dir("move");
        write(&dir.join("one.txt"), b"1");
        let dst = dir.join("two.txt");
        let done = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        move_path(&dir.join("one.txt"), &dst, &done, &cancel).unwrap();
        assert!(!dir.join("one.txt").exists());
        assert_eq!(fs::read_to_string(&dst).unwrap(), "1");

        let renamed = rename_path(&dst, "three.txt").unwrap();
        assert_eq!(renamed, dir.join("three.txt"));
        assert!(renamed.exists());

        write(&dir.join("conflict.txt"), b"x");
        let err = rename_path(&renamed, "conflict.txt").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);

        assert_eq!(
            rename_path(&renamed, "three.txt").unwrap(),
            dir.join("three.txt")
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn new_folder_and_remove() {
        let dir = temp_dir("newfolder");
        let folder = new_folder(&dir, "جديد").unwrap();
        assert!(folder.is_dir());
        write(&folder.join("x"), b"x");
        remove_path(&folder).unwrap();
        assert!(!folder.exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn inside_checks() {
        assert!(is_same_or_inside(
            Path::new("/home/user/Documents/x"),
            Path::new("/home/user/Documents")
        ));
        assert!(is_same_or_inside(
            Path::new("/home/user/Documents"),
            Path::new("/home/user/Documents")
        ));
        assert!(!is_same_or_inside(
            Path::new("/home/user/Downloads"),
            Path::new("/home/user/Documents")
        ));
        assert_eq!(
            normalize(Path::new("/home/user/../user/./Documents")),
            PathBuf::from("/home/user/Documents")
        );
    }

    #[test]
    fn preserves_modification_time() {
        let dir = temp_dir("times");
        let src = dir.join("src.txt");
        write(&src, b"x");
        let old = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        let times = fs::FileTimes::new().set_modified(old).set_accessed(old);
        fs::File::options()
            .write(true)
            .open(&src)
            .unwrap()
            .set_times(times)
            .unwrap();

        let dst = dir.join("dst.txt");
        let done = AtomicU64::new(0);
        let cancel = AtomicBool::new(false);
        copy_path(&src, &dst, &done, &cancel).unwrap();
        let modified = fs::metadata(&dst).unwrap().modified().unwrap();
        let secs = modified
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(secs, 1_600_000_000);

        fs::remove_dir_all(&dir).ok();
    }
}
