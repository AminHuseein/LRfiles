//! Windows 11 Explorer–style theme for LRfiles.
//!
//! Layout direction is handled by GTK itself (RTL mirrors widgets
//! automatically), so the stylesheet mostly avoids physical left/right rules.

pub const CSS: &str = r#"
/* ---------- Base ---------- */
window {
  font-family: "Segoe UI", "Noto Sans", "Noto Sans Arabic", "Cantarell", "Adwaita Sans", sans-serif;
  font-size: 13px;
  background-color: #f3f3f3;
  color: #1f1f1f;
}
label { color: #1f1f1f; }
button { background-image: none; text-shadow: none; -gtk-icon-shadow: none; }
entry, searchentry { background-image: none; text-shadow: none; }
checkbutton check, switch slider { background-image: none; }
popover > contents { background-color: #ffffff; color: #1f1f1f; border: none; box-shadow: none; }
popover > arrow { background-color: #ffffff; border: none; }
tooltip { background-color: #ffffff; color: #1f1f1f; }

.explorer-window {
  background-color: #f3f3f3;
}

.explorer-root {
  background-color: #ffffff;
}

/* ---------- Title bar / tabs ---------- */
headerbar.explorer-titlebar {
  min-height: 40px;
  padding: 0;
  margin: 0;
  background-color: #f3f3f3;
  background-image: none;
  border-bottom: 1px solid #e3e3e3;
  box-shadow: none;
}
headerbar.explorer-titlebar > windowhandle,
headerbar.explorer-titlebar windowhandle {
  padding: 0;
  margin: 0;
}
.tabs-row {
  padding: 0;
  margin: 0;
}
.tabs-scroll {
  background: transparent;
  border: none;
}
.tabs {
  padding: 0;
  margin: 0;
}
.tab {
  min-height: 32px;
  margin: 0;
  padding: 0 2px;
  border-radius: 8px 8px 0 0;
  background-color: transparent;
  border: 1px solid transparent;
  border-bottom: none;
}
.tab:hover { background-color: #e9e9e9; }
.tab.active {
  background-color: #f9f9f9;
  border-color: #e0e0e0;
}
/* The tab being dragged floats above the strip like a Chrome tab. */
.tab.dragging {
  background-color: #f9f9f9;
  border: 1px solid #cfcfcf;
  border-radius: 8px;
  box-shadow: 0 3px 8px rgba(0, 0, 0, 0.22);
}
.tab-main {
  padding: 2px 6px;
  min-height: 26px;
  background: transparent;
  border: none;
  box-shadow: none;
}
.tab-main:hover { background: transparent; }
.tab-main label {
  font-size: 12px;
  color: #3a3a3a;
}
.tab.active .tab-main label { color: #111111; font-weight: 600; }
.tab-close {
  min-width: 22px;
  min-height: 22px;
  padding: 1px;
  margin: 0 2px;
  border-radius: 4px;
  background: transparent;
  border: none;
  box-shadow: none;
  opacity: 0.65;
}
.tab-close:hover { background-color: #dcdcdc; opacity: 1; }
.tab-close image { -gtk-icon-size: 12px; }
.tab-add {
  min-width: 30px;
  min-height: 30px;
  margin: 0;
  padding: 2px;
  border-radius: 5px;
  background: transparent;
  border: none;
  box-shadow: none;
}
.tab-add:hover { background-color: #e5e5e5; }

.window-controls { margin: 0; }
.win-btn {
  min-width: 46px;
  min-height: 40px;
  margin: 0;
  padding: 0;
  border-radius: 0;
  background: transparent;
  border: none;
  box-shadow: none;
  color: #1f1f1f;
}
.win-btn:hover { background-color: #e5e5e5; }
.win-btn:active { background-color: #d6d6d6; }
.win-close:hover { background-color: #c42b1c; color: #ffffff; }
.win-close:hover image { color: #ffffff; }
.win-close:active { background-color: #b02418; }
.win-btn image { -gtk-icon-size: 16px; }

/* ---------- Command bar ---------- */
.command-bar {
  background-color: #f9f9f9;
  padding: 6px 8px 2px 8px;
  min-height: 38px;
}
.nav-bar {
  background-color: #f9f9f9;
  border-bottom: 1px solid #e3e3e3;
  padding: 4px 8px 8px 8px;
  min-height: 38px;
}
.icon-button {
  min-width: 34px;
  min-height: 32px;
  padding: 3px;
  margin: 0 1px;
  border-radius: 4px;
  background: transparent;
  border: none;
  box-shadow: none;
}
.icon-button:hover { background-color: #e9e9e9; }
.icon-button:active { background-color: #dedede; }
.icon-button:disabled { opacity: 1; }
.icon-button:disabled:hover { background-color: transparent; }
.icon-button:disabled:active { background-color: transparent; }
.icon-button:disabled image {
  color: #9a9a9a;
  opacity: 1;
  -gtk-icon-filter: none;
}
.icon-button image { -gtk-icon-size: 16px; }

.bar-button {
  min-height: 32px;
  padding: 3px 8px;
  margin: 0 1px;
  border-radius: 4px;
  background: transparent;
  border: none;
  box-shadow: none;
}
.bar-button:hover { background-color: #e9e9e9; }
.bar-button:active { background-color: #dedede; }
.bar-button:disabled { opacity: 0.5; }
.bar-button:disabled:hover { background-color: transparent; }
.bar-button label { font-size: 12.5px; color: #1f1f1f; }
.bar-button image { color: #333333; -gtk-icon-size: 13px; }

.new-button {
  min-height: 32px;
  padding: 3px 10px;
  margin: 0 2px;
  border-radius: 4px;
  background-color: #0067c0;
  background-image: none;
  border: none;
  box-shadow: none;
}
.new-button:hover { background-color: #1975c5; }
.new-button:active { background-color: #005ba8; }
.new-button:disabled { opacity: 0.4; }
.new-button label {
  color: #ffffff;
  font-weight: 600;
  font-size: 12.5px;
}
.new-button image { color: #ffffff; -gtk-icon-size: 13px; }

.toolbar-sep {
  background-color: #dcdcdc;
  min-width: 1px;
  margin: 6px 5px;
}

/* ---------- Address bar ---------- */
.address-bar {
  background-color: #ffffff;
  border: 1px solid #d9d9d9;
  border-radius: 4px;
  min-height: 32px;
  margin: 0 6px;
}
.address-bar:focus-within { border-color: #0067c0; }
.crumbs-scroll {
  background: transparent;
  border: none;
}
.crumbs-scroll > undershoot,
.crumbs-scroll > overshoot { background: none; box-shadow: none; }
.crumbs {
  padding: 2px 4px;
  min-height: 28px;
}
.crumb {
  min-height: 26px;
  padding: 1px 7px;
  margin: 0;
  border-radius: 4px;
  background: transparent;
  border: none;
  box-shadow: none;
}
.crumb:hover { background-color: #eeeeee; }
.crumb:active { background-color: #e2e2e2; }
.crumb label { font-size: 12.5px; color: #202020; }
.crumb-sep { color: #8a8a8a; padding: 0 1px; -gtk-icon-size: 12px; }
.address-entry {
  background: transparent;
  border: none;
  box-shadow: none;
  min-height: 28px;
  padding: 0 8px;
  font-size: 12.5px;
}
.address-entry:focus { outline: none; box-shadow: none; }
.address-entry > text > selection { background-color: #0067c0; color: #ffffff; }

.search-entry {
  min-height: 30px;
  min-width: 220px;
  border-radius: 4px;
  background-color: #ffffff;
  border: 1px solid #d9d9d9;
  font-size: 12.5px;
  margin: 0 2px;
}
.search-entry:focus-within { border-color: #0067c0; }

/* ---------- Sidebar ---------- */
.sidebar-scroll {
  background-color: #f7f7f7;
  border-right: 1px solid #e3e3e3;
  min-width: 212px;
}
.sidebar-scroll > undershoot,
.sidebar-scroll > overshoot { background: none; box-shadow: none; }
.sidebar {
  background-color: transparent;
  padding: 6px 6px 12px 6px;
}
.sidebar row {
  min-height: 32px;
  padding: 0 6px;
  margin: 1px 0;
  border-radius: 5px;
  border: none;
  background-color: transparent;
  background-image: none;
  box-shadow: none;
}
.sidebar row:first-child { min-height: 24px; }
.sidebar row:hover { background-color: #ececec; }
.sidebar row:selected { background-color: #e5f1fb; color: #000000; }
.sidebar row:selected label { color: #000000; }
.sidebar row label { font-size: 12.5px; color: #1f1f1f; }
.sidebar row image { -gtk-icon-size: 16px; color: #444444; }
.sidebar-header {
  font-size: 11.5px;
  font-weight: 700;
  color: #666666;
  padding: 10px 10px 4px 10px;
}
.sidebar-drive-name { font-size: 12.5px; }
.sidebar-space {
  font-size: 11px;
  color: #777777;
}
.sidebar-drive-usage {
  min-height: 4px;
  padding: 0;
  margin: 0;
  background: none;
  border: none;
  box-shadow: none;
}
.sidebar-drive-usage trough {
  min-height: 4px;
  padding: 0;
  border: none;
  border-radius: 2px;
  background-color: #dfe3e8;
  background-image: none;
  box-shadow: none;
}
.sidebar-drive-usage progress {
  min-height: 4px;
  border-radius: 2px;
  background-color: #2f9fe0;
  background-image: none;
  box-shadow: none;
}

/* ---------- File views ---------- */
.file-area { background-color: #ffffff; }
columnview, gridview, listview, listbox { background-color: transparent; }
.view-scroll {
  background-color: #ffffff;
  border: none;
}
.view-scroll > undershoot,
.view-scroll > overshoot { background: none; box-shadow: none; }

.details-header {
  background-color: #ffffff;
  border-bottom: 1px solid #e3e3e3;
  padding: 0 2px;
  min-height: 30px;
}
.header-sort {
  background: transparent;
  border: none;
  box-shadow: none;
  border-radius: 0;
  padding: 4px 8px;
  min-height: 28px;
}
.header-sort:hover { background-color: #f0f0f0; }
.header-sort label {
  font-size: 12px;
  font-weight: 500;
  color: #5a5a5a;
}
.header-sort image { color: #5a5a5a; -gtk-icon-size: 12px; }

columnview {
  background-color: #ffffff;
  font-size: 12.5px;
}
columnview > header {
  background: transparent;
  border: none;
  min-height: 0;
  padding: 0;
  margin: 0;
  opacity: 0;
}
columnview > header > button,
columnview > header > button > * {
  min-height: 0;
  min-width: 0;
  padding: 0;
  margin: 0;
  border: none;
  background: transparent;
  box-shadow: none;
  font-size: 0;
}
columnview row {
  min-height: 30px;
  border-radius: 4px;
  border: none;
  padding: 0 2px;
}
columnview row:hover { background-color: #f3f3f3; }
columnview row:selected { background-color: #cce8ff; color: #000000; }
columnview row:selected label { color: #000000; }
columnview cell { padding: 0 1px; }
columnview cell .file-item { padding-left: 8px; padding-right: 8px; }

gridview {
  background-color: #ffffff;
  padding: 6px;
}
gridview child {
  padding: 0;
  margin: 0;
  border-radius: 6px;
  border: none;
}
gridview child:selected { background-color: #cce8ff; color: #000000; }
gridview child:selected label { color: #000000; }
.grid-item {
  padding: 8px 6px;
  border-radius: 6px;
}
gridview child:hover .grid-item { background-color: #f3f3f3; }
gridview child:selected .grid-item { background-color: #cce8ff; }

listview {
  background-color: #ffffff;
  padding: 2px 4px;
}
listview row {
  min-height: 28px;
  border-radius: 4px;
  border: none;
}
listview row:hover { background-color: #f3f3f3; }
listview row:selected { background-color: #cce8ff; color: #000000; }
listview row:selected label { color: #000000; }
.list-row {
  padding: 2px 4px;
  min-height: 26px;
}
.list-path {
  font-size: 11.5px;
  color: #8a8a8a;
}
/* Inline rename entry (F2) — replaces the item label in place */
entry.inline-rename {
  min-height: 22px;
  padding: 0 4px;
  margin: 0;
  border-radius: 3px;
  border: 1px solid #0067c0;
  background-color: #ffffff;
  background-image: none;
  color: #000000;
  font-size: 12.5px;
  box-shadow: none;
  outline: none;
}
entry.inline-rename:focus { border-color: #0067c0; box-shadow: none; }
gridview entry.inline-rename { min-width: 0; padding: 0 3px; }

.file-name { font-size: 12.5px; }
.folder-icon { color: #e5a50a; }
.dark .folder-icon { color: #f5c451; }
.file-meta { font-size: 12px; color: #3c3c3c; }
.grid-label { font-size: 12px; }
.grid-path { font-size: 10.5px; color: #8a8a8a; }
.dim { color: #6a6a6a; }
.cut { opacity: 0.45; }

/* ---------- Placeholder / empty states ---------- */
.placeholder {
  background-color: #ffffff;
}
.placeholder image { opacity: 0.35; }
.placeholder-label {
  font-size: 14px;
  color: #5f5f5f;
}
.placeholder-detail {
  font-size: 12px;
  color: #8a8a8a;
}

/* ---------- Status bar ---------- */
.status-bar {
  background-color: #f9f9f9;
  border-top: 1px solid #e3e3e3;
  padding: 2px 10px;
  min-height: 26px;
}
.status-bar label { font-size: 11.5px; color: #4a4a4a; }
.status-bar spinner { color: #0067c0; -gtk-icon-size: 14px; }

/* ---------- Popover menus ---------- */
popover.menu {
  background: none;
  border: none;
  padding: 0;
  margin: 0;
  box-shadow: none;
}
popover.menu > contents {
  background-color: #ffffff;
  border: 1px solid #d9d9d9;
  border-radius: 8px;
  padding: 4px;
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.18);
  min-width: 200px;
}
.menu-item {
  min-height: 28px;
  padding: 3px 10px;
  border-radius: 5px;
  background: transparent;
  border: none;
  box-shadow: none;
}
.menu-item:hover { background-color: #f0f0f0; }
.menu-item:active { background-color: #e4e4e4; }
.menu-item:disabled { opacity: 0.4; }
.menu-item label { font-size: 12.5px; color: #1f1f1f; }
.menu-item image { color: #444444; -gtk-icon-size: 16px; }
.menu-check { color: #0067c0; font-weight: 700; font-size: 12px; }
.menu-accel { color: #8a8a8a; font-size: 11.5px; }
.menu-header {
  font-size: 11px;
  font-weight: 700;
  color: #777777;
  padding: 6px 10px 3px 10px;
}
.menu-sep {
  background-color: #e8e8e8;
  min-height: 1px;
  margin: 4px 6px;
}

/* ---------- Dialogs (Compact Native) ---------- */
window.dialog-window { background-color: #f5f6f7; }
window.dialog-window headerbar,
window.dialog-window .titlebar {
  background-color: #f5f6f7;
  background-image: none;
  border: none;
  box-shadow: none;
}
.dialog-card {
  background-color: transparent;
  border: none;
  border-radius: 0;
  padding: 18px 20px 16px 20px;
}
.dialog-head { min-height: 36px; }
.dialog-title { font-size: 15px; font-weight: 600; color: #232629; }
.dialog-subtitle { font-size: 12px; color: #5f666c; }
.dialog-text { font-size: 13px; color: #3f474d; }
.dialog-message { font-size: 14px; font-weight: 500; color: #232629; }
.dialog-note { font-size: 12px; color: #5f666c; }
.dialog-meta { font-size: 11.5px; color: #5f666c; }
.dialog-meta link { color: #1b8dc4; }
.dialog-error { font-size: 12px; font-weight: 500; color: #c03645; }
.dialog-icon-tile {
  min-width: 36px;
  min-height: 36px;
  border-radius: 6px;
  background-color: #e9eef2;
  color: #1b7fad;
}
.dialog-icon-tile image { -gtk-icon-size: 20px; }
.dialog-icon-tile.warn { background-color: #e8eef3; color: #2a80a9; }
.dialog-icon-tile.danger { background-color: #fbeaec; color: #c03645; }
.dialog-icon-tile.app { background-color: transparent; border-radius: 7px; }
.dialog-app-icon { border-radius: 8px; }
.dialog-warning-box {
  background-color: #fdf2f3;
  border: 1px solid #f2c4c9;
  border-radius: 5px;
  padding: 7px 9px;
  color: #b3313f;
  font-size: 12px;
  font-weight: 500;
}
.dialog-warning-box image { color: #da4453; }
.dialog-chip {
  padding: 2px 8px;
  border-radius: 5px;
  background-color: #eff0f1;
  border: 1px solid #c9ced3;
  color: #4a5158;
  font-size: 11px;
  font-weight: 500;
}
.dialog-actions { margin-top: 4px; }
.dialog-btn {
  min-height: 30px;
  padding: 0 13px;
  border-radius: 4px;
  border: 1px solid #c9ced3;
  background-color: #eff0f1;
  background-image: none;
  color: #232629;
  font-size: 12.5px;
  font-weight: 500;
  box-shadow: none;
  text-shadow: none;
}
.dialog-btn:hover { background-color: #e2e4e6; }
.dialog-btn:active { background-color: #d6d9dc; }
.dialog-btn:focus-visible { outline: 2px solid #3daee9; outline-offset: 1px; }
.dialog-btn.primary { background-color: #3daee9; border-color: #3daee9; color: #ffffff; font-weight: 600; }
.dialog-btn.primary:hover { background-color: #2b9ad3; border-color: #2b9ad3; }
.dialog-btn.primary:active { background-color: #2388bd; }
.dialog-btn.danger { background-color: #da4453; border-color: #da4453; color: #ffffff; font-weight: 600; }
.dialog-btn.danger:hover { background-color: #c63745; border-color: #c63745; }
.dialog-btn.danger:active { background-color: #b02f3c; }
.dialog-card entry {
  min-height: 30px;
  border-radius: 4px;
  border: 1px solid #c9ced3;
  background-color: #ffffff;
  color: #232629;
}
.dialog-card entry:focus-within { border-color: #3daee9; }
.prop-header { padding-bottom: 4px; }
.prop-key { font-size: 12.5px; color: #666666; }
.prop-value { font-size: 12.5px; color: #1f1f1f; }
.prop-name { font-size: 16px; font-weight: 600; color: #1f1f1f; }
.prop-icon { margin: 2px 12px 2px 0; }
.prop-sep { background-color: #e6e6e6; min-height: 1px; margin: 4px 0; }
.progress-bar { min-height: 10px; border-radius: 5px; }
progressbar progress { background-color: #0067c0; border-radius: 5px; }
progressbar trough { background-color: #e8e8e8; border-radius: 5px; min-height: 10px; }
.progress-percent { font-size: 12px; font-weight: 700; color: #0067c0; }
.cancel-op { min-height: 30px; padding: 3px 16px; }

/* ---------- This PC (folders + drives) ---------- */
.thispc-scroll, .thispc-content { background-color: transparent; }
.pc-section-title { font-size: 13.5px; font-weight: 600; color: #1f1f1f; }
.pc-folder-tile {
  background-color: #f5f5f5;
  background-image: none;
  border: 1px solid #e6e6e6;
  border-radius: 10px;
  padding: 10px 14px;
  min-height: 56px;
  box-shadow: none;
  text-shadow: none;
}
.pc-folder-tile:hover { background-color: #ececec; }
.pc-folder-tile:active { background-color: #e2e2e2; }
.pc-folder-tile label, .pc-folder-label { font-size: 13px; font-weight: 500; color: #1f1f1f; }
.pc-folder-icon { color: #e5a50a; -gtk-icon-size: 32px; }
.pc-check { font-size: 12.5px; color: #1f1f1f; }
.pc-check label { color: #1f1f1f; font-size: 12.5px; }
.pc-check check { background-image: none; }
.drive-card {
  background-color: #ffffff;
  background-image: none;
  border: 1px solid #e2e2e2;
  border-radius: 8px;
  padding: 14px 16px;
  min-height: 80px;
  box-shadow: none;
  text-shadow: none;
}
.drive-card:hover { background-color: #f7f7f7; border-color: #d2d2d2; }
.drive-card:active { background-color: #efefef; }
.drive-card label { color: #1f1f1f; }
.drive-name { font-size: 14px; font-weight: 600; color: #1f1f1f; }
.drive-unmounted .drive-name { color: #444444; }
.drive-chip {
  font-size: 11px;
  color: #333333;
  background-color: #efefef;
  border-radius: 10px;
  padding: 1px 8px;
  min-height: 16px;
}
.drive-subtitle { font-size: 12px; color: #5a5a5a; }
.drive-icon { color: #4a4a4a; -gtk-icon-size: 40px; }
.drive-usage { min-height: 6px; }
.drive-card progressbar trough { min-height: 6px; border-radius: 3px; background-color: #e6e6e6; }
.drive-card progressbar progress { min-height: 6px; border-radius: 3px; background-color: #0067c0; }
.drive-card progressbar.drive-full progress { background-color: #d13438; }
.drive-eject {
  background-color: transparent;
  background-image: none;
  border: none;
  box-shadow: none;
  border-radius: 4px;
  min-height: 26px;
  min-width: 26px;
  padding: 4px;
  opacity: 0.8;
}
.drive-eject:hover { background-color: #ebebeb; opacity: 1; }
.drive-eject image { -gtk-icon-size: 16px; color: #333333; }
.sidebar row.sidebar-thispc label { font-weight: 600; }
.sidebar row.drive-unmounted label { color: #6a6a6a; }
.sidebar row.drive-unmounted:selected label { color: #000000; }

/* ---------- Quick Look ---------- */
.ql-meta { font-size: 12px; color: #666666; }
.ql-body { min-height: 320px; }
.ql-scroll { background-color: #fafafa; border: 1px solid #e6e6e6; border-radius: 6px; }
.ql-text { font-family: monospace; font-size: 12.5px; color: #1f1f1f; background-color: transparent; }
.ql-text text { background-color: transparent; color: #1f1f1f; }
.ql-image { background-color: #f5f5f5; border-radius: 6px; }

/* ---------- Dark theme ---------- */
.dark { color: #f0f0f0; }
.dark label { color: #f0f0f0; }
.dark popover > contents, .dark popover > arrow, .dark tooltip { background-color: #2b2b2b; color: #f0f0f0; }
.dark .sidebar row { background-color: transparent; background-image: none; }
window.dark, .dark.explorer-window { background-color: #202020; }
.dark headerbar.explorer-titlebar {
  background-color: #202020;
  border-bottom-color: #333333;
}
.dark .explorer-root { background-color: #1e1e1e; }
.dark .tab:hover { background-color: #2c2c2c; }
.dark .tab.active { background-color: #2b2b2b; border-color: #3c3c3c; }
.dark .tab.dragging {
  background-color: #303030;
  border-color: #4a4a4a;
  box-shadow: 0 3px 9px rgba(0, 0, 0, 0.55);
}
.dark .tab-main label { color: #cfcfcf; }
.dark .tab.active .tab-main label { color: #ffffff; }
.dark .tab-close:hover { background-color: #404040; }
.dark .tab-add:hover { background-color: #303030; }
.dark .win-btn { color: #f0f0f0; }
.dark .win-btn:hover { background-color: #333333; }
.dark .win-btn:active { background-color: #3d3d3d; }
.dark .win-close:hover { background-color: #c42b1c; }

.dark .command-bar,
.dark .nav-bar { background-color: #272727; }
.dark .nav-bar { border-bottom-color: #3a3a3a; }
.dark .icon-button:hover { background-color: #343434; }
.dark .icon-button:active { background-color: #3d3d3d; }
.dark .icon-button:disabled { opacity: 1; }
.dark .icon-button:disabled:hover,
.dark .icon-button:disabled:active { background-color: transparent; }
.dark .icon-button:disabled image {
  color: #777777;
  opacity: 1;
  -gtk-icon-filter: none;
}
.dark .bar-button:disabled { opacity: 0.5; }
.dark .bar-button:disabled:hover { background-color: transparent; }
.dark .bar-button:hover { background-color: #343434; }
.dark .bar-button:active { background-color: #3d3d3d; }
.dark .bar-button label { color: #f0f0f0; }
.dark .bar-button image { color: #d0d0d0; }
.dark .new-button { background-color: #0067c0; background-image: none; }
.dark .new-button:hover { background-color: #1975c5; }
.dark .toolbar-sep { background-color: #444444; }
.dark .address-bar { background-color: #2f2f2f; border-color: #4a4a4a; }
.dark .address-bar:focus-within { border-color: #4cc2ff; }
.dark .crumb:hover { background-color: #3a3a3a; }
.dark .crumb:active { background-color: #444444; }
.dark .crumb label { color: #e8e8e8; }
.dark .crumb-sep { color: #9a9a9a; }
.dark .address-entry { color: #f0f0f0; background: transparent; }
.dark .search-entry { background-color: #2f2f2f; border-color: #4a4a4a; color: #f0f0f0; }
.dark .search-entry:focus-within { border-color: #4cc2ff; }

.dark .sidebar-scroll { background-color: #232323; border-right-color: #3a3a3a; }
.dark .sidebar row:hover { background-color: #303030; }
.dark .sidebar row:selected { background-color: #2a4d69; }
.dark .sidebar row:selected label { color: #ffffff; }
.dark .sidebar row label { color: #e8e8e8; }
.dark .sidebar row image { color: #c8c8c8; }
.dark .sidebar-header { color: #9a9a9a; }
.dark .sidebar-space { color: #9a9a9a; }
.dark .sidebar-drive-usage trough { background-color: #3a3a3a; }
.dark .sidebar-drive-usage progress { background-color: #4cc2ff; }

.dark .file-area,
.dark .view-scroll,
.dark .details-header,
.dark columnview,
.dark gridview,
.dark listview,
.dark .placeholder { background-color: #1e1e1e; }
.dark .details-header { border-bottom-color: #3a3a3a; }
.dark .header-sort:hover { background-color: #2c2c2c; }
.dark .header-sort label { color: #b8b8b8; }
.dark .header-sort image { color: #b8b8b8; }
.dark columnview row:hover,
.dark listview row:hover { background-color: #2c2c2c; }
.dark columnview row:selected,
.dark listview row:selected,
.dark gridview child:selected { background-color: #2a4d69; color: #ffffff; }
.dark columnview row:selected label,
.dark listview row:selected label,
.dark gridview child:selected label { color: #ffffff; }
.dark gridview child:hover .grid-item { background-color: #2c2c2c; }
.dark gridview child:selected .grid-item { background-color: #2a4d69; }
.dark entry.inline-rename {
  background-color: #1b1f22;
  border-color: #4cc2ff;
  color: #f0f0f0;
}
.dark .file-meta { color: #c0c0c0; }
.dark .dim { color: #9a9a9a; }
.dark .list-path, .dark .grid-path { color: #8f8f8f; }
.dark .placeholder-label { color: #b8b8b8; }
.dark .placeholder-detail { color: #8a8a8a; }

.dark .status-bar { background-color: #272727; border-top-color: #3a3a3a; }
.dark .status-bar label { color: #b8b8b8; }

.dark popover.menu > contents { background-color: #2b2b2b; border-color: #4a4a4a; }
.dark .menu-item:hover { background-color: #3a3a3a; }
.dark .menu-item:active { background-color: #444444; }
.dark .menu-item label { color: #eeeeee; }
.dark .menu-item image { color: #d0d0d0; }
.dark .menu-check { color: #4cc2ff; }
.dark .menu-accel { color: #9a9a9a; }
.dark .menu-header { color: #9a9a9a; }
.dark .menu-sep { background-color: #444444; }

window.dark.dialog-window { background-color: #232629; }
window.dark.dialog-window headerbar,
window.dark.dialog-window .titlebar {
  background-color: #232629;
  background-image: none;
  border: none;
  box-shadow: none;
}
.dark .dialog-card { background-color: transparent; border: none; }
.dark .dialog-title { color: #f1f2f3; }
.dark .dialog-subtitle, .dark .dialog-note, .dark .dialog-meta { color: #a2a8ae; }
.dark .dialog-text { color: #b9bec3; }
.dark .dialog-message { color: #eff0f1; }
.dark .dialog-error { color: #e0707c; }
.dark .dialog-meta link { color: #4cc2ff; }
.dark .dialog-icon-tile { background-color: #2b3238; color: #3daee9; }
.dark .dialog-icon-tile.warn { background-color: #29343c; color: #7cc7ee; }
.dark .dialog-icon-tile.danger { background-color: #39262a; color: #e0707c; }
.dark .dialog-icon-tile.app { background-color: transparent; }
.dark .dialog-warning-box { background-color: #332124; border-color: #5a3037; color: #f2a6ae; }
.dark .dialog-warning-box image { color: #e0707c; }
.dark .dialog-chip { background-color: #2f3439; border-color: #474e55; color: #c2c7cc; }
.dark .dialog-btn { background-color: #2f3439; border-color: #474e55; color: #eff0f1; }
.dark .dialog-btn:hover { background-color: #3a4046; }
.dark .dialog-btn:active { background-color: #444b52; }
.dark .dialog-btn:focus-visible { outline-color: #4cc2ff; }
.dark .dialog-btn.primary { background-color: #3daee9; border-color: #3daee9; color: #042333; }
.dark .dialog-btn.primary:hover { background-color: #5bbcf0; border-color: #5bbcf0; }
.dark .dialog-btn.primary:active { background-color: #2b9ad3; }
.dark .dialog-btn.danger { background-color: #da4453; border-color: #da4453; color: #ffffff; }
.dark .dialog-btn.danger:hover { background-color: #e25866; border-color: #e25866; }
.dark .dialog-btn.danger:active { background-color: #c63745; }
.dark .dialog-card entry { background-color: #1b1f22; border-color: #474e55; color: #f0f0f0; }
.dark .dialog-card entry:focus-within { border-color: #4cc2ff; }
.dark .prop-key { color: #a0a0a0; }
.dark .prop-value { color: #f0f0f0; }
.dark .prop-name { color: #ffffff; }
.dark .prop-sep { background-color: #444444; }
.dark progressbar trough { background-color: #3a3a3a; }
.dark .progress-percent { color: #4cc2ff; }


/* ---------- This PC / Quick Look (dark) ---------- */
.dark .pc-section-title { color: #f2f2f2; }
.dark .pc-folder-tile { background-color: #2b2b2b; border-color: #3c3c3c; }
.dark .pc-folder-tile:hover { background-color: #333333; }
.dark .pc-folder-tile:active { background-color: #3b3b3b; }
.dark .pc-folder-tile label, .dark .pc-folder-label { color: #f0f0f0; }
.dark .pc-folder-icon { color: #f5c451; }
.dark .pc-check, .dark .pc-check label { color: #f0f0f0; }
.dark .drive-card { background-color: #2b2b2b; border-color: #3c3c3c; }
.dark .drive-card:hover { background-color: #333333; border-color: #4a4a4a; }
.dark .drive-card:active { background-color: #3b3b3b; }
.dark .drive-card label { color: #f0f0f0; }
.dark .drive-unmounted .drive-name { color: #c8c8c8; }
.dark .drive-chip { background-color: #3c3c3c; color: #e0e0e0; }
.dark .drive-subtitle { color: #b0b0b0; }
.dark .drive-icon { color: #d0d0d0; }
.dark .drive-card progressbar trough { background-color: #444444; }
.dark .drive-card progressbar progress { background-color: #4cc2ff; }
.dark .drive-card progressbar.drive-full progress { background-color: #ff7b72; }
.dark .drive-eject:hover { background-color: #3c3c3c; }
.dark .drive-eject image { color: #e0e0e0; }
.dark .sidebar row.drive-unmounted label { color: #9a9a9a; }
.dark .sidebar row.drive-unmounted:selected label { color: #ffffff; }
.dark .ql-meta { color: #a0a0a0; }
.dark .ql-scroll { background-color: #242424; border-color: #3c3c3c; }
.dark .ql-text, .dark .ql-text text { color: #f0f0f0; background-color: transparent; }
.dark .ql-image { background-color: #262626; }

/* ---------- Right-to-left tweaks ---------- */
.rtl .sidebar-scroll { border-right: none; border-left: 1px solid #e3e3e3; }
.rtl.dark .sidebar-scroll { border-left-color: #3a3a3a; }

/* ---------- AMOLED theme (pure black background) ---------- */
.dark.amoled { color: #f2f2f2; }
.dark.amoled label { color: #f2f2f2; }
window.dark.amoled,
window.dark.amoled.explorer-window,
.dark.amoled.explorer-window { background-color: #000000; }
.dark.amoled .explorer-root { background-color: #000000; }
.dark.amoled headerbar.explorer-titlebar {
  background-color: #000000;
  background-image: none;
  border-bottom-color: #202020;
}
.dark.amoled .tab:hover { background-color: #191919; }
.dark.amoled .tab.active { background-color: #121212; border-color: #2f2f2f; }
.dark.amoled .tab.dragging {
  background-color: #171717;
  border-color: #3d3d3d;
  box-shadow: 0 3px 10px rgba(0, 0, 0, 0.8);
}
.dark.amoled .tab-main label { color: #b8b8b8; }
.dark.amoled .tab.active .tab-main label { color: #ffffff; }
.dark.amoled .tab-close:hover { background-color: #222222; }
.dark.amoled .tab-add:hover { background-color: #181818; }
.dark.amoled .win-btn { color: #f2f2f2; }
.dark.amoled .win-btn:hover { background-color: #1b1b1b; }
.dark.amoled .win-btn:active { background-color: #262626; }
.dark.amoled .win-close:hover { background-color: #c42b1c; }

.dark.amoled .command-bar,
.dark.amoled .nav-bar,
.dark.amoled .status-bar { background-color: #000000; }
.dark.amoled .nav-bar { border-bottom-color: #232323; }
.dark.amoled .status-bar { border-top-color: #232323; }
.dark.amoled .status-bar label { color: #b0b0b0; }
.dark.amoled .icon-button:hover,
.dark.amoled .bar-button:hover,
.dark.amoled .header-sort:hover,
.dark.amoled .drive-eject:hover { background-color: #181818; }
.dark.amoled .icon-button:active,
.dark.amoled .bar-button:active { background-color: #232323; }
.dark.amoled .bar-button label { color: #f2f2f2; }
.dark.amoled .bar-button image { color: #d0d0d0; }
.dark.amoled .icon-button,
.dark.amoled .bar-button { color: #ededed; }
.dark.amoled .icon-button image,
.dark.amoled .bar-button image { color: #e4e4e4; }
.dark.amoled .icon-button,
.dark.amoled .icon-button image { color: #f4f4f4; }
.dark.amoled .icon-button:disabled { opacity: 1; }
.dark.amoled .icon-button:disabled:hover,
.dark.amoled .icon-button:disabled:active { background-color: transparent; }
.dark.amoled .icon-button:disabled image,
.dark.amoled .bar-button:disabled image {
  color: #757575;
  opacity: 1;
  -gtk-icon-filter: none;
}
.dark.amoled .bar-button:disabled { opacity: 1; }
.dark.amoled .bar-button:disabled:hover { background-color: transparent; }
.dark.amoled .bar-button:disabled label { color: #8a8a8a; }
.dark.amoled .bar-button:disabled image { color: #757575; }
.dark.amoled .new-button { background-color: #0b6bcb; background-image: none; }
.dark.amoled .new-button:hover { background-color: #147bd9; }
.dark.amoled .new-button:active { background-color: #085aa8; }
.dark.amoled .toolbar-sep { background-color: #242424; }
.dark.amoled .address-bar,
.dark.amoled .search-entry {
  background-color: #121212;
  border-color: #333333;
  color: #f2f2f2;
}
.dark.amoled .address-bar:focus-within,
.dark.amoled .search-entry:focus-within { border-color: #4cc2ff; }
.dark.amoled .crumb:hover { background-color: #181818; }
.dark.amoled .crumb:active { background-color: #232323; }
.dark.amoled .crumb label { color: #ededed; }
.dark.amoled .crumb-sep { color: #8a8a8a; }
.dark.amoled .address-entry { color: #f2f2f2; background: transparent; }

.dark.amoled .sidebar-scroll {
  background-color: #000000;
  border-right-color: #222222;
}
.rtl.dark.amoled .sidebar-scroll { border-left-color: #222222; }
.dark.amoled .sidebar row:hover { background-color: #191919; }
.dark.amoled .sidebar row:selected { background-color: #183a52; }
.dark.amoled .sidebar row:selected label { color: #ffffff; }
.dark.amoled .sidebar row label { color: #e8e8e8; }
.dark.amoled .sidebar row image { color: #c8c8c8; }
.dark.amoled .sidebar-header,
.dark.amoled .sidebar-space { color: #8a8a8a; }
.dark.amoled .sidebar-drive-usage trough { background-color: #2b2b2b; }
.dark.amoled .sidebar-drive-usage progress { background-color: #4cc2ff; }
.dark.amoled .sidebar row.drive-unmounted label { color: #8f8f8f; }
.dark.amoled .sidebar row.drive-unmounted:selected label { color: #ffffff; }

.dark.amoled .file-area,
.dark.amoled .view-scroll,
.dark.amoled .details-header,
.dark.amoled columnview,
.dark.amoled gridview,
.dark.amoled listview,
.dark.amoled listbox,
.dark.amoled .placeholder { background-color: #121212; }
.dark.amoled .details-header { border-bottom-color: #2a2a2a; }
.dark.amoled .header-sort label,
.dark.amoled .header-sort image { color: #c0c0c0; }
.dark.amoled columnview row:hover,
.dark.amoled listview row:hover { background-color: #1c1c1c; }
.dark.amoled columnview row:selected,
.dark.amoled listview row:selected,
.dark.amoled gridview child:selected,
.dark.amoled gridview child:selected .grid-item { background-color: #183a52; color: #ffffff; }
.dark.amoled columnview row:selected label,
.dark.amoled listview row:selected label,
.dark.amoled gridview child:selected label { color: #ffffff; }
.dark.amoled gridview child:hover .grid-item { background-color: #1c1c1c; }
.dark.amoled .file-meta { color: #b8b8b8; }
.dark.amoled .dim { color: #8f8f8f; }
.dark.amoled .list-path,
.dark.amoled .grid-path { color: #858585; }
.dark.amoled .placeholder-label { color: #d0d0d0; }
.dark.amoled .placeholder-detail { color: #8a8a8a; }

.dark.amoled popover > contents,
.dark.amoled popover > arrow,
.dark.amoled tooltip { background-color: #181818; color: #f0f0f0; }
.dark.amoled popover > arrow { background-color: #181818; border: none; }
.dark.amoled popover.menu > contents { background-color: #181818; border-color: #343434; }
.dark.amoled .menu-item:hover { background-color: #242424; }
.dark.amoled .menu-item:active { background-color: #2e2e2e; }
.dark.amoled .menu-item label { color: #eeeeee; }
.dark.amoled .menu-item image { color: #d0d0d0; }
.dark.amoled .menu-check { color: #4cc2ff; }
.dark.amoled .menu-accel,
.dark.amoled .menu-header { color: #9a9a9a; }
.dark.amoled .menu-sep { background-color: #2a2a2a; }

.dark.amoled .pc-section-title { color: #f2f2f2; }
.dark.amoled .pc-folder-tile,
.dark.amoled .drive-card { background-color: #1a1a1a; border-color: #303030; }
.dark.amoled .pc-folder-tile:hover,
.dark.amoled .drive-card:hover { background-color: #232323; border-color: #414141; }
.dark.amoled .pc-folder-tile:active,
.dark.amoled .drive-card:active { background-color: #2d2d2d; }
.dark.amoled .pc-folder-tile label,
.dark.amoled .drive-card label { color: #f0f0f0; }
.dark.amoled .drive-unmounted .drive-name { color: #c4c4c4; }
.dark.amoled .drive-chip { background-color: #1c1c1c; color: #e0e0e0; }
.dark.amoled .drive-subtitle { color: #a8a8a8; }
.dark.amoled .drive-icon { color: #d0d0d0; }
.dark.amoled .drive-card progressbar trough { background-color: #242424; }
.dark.amoled .drive-card progressbar progress { background-color: #4cc2ff; }
.dark.amoled .drive-card progressbar.drive-full progress { background-color: #ff7b72; }

.dark.amoled .ql-meta { color: #a0a0a0; }
.dark.amoled .ql-scroll { background-color: #161616; border-color: #303030; }
.dark.amoled .ql-text,
.dark.amoled .ql-text text { color: #f0f0f0; background-color: transparent; }
.dark.amoled .ql-image { background-color: #1c1c1c; }

.dark.amoled entry.inline-rename {
  background-color: #1a1a1a;
  border-color: #4cc2ff;
  color: #ffffff;
}
.dark.amoled progressbar trough { background-color: #242424; }
.dark.amoled progressbar progress { background-color: #4cc2ff; }
.dark.amoled .progress-percent { color: #4cc2ff; }
.dark.amoled .prop-key { color: #a0a0a0; }
.dark.amoled .prop-value { color: #f0f0f0; }
.dark.amoled .prop-name { color: #ffffff; }
.dark.amoled .prop-sep { background-color: #262626; }
.dark.amoled .prop-icon { color: #d0d0d0; }

window.dark.amoled.dialog-window { background-color: #141414; }
window.dark.amoled.dialog-window headerbar,
window.dark.amoled.dialog-window .titlebar {
  background-color: #141414;
  background-image: none;
  border: none;
  box-shadow: none;
}
.dark.amoled .dialog-card { background-color: transparent; border: none; }
.dark.amoled .dialog-title { color: #f5f5f5; }
.dark.amoled .dialog-subtitle,
.dark.amoled .dialog-note,
.dark.amoled .dialog-meta { color: #a3a3a3; }
.dark.amoled .dialog-text { color: #c4c4c4; }
.dark.amoled .dialog-message { color: #f5f5f5; }
.dark.amoled .dialog-error { color: #f87171; }
.dark.amoled .dialog-meta link { color: #4cc2ff; }
.dark.amoled .dialog-icon-tile { background-color: #141414; color: #4cc2ff; }
.dark.amoled .dialog-icon-tile.warn { background-color: #0f1b22; color: #4cc2ff; }
.dark.amoled .dialog-icon-tile.danger { background-color: #241012; color: #f87171; }
.dark.amoled .dialog-icon-tile.app { background-color: transparent; }
.dark.amoled .dialog-warning-box { background-color: #1b0c0e; border-color: #4a252a; color: #fca5a5; }
.dark.amoled .dialog-warning-box image { color: #f87171; }
.dark.amoled .dialog-chip { background-color: #181818; border-color: #303030; color: #c8c8c8; }
.dark.amoled .dialog-btn { background-color: #1c1c1c; border-color: #363636; color: #f2f2f2; }
.dark.amoled .dialog-btn:hover { background-color: #272727; }
.dark.amoled .dialog-btn:active { background-color: #323232; }
.dark.amoled .dialog-btn.primary { background-color: #3daee9; border-color: #3daee9; color: #042333; }
.dark.amoled .dialog-btn.primary:hover { background-color: #5bbcf0; border-color: #5bbcf0; }
.dark.amoled .dialog-btn.danger { background-color: #e5484d; border-color: #e5484d; color: #ffffff; }
.dark.amoled .dialog-btn.danger:hover { background-color: #ef5f64; border-color: #ef5f64; }
.dark.amoled .dialog-card entry {
  background-color: #0c0c0c;
  border-color: #2e2e2e;
  color: #f2f2f2;
}
.dark.amoled .dialog-card entry:focus-within { border-color: #4cc2ff; }

/* ---------- Colored sidebar icons ---------- */
.sidebar row image.sidebar-icon-home, .dark .sidebar row image.sidebar-icon-home, .dark.amoled .sidebar row image.sidebar-icon-home { color: #4cc2ff; }
.sidebar row image.sidebar-icon-desktop, .dark .sidebar row image.sidebar-icon-desktop, .dark.amoled .sidebar row image.sidebar-icon-desktop { color: #38bdf8; }
.sidebar row image.sidebar-icon-documents, .dark .sidebar row image.sidebar-icon-documents, .dark.amoled .sidebar row image.sidebar-icon-documents { color: #fbbf24; }
.sidebar row image.sidebar-icon-downloads, .dark .sidebar row image.sidebar-icon-downloads, .dark.amoled .sidebar row image.sidebar-icon-downloads { color: #34d399; }
.sidebar row image.sidebar-icon-pictures, .dark .sidebar row image.sidebar-icon-pictures, .dark.amoled .sidebar row image.sidebar-icon-pictures { color: #f472b6; }
.sidebar row image.sidebar-icon-music, .dark .sidebar row image.sidebar-icon-music, .dark.amoled .sidebar row image.sidebar-icon-music { color: #a78bfa; }
.sidebar row image.sidebar-icon-videos, .dark .sidebar row image.sidebar-icon-videos, .dark.amoled .sidebar row image.sidebar-icon-videos { color: #fb923c; }
.sidebar row image.sidebar-icon-pc, .dark .sidebar row image.sidebar-icon-pc, .dark.amoled .sidebar row image.sidebar-icon-pc { color: #60a5fa; }
.sidebar row image.sidebar-icon-drive, .dark .sidebar row image.sidebar-icon-drive, .dark.amoled .sidebar row image.sidebar-icon-drive { color: #7dd3fc; }
.sidebar row image.sidebar-icon-trash, .dark .sidebar row image.sidebar-icon-trash, .dark.amoled .sidebar row image.sidebar-icon-trash { color: #f87171; }
.sidebar row image.sidebar-icon-default, .dark .sidebar row image.sidebar-icon-default, .dark.amoled .sidebar row image.sidebar-icon-default { color: #94a3b8; }


/* ---------- Dolphin-style Properties window ---------- */
.properties-window .prop-root { background-color: transparent; }
.prop-tabs {
  background-color: #eceff2;
  border-bottom: 1px solid #d0d5da;
}
.prop-tab {
  min-height: 36px;
  padding: 0 6px;
  margin: 0;
  border: none;
  border-bottom: 3px solid transparent;
  border-radius: 0;
  background: transparent;
  box-shadow: none;
}
.prop-tab:hover { background-color: #e2e6ea; }
.prop-tab.active { background-color: #f5f6f7; border-bottom-color: #2f8fe0; }
.prop-tab label { font-size: 12.5px; font-weight: 500; color: #4a5158; }
.prop-tab.active label { color: #0b5fa5; font-weight: 600; }
.prop-stack { background-color: transparent; }
.prop-page { padding: 16px 20px 8px 20px; }
.prop-general-head { margin-bottom: 2px; }
.prop-big-icon { color: #4a6a8a; }
.prop-name { font-size: 15px; font-weight: 600; color: #1f1f1f; }
.properties-window entry {
  min-height: 28px;
  padding: 0 6px;
  border: 1px solid #c4c9ce;
  border-radius: 4px;
  background-color: #ffffff;
  background-image: none;
  color: #1f1f1f;
  font-size: 12.5px;
  box-shadow: none;
}
.properties-window entry:focus-within { border-color: #2f8fe0; }
.properties-window entry.prop-name-entry { min-height: 32px; font-size: 13px; }
.properties-window entry.prop-checksum-result { font-family: monospace; font-size: 11px; min-height: 26px; }
.properties-window entry.checksum-failed { color: #c03645; }
.properties-window combobox button {
  min-height: 28px;
  padding: 0 8px;
  border: 1px solid #c4c9ce;
  border-radius: 4px;
  background-color: #ffffff;
  background-image: none;
  color: #1f1f1f;
  font-size: 12.5px;
  box-shadow: none;
}
.properties-window combobox button:hover { background-color: #eef1f4; }
.properties-window combobox arrow { color: #4a5158; -gtk-icon-size: 12px; }
.properties-window checkbutton { font-size: 12.5px; color: #2a2f34; }
.properties-window checkbutton check {
  border: 1px solid #b8bec4;
  border-radius: 3px;
  background-color: #ffffff;
  background-image: none;
}
.properties-window checkbutton check:checked {
  background-color: #2f8fe0;
  border-color: #2f8fe0;
  color: #ffffff;
}
.prop-key { font-size: 12.5px; color: #5a626a; }
.prop-value { font-size: 12.5px; color: #1f1f1f; }
.prop-row { min-height: 24px; }
.prop-section-title { font-size: 14px; font-weight: 700; color: #1f1f1f; }
.prop-note { font-size: 12.5px; color: #3c444c; }
.prop-error { font-size: 12px; font-weight: 500; color: #c03645; }
.prop-footer {
  padding: 10px 16px 12px 16px;
  border-top: 1px solid #d0d5da;
  background-color: transparent;
}
.prop-action-btn { min-width: 88px; }
.prop-calc-btn { min-height: 27px; padding: 0 10px; font-size: 12px; }
.prop-check-alg { font-size: 12.5px; font-weight: 600; color: #2a2f34; }
.checksum-block { margin-bottom: 4px; }
.checksum-status { font-size: 12px; font-weight: 600; }
.checksum-status.checksum-match { color: #1a7f37; }
.checksum-status.checksum-mismatch { color: #c03645; }
.prop-star {
  min-width: 28px;
  min-height: 28px;
  padding: 0;
  margin: 0 1px;
  border: none;
  border-radius: 4px;
  background: transparent;
  box-shadow: none;
  font-size: 18px;
  color: #9a9a9a;
}
.prop-star:hover { background-color: #e8eaed; }
.prop-star.active { color: #e5a50a; }
.prop-comment-scroll {
  border: 1px solid #c4c9ce;
  border-radius: 4px;
  background-color: #ffffff;
}
.prop-comment, .prop-comment text {
  background-color: transparent;
  color: #1f1f1f;
  font-size: 12.5px;
}
.prop-tag-icon { color: #5a626a; }
.prop-app-icon { color: #4a6a8a; }
.properties-window .prop-app-row {
  padding: 7px 10px;
  border: none;
  border-radius: 5px;
  background: transparent;
  box-shadow: none;
}
.properties-window .prop-app-row:hover { background-color: #e8eaed; }
.prop-app-name { font-size: 12.5px; font-weight: 600; color: #1f1f1f; }
.prop-app-desc { font-size: 11.5px; color: #666e76; }
.prop-app-list { background: transparent; }
.prop-advanced-root { padding: 16px 18px 14px 18px; }
.prop-advanced-head { font-size: 12px; font-weight: 700; color: #4a5158; }

/* Dark properties */
.dark .prop-tabs { background-color: #1e2124; border-bottom-color: #3a4046; }
.dark .prop-tab:hover { background-color: #2b3034; }
.dark .prop-tab.active { background-color: #232629; border-bottom-color: #3daee9; }
.dark .prop-tab label { color: #c0c6cc; }
.dark .prop-tab.active label { color: #8fd3ff; }
.dark .prop-name { color: #f2f2f2; }
.dark .prop-big-icon { color: #9fc7ea; }
.dark.properties-window entry,
.dark.properties-window combobox button {
  background-color: #181b1e;
  border-color: #474e55;
  color: #f0f0f0;
}
.dark.properties-window combobox button:hover { background-color: #2a3035; }
.dark.properties-window combobox arrow { color: #c0c6cc; }
.dark.properties-window checkbutton { color: #e0e0e0; }
.dark.properties-window checkbutton check {
  background-color: #181b1e;
  border-color: #5a626a;
}
.dark.properties-window checkbutton check:checked {
  background-color: #3daee9;
  border-color: #3daee9;
  color: #042333;
}
.dark .prop-key { color: #a0a6ac; }
.dark .prop-value { color: #f0f0f0; }
.dark .prop-section-title { color: #f2f2f2; }
.dark .prop-note { color: #c0c6cc; }
.dark .prop-error { color: #e0707c; }
.dark .prop-footer { border-top-color: #3a4046; }
.dark .prop-comment-scroll { background-color: #181b1e; border-color: #474e55; }
.dark .prop-comment, .dark .prop-comment text { color: #f0f0f0; }
.dark .prop-star { color: #8a8f94; }
.dark .prop-star:hover { background-color: #30363b; }
.dark .prop-star.active { color: #f5c451; }
.dark .checksum-status.checksum-match { color: #7ee787; }
.dark .checksum-status.checksum-mismatch { color: #ff8b94; }
.dark.properties-window entry.checksum-failed { color: #ff8b94; }
.dark.properties-window .prop-app-row:hover { background-color: #30363b; }
.dark .prop-app-name { color: #f0f0f0; }
.dark .prop-app-desc { color: #a0a6ac; }
.dark .prop-tag-icon, .dark .prop-app-icon { color: #c0c6cc; }
.dark .prop-advanced-head { color: #c0c6cc; }
.dark .prop-check-alg { color: #e0e0e0; }

/* AMOLED properties */
.dark.amoled .prop-tabs { background-color: #0b0b0b; border-bottom-color: #262626; }
.dark.amoled .prop-tab:hover { background-color: #191919; }
.dark.amoled .prop-tab.active { background-color: #141414; border-bottom-color: #4cc2ff; }
.dark.amoled .prop-tab label { color: #a8a8a8; }
.dark.amoled .prop-tab.active label { color: #8fd3ff; }
.dark.amoled.properties-window entry,
.dark.amoled.properties-window combobox button,
.dark.amoled .prop-comment-scroll {
  background-color: #0c0c0c;
  border-color: #303030;
  color: #f2f2f2;
}
.dark.amoled.properties-window combobox button:hover { background-color: #1c1c1c; }
.dark.amoled.properties-window checkbutton check {
  background-color: #0c0c0c;
  border-color: #404040;
}
.dark.amoled.properties-window checkbutton check:checked {
  background-color: #3daee9;
  border-color: #3daee9;
  color: #042333;
}
.dark.amoled .prop-footer { border-top-color: #262626; }
.dark.amoled .prop-section-title, .dark.amoled .prop-name { color: #f5f5f5; }
.dark.amoled .prop-note { color: #c4c4c4; }
.dark.amoled .prop-star:hover { background-color: #222222; }
.dark.amoled.properties-window .prop-app-row:hover { background-color: #222222; }
.dark.amoled .prop-tag-icon, .dark.amoled .prop-app-icon { color: #a8a8a8; }

"#;
