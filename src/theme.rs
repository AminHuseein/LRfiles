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
.icon-button:disabled { opacity: 0.35; }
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
.bar-button:disabled { opacity: 0.35; }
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
columnview cell { padding: 0 4px; }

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

/* ---------- Dialogs ---------- */
window.dialog-window { background-color: #f3f3f3; }
.dialog-card {
  background-color: #ffffff;
  border-radius: 8px;
  padding: 18px;
}
.dialog-title { font-size: 15px; font-weight: 600; color: #1f1f1f; }
.dialog-text { font-size: 12.5px; color: #444444; }
.dialog-error { font-size: 12px; color: #c42b1c; }
.dialog-btn { min-height: 30px; padding: 3px 16px; border-radius: 4px; }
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

window.dark.dialog-window { background-color: #202020; }
.dark .dialog-card { background-color: #2b2b2b; }
.dark .dialog-title { color: #f5f5f5; }
.dark .dialog-text { color: #c8c8c8; }
.dark .dialog-error { color: #ff7b72; }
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
"#;
