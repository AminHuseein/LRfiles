# Changelog

All notable changes to LRfiles are documented in this file.

## [1.0.2] - 2026-12-31

### Added

- **Percentage progress for copy and move operations.** The progress dialog now measures the total size first and shows a determinate progress bar plus a live percentage (e.g. `42%`), alongside the current file name and item count. Progress is byte-based across files and recursive folders, falls back to item-count progress when the total size is zero, and still supports cancelling. Added unit tests for the progress maths (41 unit tests total).

### Fixed

- **Windows opened from “Show in folder” / AB Download Manager no longer close after a couple of seconds.** The KDE systemd drop-in for `plasma-dolphin.service` now sets `KillMode=process`, so the spawned LRfiles window is not killed when the on-demand `org.freedesktop.FileManager1` D-Bus helper exits.

## [1.0.1] - 2026-12-28

### Fixed

- **Default file manager integration:** opening folders from Brave/Chromium (“Show in folder”), qBittorrent, `xdg-open`, `kde-open`, `gio open` and similar apps now opens LRfiles instead of always falling back to Dolphin.
  - The desktop entry now registers `MimeType=inode/directory;` and uses `Exec=lrfiles %U`; installed launchers point to the absolute binary path with `%U`.
  - LRfiles accepts folder/file paths and `file://` URIs on the command line, opens a file's containing folder and selects the file (`--select`, `--show-properties`).
  - Added the on-demand `org.freedesktop.FileManager1` D-Bus service (`lrfiles --file-manager1`), which handles Chromium/Brave “Show in folder” requests for LRfiles when it is the default, and delegates to the configured default file manager otherwise.
  - Installers install the user D-Bus service, refresh KDE's MIME cache (`kbuildsycoca6`), and on KDE redirect KDE's hidden `plasma-dolphin.service` daemon to the handler via a reversible per-user systemd drop-in. Uninstall restores the Dolphin daemon.
- Added unit tests for FileManager1 argument handling and a GUI self-test check for initial file selection (39 unit tests, 210 self-test checks).

## [1.0.0] - 2026-12-21

First public release of **LRfiles** (Arabic: **ملفات LR**).

### Added

- Windows Explorer–style GTK4 / Rust desktop file manager with tabs, command bar, navigation bar (breadcrumbs + editable path), sidebar, Details / Icons / List views, status bar and custom-drawn window buttons.
- **This PC** page with home folder tiles and drive cards, usage bars, free-space summaries and type chips; optional **Show unmounted drives** filter; mounting/unmounting/ejecting through `udisksctl` with a background worker, drive context menu, drive properties and automatic drive-change polling.
- **Chrome-style tab drag reordering** with floating dragged tab, eased sliding of sibling tabs, gap relocation, settle animation and LTR/RTL support; plus duplicate tab, close other tabs, close tabs to the right, reopen closed tab (`Ctrl+Shift+T`) and tab context menu.
- **Hover and click submenus** (Sort by, View, Language, Theme, Click items as follows, …) rendered as cascading flyouts on the trailing side (right in LTR, left in Arabic RTL), including nested submenus and dark-mode styling.
- **Full Arabic support:** every string translated (`src/i18n.rs`), complete RTL mirroring across sidebar, tabs, bars, views, popovers, context menus and dialogs, Arabic search and natural sorting, Arabic date and plural formatting.
- **File operations:** copy/cut/paste with progress and cancel, new folder/text document, validated rename, delete to Recycle Bin, restore, Empty Recycle Bin, permanent delete, properties dialog with asynchronous folder size, open with default app, Open in Terminal across many terminal emulators, Copy as path, live folder monitoring.
- **Extra features:** Undo (`Ctrl+Z`) for rename/new folder/copy/move/delete-to-trash, Quick Look preview (`Space`), Select none / Invert selection, Show file name extensions, single-click open option, Compress to ZIP and Extract here.
- **Recursive search** in a worker thread with result counts and truncation notice, working in both English and Arabic.
- **Recycle Bin** backed by the Freedesktop Trash specification, with search and empty-trash support.
- **Themes:** Light, Dark and **System** (follows the desktop's colour scheme via the XDG desktop portal, updates live, `GTK_THEME` fallback).
- **Packaging & installation:** distro-aware `install.sh` (user-local and `--system` modes, works from a checkout or standalone), `.desktop` entry and icons, `packaging/build-packages.sh` producing `.deb`, `.rpm`, portable tarballs and a single self-contained one-line installer (`lrfiles-installer.sh`) with embedded binary, launcher and icons.
- **Documentation & tests:** README with screenshot gallery and banner, CONTRIBUTING, CODE_OF_CONDUCT, GitHub Actions CI workflow, 37 unit tests, and a 209-check built-in GUI self-test that also generates screenshots.

### Performance

- Window is presented before folder contents and drives load; slow folders, network mounts or `lsblk` no longer delay the window appearing.
- Replaced `GtkApplication` with `gtk::init()` + `GtkWindow` + `GioSimpleActionGroup` + global `GtkShortcutController`, removing ~60 ms of startup overhead while keeping all shortcuts and desktop identity (`org.lrfiles.LRfiles`).
- Removed repeated synchronous `lsblk` calls from navigation/refresh; drives are cached by signature and updated by the drive watcher or explicit actions.
- GTK theme properties are only assigned when they change.

### Fixed

- Text-field shortcuts (`Ctrl+A/C/X/V`, `Delete`, etc.) now edit focused text fields instead of acting on files.
- Submenus open on hover and are positioned beside their parent row (RTL left / LTR right) instead of overlapping the parent menu.
- Rebranded the project from Cachy Explorer to LRfiles with the new Midnight Glass folder icon.

