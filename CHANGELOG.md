# Changelog

All notable changes to LRfiles are documented in this file.

## [1.2.0] - 2027-01-01

### Added

- **Dolphin-style Properties window (`Alt+Enter`)**: four themed tabs for a single local item, replacing the old single-pane properties window.
  - **General:** large icon, editable filename (renamed on OK), type, **Open with** default application with **Change…** application chooser, location, size and exact bytes, size on disk, created/modified/accessed timestamps; folders keep async recursive size + item count.
  - **Permissions:** Owner / Group / Others access dropdowns (Can View & Modify, Can View Only, Can Modify Only, No Access), **Allow executing file as program** checkbox, working **Advanced Permissions** dialog (per-class Read/Write/Execute plus SUID/SGID/Sticky), and **Ownership** user/group selectors (with `pkexec` fallback when changing owner needs administrator rights).
  - **Checksums:** expected checksum field with **Paste**, async **Calculate** buttons for MD5, SHA1, SHA256 and SHA512 with selectable hash results, and a live **Checksum matches / does not match** indicator.
  - **Details:** type, size, dates, editable **Tags**, 5-star **Rating** and **Comment**, persisted per path in `$XDG_DATA_HOME/lrfiles/metadata.json` and restored when reopened.
  - Fully localised in Arabic (RTL mirrored) and styled for Light, Dark and AMOLED; **OK** applies changes, **Cancel/Esc** closes without them; errors are shown inline.
- Added GUI self-test coverage for all Properties tabs and interactions (258 checks, 46 screenshots) and new properties screenshots.

## [1.1.0] - 2026-12-31

### Added

- **AMOLED theme:** a fourth appearance option (Light / Dark / AMOLED / System) with pure-black (`#000000`) chrome, a slightly lighter near-black content area and near-black surfaces for OLED screens. Available from the Theme submenu and `--theme amoled`, persisted as `"amoled"` in the config.
- **Compact Native dialogs (KDE Breeze–inspired):** About, move to Recycle Bin, permanent delete, Empty Recycle Bin, file conflict, error/message, prompt and progress dialogs now use custom compact themed windows with semantic neutral/primary/danger buttons, RTL Arabic support and dark/AMOLED styling.
- **Stronger permanent-delete warning:** red danger icon/button, explicit “cannot be undone” warning panel, item chips (up to three names plus “+N”), and Cancel focused by default so Enter does not wipe files by accident. Move to Recycle Bin stays a blue primary action with a “restore later” hint.
- **Single-surface dialogs:** removed the inner card border/background and duplicated heading inside Compact Native dialogs, so dialogs are one smooth surface with the icon beside the main message.
- **Type-ahead restarts cleanly:** if extending the current typed prefix matches nothing, the newest letter starts a fresh search immediately (so after `k` selects a file, typing `s` jumps to the first `s` item).
- **Inline rename like Windows Explorer:** pressing `F2` (or Rename) opens an edit box directly inside the file row/icon cell instead of a dialog window. The full name is edited with the extension left unselected, `Enter` or clicking elsewhere commits, `Esc` cancels, invalid/duplicate names show an error without changing the file, and it works in Details, Icons and List views.
- **Type-ahead selection:** typing letters in the file view jumps to the first item whose name starts with that prefix (Arabic included); repeating the same letter cycles through matches.
- **Clear selection:** clicking empty space in a view or pressing `Esc` deselects files; the status bar now shows how many items are selected out of the current folder (`2 of 12 items selected` / `تم تحديد 2 من 12 عنصرًا`).
- **Startup location setting with immediate effect:** choose what a new LRfiles window opens in from **More → Startup location** — Last opened folder, Home, This PC, Desktop, Documents or Downloads. Selecting Home / This PC / Desktop / Documents / Downloads navigates the current window there right away and saves the config immediately, so new windows and the next launch use it without closing the app first (explicit CLI paths still override it).
- **Sidebar polish:** colour-coded icons for Home, Desktop, Documents, Downloads, Pictures, Music, Videos, This PC, drives and Recycle Bin; mounted drives now show a compact usage bar instead of free-space text (full details stay in the tooltip).
- **Details view polish:** columns are fixed-width instead of stretching to fill wide windows, text cells have proper horizontal padding away from the edges, and column widths are resizable by dragging the header edges and saved in the config.
- **AMOLED refinements:** pure-black chrome (title bar, toolbars, sidebar, status bar) with a slightly lighter near-black content area. Disabled toolbar icons (Cut/Copy/Paste/Rename/Delete) are clearly dimmer than enabled bright icons so unavailable actions are obvious, while remaining readable on black.
- **CachyOS / Arch packaging:** added AppStream metainfo, an AUR `lrfiles-bin` package template with generator (`packaging/build-aur.sh`) and a CachyOS Package Installer / AUR publishing guide.
- Added a unit test for startup-location parsing/resolution (42 unit tests total) and self-test coverage for all the new behaviours (248 checks, 43 screenshots).

### Fixed

- Dialogs no longer fall back to GTK's white `AlertDialog` in dark/System/AMOLED themes.
- Desktop entry icon, About content and conflict actions are now consistently themed and localised.
- Background folder-monitor refreshes no longer dismiss an active inline rename box, and item root widgets stay registered after list reloads so context-menu and inline-rename lookups work reliably.
- Disabled toolbar buttons no longer disappear against the AMOLED/black toolbar, while remaining clearly dimmer than enabled buttons so their unavailable state is obvious.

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

