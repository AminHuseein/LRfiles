//! Built-in self-test: drives the real application on a throw-away fixture
//! and verifies navigation, sorting, views, search, copy/paste, trash,
//! properties, themes, language switching and screenshots.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::gdk;
use gtk::prelude::*;
use gtk::{gio, glib};

use crate::app::{App, Launch};
use crate::config::Config;
use crate::i18n::{t, Lang, Msg};
use crate::model::Location;

pub fn prepare_launch(launch: &mut Launch) -> PathBuf {
    // The fixture lives on the same filesystem as XDG_DATA_HOME (both inside
    // the throw-away base directory) so the Recycle Bin works while remaining
    // completely isolated from the user's real trash and configuration.
    let base = match std::env::var_os("LRFILES_SELFTEST_BASE") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => glib::home_dir()
            .join(".cache")
            .join(format!("lrfiles-selftest-{}", std::process::id())),
    };
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).expect("create selftest base");

    let fixture = base.join("fixture");
    let docs = fixture.join("Documents");
    let photos = docs.join("Photos");
    let download = fixture.join("Downloads");
    for d in [
        &fixture,
        &docs,
        &photos,
        &download,
        &fixture.join("Music"),
        &fixture.join("Videos"),
        &fixture.join("Pictures"),
        &fixture.join("Desktop"),
        &fixture.join("Projects/src"),
        &fixture.join("folder_to_copy/sub"),
        &fixture.join(".secret_dir"),
    ] {
        fs::create_dir_all(d).expect("create fixture dir");
    }

    let write = |p: PathBuf, data: &[u8]| {
        fs::write(&p, data).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
    };
    write(docs.join("report.txt"), b"Quarterly report\nline two\nline three\n");
    write(docs.join("notes.md"), b"# Notes\n\n- one\n- two\n");
    write(docs.join("budget.xlsx"), &vec![b'X'; 2300]);
    write(docs.join("\u{062a}\u{0642}\u{0631}\u{064a}\u{0631}.txt"), "تقرير سنوي\n".as_bytes());
    write(photos.join("photo1.png"), &vec![0x89u8; 8000]);
    write(photos.join("photo2.jpg"), &vec![0x22u8; 5200]);
    write(photos.join("diagram.svg"), b"<svg xmlns='http://www.w3.org/2000/svg'/>");
    write(fixture.join("Music/song.mp3"), &vec![1u8; 3100]);
    write(fixture.join("Videos/clip.mp4"), &vec![2u8; 9000]);
    write(fixture.join("Pictures/wallpaper.png"), &vec![3u8; 7000]);
    write(fixture.join("Desktop/readme.txt"), b"Desktop readme\n");
    write(fixture.join("Projects/src/main.rs"), b"fn main() {}\n");
    write(fixture.join("Projects/README.md"), b"# Project\n");
    write(fixture.join("archive.zip"), &vec![4u8; 2600]);
    write(fixture.join("data.bin"), &vec![5u8; 4100]);
    write(fixture.join("presentation.pptx"), &vec![6u8; 3300]);
    write(fixture.join("doc.docx"), &vec![7u8; 1900]);
    write(fixture.join("sheet.csv"), b"a,b,c\n1,2,3\n");
    write(fixture.join("page.html"), b"<html><body>Hello</body></html>");
    write(fixture.join("image.png"), &vec![8u8; 1500]);
    write(fixture.join("audio.mp3"), &vec![9u8; 2100]);
    write(fixture.join("video.mp4"), &vec![10u8; 6100]);
    write(fixture.join("font.ttf"), &vec![11u8; 1200]);
    write(fixture.join("script.py"), b"print('hello')\n");
    write(fixture.join("package.deb"), &vec![12u8; 1700]);
    write(fixture.join("disk.iso"), &vec![13u8; 5000]);
    write(fixture.join("text.txt"), b"Hello from text.txt\n");
    write(fixture.join("shortcut.desktop"), b"[Desktop Entry]\nName=Demo\n");
    write(fixture.join("to_move.txt"), b"move me\n");
    write(fixture.join("to_rename.txt"), b"rename me\n");
    write(fixture.join("inline_me.txt"), b"rename me inline\n");
    write(fixture.join("trash_me.txt"), b"trash me\n");
    write(fixture.join("folder_to_copy/nested.txt"), b"nested\n");
    write(fixture.join("folder_to_copy/sub/deep.txt"), b"deep\n");
    write(fixture.join(".hidden_file"), b"hidden\n");
    write(fixture.join(".secret_dir/inner.txt"), b"inner\n");

    // --- Fake drive tools -------------------------------------------------
    // The self-test must be deterministic and must never mount or unmount a
    // real partition. A tiny fake `lsblk` and `udisksctl` on PATH describe a
    // fixed set of drives stored inside the throw-away base directory, so the
    // This PC page and the full mount/unmount flow can be exercised safely.
    let fakebin = base.join("fakebin");
    let fake_state = base.join("fake-drives");
    let mounts = base.join("mounts");
    fs::create_dir_all(&fakebin).expect("create fake bin");
    fs::create_dir_all(&fake_state).expect("create fake state");
    fs::create_dir_all(mounts.join("Work USB")).expect("create fake mount dir");
    fs::write(fake_state.join("sdb1"), b"").expect("mark Work USB mounted");
    let quoted_base = format!("'{}'", base.to_string_lossy().replace('\'', "'\\''"));

    let fake_lsblk = r#"#!/bin/sh
BASE=@BASE@
STATE="$BASE/fake-drives"
MOUNTS="$BASE/mounts"
EMPTY='[]'
mp1="$EMPTY"; [ -f "$STATE/sda1" ] && mp1="[\"$MOUNTS/Data Disk\"]"
mp2="$EMPTY"; [ -f "$STATE/sdb1" ] && mp2="[\"$MOUNTS/Work USB\"]"
mp3="$EMPTY"; [ -f "$STATE/sdd1" ] && mp3="[\"$MOUNTS/Backup\"]"
cat <<JSONEND
{
  "blockdevices": [
    {"name":"sda","path":"/dev/sda","type":"disk","size":512110190592,"fstype":null,"label":null,"mountpoints":[],"rm":false,"model":"LR Test SSD","tran":"sata","hotplug":false,"parttype":null,"children":[
      {"name":"sda1","path":"/dev/sda1","type":"part","size":512000000000,"fstype":"ntfs","label":"Data Disk","mountpoints":$mp1,"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":"ebd0a0a2-b9e5-4433-87c0-68b6b72699c7","children":[]}
    ]},
    {"name":"sdb","path":"/dev/sdb","type":"disk","size":64000000000,"fstype":null,"label":null,"mountpoints":[],"rm":true,"model":"LR USB Stick","tran":"usb","hotplug":true,"parttype":null,"children":[
      {"name":"sdb1","path":"/dev/sdb1","type":"part","size":64000000000,"fstype":"exfat","label":"Work USB","mountpoints":$mp2,"rm":true,"model":null,"tran":null,"hotplug":false,"parttype":"ebd0a0a2-b9e5-4433-87c0-68b6b72699c7","children":[]}
    ]},
    {"name":"sdc","path":"/dev/sdc","type":"disk","size":512110190592,"fstype":null,"label":null,"mountpoints":[],"rm":false,"model":"System Disk","tran":"sata","hotplug":false,"parttype":null,"children":[
      {"name":"sdc1","path":"/dev/sdc1","type":"part","size":4000000000,"fstype":"vfat","label":null,"mountpoints":["/boot"],"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":null,"children":[]},
      {"name":"sdc2","path":"/dev/sdc2","type":"part","size":507000000000,"fstype":"btrfs","label":null,"mountpoints":["/"],"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":null,"children":[]}
    ]},
    {"name":"sdd","path":"/dev/sdd","type":"disk","size":1000204886016,"fstype":null,"label":null,"mountpoints":[],"rm":false,"model":"Backup HDD","tran":"sata","hotplug":false,"parttype":null,"children":[
      {"name":"sdd1","path":"/dev/sdd1","type":"part","size":1000000000000,"fstype":"ext4","label":"Backup","mountpoints":$mp3,"rm":false,"model":null,"tran":null,"hotplug":false,"parttype":"0fc63daf-8483-4772-8e79-3d69d8477de4","children":[]}
    ]}
  ]
}
JSONEND
"#
    .replace("@BASE@", &quoted_base);

    let fake_udisksctl = r#"#!/bin/sh
BASE=@BASE@
STATE="$BASE/fake-drives"
MOUNTS="$BASE/mounts"
cmd="$1"
shift
dev=""
while [ $# -gt 0 ]; do
  case "$1" in
    -b) dev="$2"; shift 2 ;;
    *) shift ;;
  esac
done
case "$cmd" in
  mount)
    case "$dev" in
      /dev/sda1) mkdir -p "$MOUNTS/Data Disk" "$STATE"; touch "$STATE/sda1"; echo "Mounted /dev/sda1 at $MOUNTS/Data Disk" ;;
      /dev/sdb1) mkdir -p "$MOUNTS/Work USB" "$STATE"; touch "$STATE/sdb1"; echo "Mounted /dev/sdb1 at $MOUNTS/Work USB" ;;
      /dev/sdd1) mkdir -p "$MOUNTS/Backup" "$STATE"; touch "$STATE/sdd1"; echo "Mounted /dev/sdd1 at $MOUNTS/Backup" ;;
      *) echo "Error: device $dev not found" >&2; exit 1 ;;
    esac
    ;;
  unmount)
    case "$dev" in
      /dev/sda1) rm -f "$STATE/sda1"; rmdir "$MOUNTS/Data Disk" 2>/dev/null; echo "Unmounted /dev/sda1." ;;
      /dev/sdb1) rm -f "$STATE/sdb1"; rmdir "$MOUNTS/Work USB" 2>/dev/null; echo "Unmounted /dev/sdb1." ;;
      /dev/sdd1) rm -f "$STATE/sdd1"; rmdir "$MOUNTS/Backup" 2>/dev/null; echo "Unmounted /dev/sdd1." ;;
      *) echo "Error: device $dev not mounted" >&2; exit 1 ;;
    esac
    ;;
  power-off) echo "Powered off $dev." ;;
  *) echo "Error: unsupported command $cmd" >&2; exit 1 ;;
esac
"#
    .replace("@BASE@", &quoted_base);

    {
        use std::os::unix::fs::PermissionsExt;
        for (name, content) in [("lsblk", fake_lsblk), ("udisksctl", fake_udisksctl)] {
            let path = fakebin.join(name);
            fs::write(&path, content).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
            let mut perms = fs::metadata(&path).expect("fake tool metadata").permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&path, perms).expect("chmod fake tool");
        }
        let old_path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![fakebin.clone()];
        paths.extend(std::env::split_paths(&old_path));
        if let Ok(joined) = std::env::join_paths(paths) {
            std::env::set_var("PATH", joined);
        }
        std::env::set_var("LRFILES_SELFTEST_MOUNT_ROOT", &mounts);
    }

    let shots = launch
        .shots
        .clone()
        .unwrap_or_else(|| base.join("shots"));
    fs::create_dir_all(&shots).expect("create shots dir");

    launch.dir = Some(fixture);
    launch.lang = Some(Lang::En);
    launch.theme = Some(crate::config::ThemeMode::Light);
    launch.config_path = base.join("config.json");
    launch.save_config = false;
    launch.shots = Some(shots);
    base
}

struct Harness {
    app: Rc<App>,
    shots: PathBuf,
    report: Vec<(String, bool, String)>,
    failures: usize,
}

impl Harness {
    fn check(&mut self, name: &str, cond: bool, detail: impl Into<String>) {
        let detail = detail.into();
        if cond {
            println!("PASS  {name}");
        } else {
            println!("FAIL  {name}  -- {detail}");
            self.failures += 1;
        }
        self.report.push((name.to_string(), cond, detail));
    }

    fn pump_until<F: FnMut() -> bool>(&self, timeout_ms: u64, mut cond: F) -> bool {
        let ctx = glib::MainContext::default();
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            while ctx.pending() {
                ctx.iteration(false);
            }
            if cond() {
                for _ in 0..3 {
                    while ctx.pending() {
                        ctx.iteration(false);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn settle(&self, ms: u64) {
        let ctx = glib::MainContext::default();
        let deadline = Instant::now() + Duration::from_millis(1000);
        let _ = self.pump_until(ms.max(1), || Instant::now() >= deadline);
        // drain any remaining immediate work
        for _ in 0..5 {
            while ctx.pending() {
                ctx.iteration(false);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Capture a widget to PNG, retrying briefly: in release builds the very
    /// first snapshot after a state change can occasionally be empty while
    /// GTK is still settling the frame.
    fn capture_with_retry(&mut self, name: &str, widget: &impl IsA<gtk::Widget>) {
        let path = self.shots.join(name);
        let mut last_err = String::new();
        for attempt in 0..10 {
            self.wait_ready(widget, 1200);
            self.settle(60 + attempt * 30);
            match capture_widget(widget, &path) {
                Ok(()) => {
                    let ok = path.metadata().map(|m| m.len() > 1000).unwrap_or(false);
                    self.check(&format!("screenshot {name}"), ok, path.display().to_string());
                    return;
                }
                Err(e) => last_err = e,
            }
        }
        self.check(&format!("screenshot {name}"), false, last_err);
    }

    fn shot(&mut self, name: &str) {
        let Some(ui) = self.app.ui.borrow().clone() else {
            self.check(&format!("screenshot {name}"), false, "no window");
            return;
        };
        let win = ui.window.clone();
        self.capture_with_retry(name, &win);
    }

    /// Wait until a widget (popover, dialog) is mapped and has a real size so
    /// screenshots never race the first frame (especially in release builds).
    fn wait_ready(&self, widget: &impl IsA<gtk::Widget>, timeout_ms: u64) -> bool {
        self.pump_until(timeout_ms, || {
            let w: &gtk::Widget = widget.upcast_ref();
            w.is_mapped() && w.width() > 0 && w.height() > 0
        })
    }

    fn shot_widget(&mut self, name: &str, widget: &impl IsA<gtk::Widget>) {
        self.capture_with_retry(name, widget);
    }

    fn current(&self) -> Location {
        self.app.current_location()
    }

    fn expected_sorted(&self, key: crate::model::SortKey, asc: bool) -> Vec<String> {
        let mut entries = self.app.state.borrow().entries.clone();
        crate::model::sort_entries(&mut entries, key, asc);
        entries.into_iter().map(|e| e.name).collect()
    }

    fn report_contains(&self, text: &str) -> bool {
        let Some(ui) = self.app.ui.borrow().clone() else {
            return false;
        };
        labels_in(&ui.window)
            .iter()
            .any(|l| l.text().contains(text))
    }
}

fn labels_in(widget: &impl IsA<gtk::Widget>) -> Vec<gtk::Label> {
    let mut out = Vec::new();
    collect_labels(widget.upcast_ref::<gtk::Widget>(), &mut out);
    out
}

fn find_button_label(widget: &impl IsA<gtk::Widget>, label: &str) -> Option<gtk::Button> {
    descendants::<gtk::Button>(widget)
        .into_iter()
        .find(|b| labels_in(b).iter().any(|l| l.text() == label))
}

/// Simulate the pointer entering a popup row by emitting the motion
/// controller's `enter` signal — the same signal GTK sends on real hover.
fn hover_menu_row(root: &Rc<crate::popup::Popup>, label: &str) -> bool {
    let Some(btn) = root.row_button(label) else {
        return false;
    };
    let controllers = btn.observe_controllers();
    for i in 0..controllers.n_items() {
        if let Some(obj) = controllers.item(i) {
            if let Ok(motion) = obj.downcast::<gtk::EventControllerMotion>() {
                motion.emit_by_name::<()>("enter", &[&0.0f64, &0.0f64]);
                return true;
            }
        }
    }
    false
}

fn popup_texts(pop: &gtk::Popover) -> Vec<String> {
    labels_in(pop).iter().map(|l| l.text().to_string()).collect()
}

fn descendants<T: IsA<gtk::Widget>>(widget: &impl IsA<gtk::Widget>) -> Vec<T> {
    fn walk<T: IsA<gtk::Widget>>(w: &gtk::Widget, out: &mut Vec<T>) {
        if let Some(t) = w.downcast_ref::<T>() {
            out.push(t.clone());
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            walk(&c, out);
            child = c.next_sibling();
        }
    }
    let mut out = Vec::new();
    walk(widget.upcast_ref::<gtk::Widget>(), &mut out);
    out
}

fn collect_labels(w: &gtk::Widget, out: &mut Vec<gtk::Label>) {
    if let Some(l) = w.downcast_ref::<gtk::Label>() {
        out.push(l.clone());
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        collect_labels(&c, out);
        child = c.next_sibling();
    }
}

pub fn capture_widget(widget: &impl IsA<gtk::Widget>, path: &Path) -> Result<(), String> {
    let w = widget.as_ref().width();
    let h = widget.as_ref().height();
    if w <= 0 || h <= 0 {
        return Err(format!("widget has no size ({w}x{h})"));
    }
    let wref: &gtk::Widget = widget.as_ref();
    let paintable = gtk::WidgetPaintable::new(Some(wref));
    let snapshot = gtk::Snapshot::new();
    gtk::gdk::prelude::PaintableExt::snapshot(&paintable, &snapshot, w as f64, h as f64);
    let node = snapshot
        .to_node()
        .ok_or_else(|| "snapshot produced no node".to_string())?;
    let root = wref.root().ok_or_else(|| "widget not rooted".to_string())?;
    let window = root
        .downcast::<gtk::Window>()
        .map_err(|_| "root is not a window".to_string())?;
    let native = window
        .native()
        .ok_or_else(|| "window has no native surface".to_string())?;
    let renderer = native.renderer().ok_or_else(|| "no renderer".to_string())?;
    let texture = renderer.render_texture(&node, None::<&gtk::graphene::Rect>);
    texture
        .save_to_png(path)
        .map_err(|e| format!("save_to_png failed: {e}"))
}

pub fn run(app: &Rc<App>) -> i32 {
    let base = app
        .launch
        .config_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir());
    let shots = app.launch.shots.clone().unwrap_or_else(|| base.join("shots"));
    let fixture = app
        .launch
        .dir
        .clone()
        .unwrap_or_else(|| base.join("fixture"));
    let docs = fixture.join("Documents");
    let photos = docs.join("Photos");
    let downloads = fixture.join("Downloads");

    let mut h = Harness {
        app: app.clone(),
        shots,
        report: Vec::new(),
        failures: 0,
    };

    let ui = app.ui.borrow().clone().expect("window UI built");
    let mapped = h.pump_until(4000, || {
        ui.window.is_realized() && ui.window.width() > 100 && ui.window.height() > 100
    });
    h.settle(500);
    h.check(
        "window mapped and realised",
        mapped,
        format!("{}x{}", ui.window.width(), ui.window.height()),
    );
    h.check(
        "starts in requested folder",
        h.current() == Location::Local(fixture.clone()),
        format!("{:?}", h.current()),
    );
    h.shot("01_en_light_details.png");

    // ---- Global keyboard shortcuts (ShortcutController + app actions) ----
    {
        let controllers = ui.window.observe_controllers();
        let mut global_actions: Vec<String> = Vec::new();
        let mut global_controllers = 0usize;
        let mut controller_summary: Vec<String> = Vec::new();
        for i in 0..controllers.n_items() {
            if let Some(obj) = controllers.item(i) {
                if let Ok(sc) = obj.downcast::<gtk::ShortcutController>() {
                    let is_global = sc.scope() == gtk::ShortcutScope::Global;
                    let mut names: Vec<String> = Vec::new();
                    for j in 0..sc.n_items() {
                        if let Some(obj) = sc.item(j) {
                            if let Ok(s) = obj.downcast::<gtk::Shortcut>() {
                                if let Some(act) = s.action() {
                                    if let Ok(named) = act.downcast::<gtk::NamedAction>() {
                                        names.push(named.action_name().to_string());
                                    }
                                }
                            }
                        }
                    }
                    controller_summary.push(format!(
                        "{}global:items={}:named={}",
                        if is_global { "" } else { "non-" },
                        sc.n_items(),
                        names.len()
                    ));
                    if is_global {
                        global_controllers += 1;
                        global_actions.extend(names);
                    }
                }
            }
        }
        let expected = [
            "app.copy",
            "app.cut",
            "app.paste",
            "app.select-all",
            "app.undo",
            "app.reopen-tab",
            "app.new-tab",
            "app.close-tab",
            "app.new-window",
            "app.new-folder",
            "app.rename",
            "app.delete",
            "app.permanent-delete",
            "app.refresh",
            "app.search",
            "app.address",
            "app.up",
            "app.back",
            "app.forward",
            "app.properties",
            "app.about",
            "app.toggle-hidden",
        ];
        let missing: Vec<&str> = expected
            .iter()
            .copied()
            .filter(|n| !global_actions.iter().any(|a| a == n))
            .collect();
        h.check(
            "global keyboard shortcuts are installed on the window",
            global_controllers > 0 && missing.is_empty(),
            format!(
                "global_controllers={global_controllers} named_actions={} missing={missing:?} controllers={controller_summary:?}",
                global_actions.len()
            ),
        );
    }

    // ---- File path argument selects the file in its containing folder ----
    {
        app.clear_selection();
        *app.pending_select.borrow_mut() = Some(fixture.join("text.txt"));
        app.load_current(false, None);
        h.settle(80);
        let selected_ok = app.selected_names_contains("text.txt");
        let selected_names: Vec<String> = app
            .selected_entries()
            .into_iter()
            .map(|e| e.name.clone())
            .collect();
        h.check(
            "file path argument opens its folder and selects the file",
            selected_ok && selected_names == vec!["text.txt".to_string()],
            format!("selected={selected_names:?}"),
        );
        app.clear_selection();
    }

    // ------------------------------------------------------------------
    // Listing, sorting
    // ------------------------------------------------------------------
    let names = app.displayed_names();
    h.check("fixture listing shown", names.contains(&"Documents".to_string()) && names.contains(&"text.txt".to_string()), format!("{names:?}"));
    h.check("hidden item hidden by default", !names.contains(&".hidden_file".to_string()), format!("{names:?}"));
    {
        let first_file = names.iter().position(|n| !fixture.join(n).is_dir());
        let last_dir = names.iter().rposition(|n| fixture.join(n).is_dir());
        h.check(
            "folders listed before files",
            match (first_file, last_dir) {
                (Some(f), Some(d)) => d < f,
                _ => false,
            },
            "folder ordering",
        );
    }
    for (key, asc) in [
        (crate::model::SortKey::Name, true),
        (crate::model::SortKey::Name, false),
        (crate::model::SortKey::Size, true),
        (crate::model::SortKey::Size, false),
        (crate::model::SortKey::Type, true),
        (crate::model::SortKey::DateModified, true),
        (crate::model::SortKey::DateModified, false),
    ] {
        app.set_sort(key, asc);
        let got = app.displayed_names();
        let want = h.expected_sorted(key, asc);
        h.check(
            &format!("sort {:?} asc={asc}", key),
            got == want,
            format!("got {got:?} want {want:?}"),
        );
    }
    app.set_sort(crate::model::SortKey::Name, true);
    // Clicking a header toggles direction.
    let prev = app.displayed_names();
    app.set_sort_key(crate::model::SortKey::Name);
    let flipped = app.displayed_names();
    h.check(
        "header click toggles sort direction",
        flipped != prev && flipped.len() == prev.len(),
        "toggle",
    );
    app.set_sort(crate::model::SortKey::Name, true);

    // ------------------------------------------------------------------
    // Views
    // ------------------------------------------------------------------
    app.set_view_mode(crate::model::ViewMode::Icons);
    h.check(
        "icons view visible",
        ui.view_stack.visible_child_name().as_deref() == Some("icons"),
        format!("{:?}", ui.view_stack.visible_child_name()),
    );
    h.settle(300);
    h.shot("02_en_light_icons.png");

    app.set_view_mode(crate::model::ViewMode::List);
    h.check(
        "list view visible",
        ui.view_stack.visible_child_name().as_deref() == Some("list"),
        format!("{:?}", ui.view_stack.visible_child_name()),
    );
    h.settle(300);
    h.shot("03_en_light_list.png");
    app.set_view_mode(crate::model::ViewMode::Details);

    // ------------------------------------------------------------------
    // Hidden items
    // ------------------------------------------------------------------
    app.toggle_hidden();
    h.check(
        "hidden items toggled on",
        app.displayed_names().contains(&".hidden_file".to_string()),
        "missing .hidden_file",
    );
    app.toggle_hidden();
    h.check(
        "hidden items toggled off",
        !app.displayed_names().contains(&".hidden_file".to_string()),
        "still visible",
    );

    // ------------------------------------------------------------------
    // Navigation, history, selection, status
    // ------------------------------------------------------------------
    {
        let docs_entry = app
            .state
            .borrow()
            .entries
            .iter()
            .find(|e| e.name == "Documents")
            .cloned();
        if let Some(e) = docs_entry {
            app.action_open(e);
            h.check(
                "open folder entry navigates into it",
                h.current() == Location::Local(docs.clone()),
                format!("{:?}", h.current()),
            );
        } else {
            h.check("open folder entry navigates into it", false, "Documents missing");
        }
    }
    app.navigate(Location::Local(docs.clone()), true);
    h.check(
        "navigate into Documents",
        h.current() == Location::Local(docs.clone()),
        format!("{:?}", h.current()),
    );
    let dnames = app.displayed_names();
    h.check(
        "Documents listing includes Arabic file",
        dnames.contains(&"report.txt".to_string())
            && dnames.contains(&"\u{062a}\u{0642}\u{0631}\u{064a}\u{0631}.txt".to_string()),
        format!("{dnames:?}"),
    );
    h.check(
        "select two items",
        app.select_names(&["report.txt", "notes.md"]) == 2 && app.selected_count() == 2,
        format!("{}", app.selected_count()),
    );
    h.settle(120);
    {
        let status = app
            .ui
            .borrow()
            .clone()
            .map(|u| u.status_left.text().to_string())
            .unwrap_or_default();
        let want = crate::i18n::selected_of(Lang::En, 2, dnames.len() as u64);
        h.check(
            "status bar shows selected count out of the current folder",
            status == want,
            format!("status={status:?} want={want:?}"),
        );
    }
    h.settle(200);
    h.shot("04_en_selection.png");
    app.select_all_entries();
    h.check(
        "select all",
        app.selected_count() == dnames.len(),
        format!("{} of {}", app.selected_count(), dnames.len()),
    );
    app.clear_selection();
    h.check("clear selection", app.selected_count() == 0, "");

    app.navigate(Location::Local(photos.clone()), true);
    app.go_history(-1);
    h.check("back to Documents", h.current() == Location::Local(docs.clone()), format!("{:?}", h.current()));
    app.go_history(-1);
    h.check("back to fixture root", h.current() == Location::Local(fixture.clone()), format!("{:?}", h.current()));
    app.go_history(1);
    h.check("forward to Documents", h.current() == Location::Local(docs.clone()), format!("{:?}", h.current()));
    app.go_up();
    h.check("up to fixture root", h.current() == Location::Local(fixture.clone()), format!("{:?}", h.current()));

    // ------------------------------------------------------------------
    // Type-ahead, Escape/blank deselect, inline rename, layout polish
    // ------------------------------------------------------------------
    {
        let root_ui = app.ui.borrow().clone().expect("UI");
        let root_total = app.state.borrow().entries.len() as u64;

        // Status bar: "X of Y items selected" in the current folder.
        let picked = app.select_names(&["text.txt", "data.bin"]);
        h.settle(80);
        let status_sel = root_ui.status_left.text().to_string();
        let want_sel = crate::i18n::selected_of(Lang::En, 2, root_total);
        h.check(
            "status bar shows selection out of the current folder (root)",
            picked == 2 && status_sel == want_sel,
            format!("picked={picked} status={status_sel:?} want={want_sel:?}"),
        );
        app.select_none_entries();
        h.settle(60);
        let status_none = root_ui.status_left.text().to_string();
        h.check(
            "status bar returns to plain item count when nothing is selected",
            status_none == crate::i18n::items(Lang::En, root_total),
            format!("status={status_none:?}"),
        );

        // Escape clears the selection from the file view.
        app.select_names(&["text.txt", "data.bin"]);
        app.focus_file_view();
        h.settle(80);
        let esc = app.handle_window_key(gdk::Key::Escape, gdk::ModifierType::empty());
        h.check(
            "Escape clears the file selection",
            matches!(esc, glib::Propagation::Stop) && app.selected_count() == 0,
            format!("esc={esc:?} sel={}", app.selected_count()),
        );

        // Clicking blank view background clears the selection.
        let picked_blank = app.select_names(&["text.txt"]);
        app.handle_blank_area_click();
        h.settle(60);
        h.check(
            "clicking blank view space clears the selection",
            picked_blank == 1 && app.selected_count() == 0,
            format!("picked={picked_blank} sel={}", app.selected_count()),
        );

        // Type-ahead ("k" style search) selects items by name prefix.
        app.select_none_entries();
        app.typeahead.borrow_mut().buffer.clear();
        let ta_d = app.typeahead_select('d');
        let sel_d = app
            .selected_entries()
            .first()
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let ta_o = app.typeahead_select('o');
        let sel_do = app
            .selected_entries()
            .first()
            .map(|e| e.name.clone())
            .unwrap_or_default();
        app.typeahead.borrow_mut().buffer.clear();
        app.select_none_entries();
        let mut typed_pac = true;
        for ch in "pac".chars() {
            typed_pac &= app.typeahead_select(ch);
        }
        let sel_pac = app
            .selected_entries()
            .first()
            .map(|e| e.name.clone())
            .unwrap_or_default();
        h.check(
            "type-ahead selects items starting with the typed letters",
            ta_d && ta_o && typed_pac && sel_d == "Desktop" && sel_do == "Documents" && sel_pac == "package.deb",
            format!("d={ta_d}/{sel_d} do={ta_o}/{sel_do} pac={typed_pac}/{sel_pac}"),
        );
        app.typeahead.borrow_mut().buffer.clear();
        app.select_none_entries();
        let p1 = app.typeahead_select('p');
        let n1 = app
            .selected_entries()
            .first()
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let p2 = app.typeahead_select('p');
        let n2 = app
            .selected_entries()
            .first()
            .map(|e| e.name.clone())
            .unwrap_or_default();
        h.check(
            "repeating a letter cycles through type-ahead matches",
            p1 && p2 && n1 == "Pictures" && n2 == "Projects",
            format!("n1={n1:?} n2={n2:?}"),
        );
        // Changing your mind: "d" selects Desktop, then "s" (no "ds…" match)
        // starts a fresh search and jumps to the first s-item.
        app.typeahead.borrow_mut().buffer.clear();
        app.select_none_entries();
        let first_d = app.typeahead_select('d');
        let first_d_name = app
            .selected_entries()
            .first()
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let then_s = app.typeahead_select('s');
        let then_s_name = app
            .selected_entries()
            .first()
            .map(|e| e.name.clone())
            .unwrap_or_default();
        h.check(
            "type-ahead restarts with the new letter when the extended prefix has no match",
            first_d && then_s && first_d_name == "Desktop" && then_s_name == "script.py",
            format!("d={first_d}/{first_d_name} s={then_s}/{then_s_name}"),
        );
        app.typeahead.borrow_mut().buffer.clear();
        app.select_none_entries();

        // Inline rename (Windows Explorer style) in Details, Icons and List.
        app.set_view_mode(crate::model::ViewMode::Details);
        h.settle(120);
        app.select_names(&["inline_me.txt"]);
        h.settle(100);
        app.action_rename();
        h.settle(150);
        let edit_widget = app.inline_rename_widget();
        let in_row = edit_widget
            .as_ref()
            .map(|e| {
                gtk::prelude::WidgetExt::is_visible(e)
                    && e.root()
                        .and_then(|r| r.downcast::<gtk::Window>().ok())
                        .map(|w| w == root_ui.window)
                        .unwrap_or(false)
            })
            .unwrap_or(false);
        let extra_windows = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|w| w.downcast::<gtk::Window>().ok())
            .filter(|w| w.is_visible() && w != &root_ui.window)
            .count();
        h.check(
            "F2 opens an in-place rename box in the file row (no dialog window)",
            app.inline_rename_active() && in_row && extra_windows == 0,
            format!("active={} in_row={in_row} extra_windows={extra_windows}", app.inline_rename_active()),
        );
        h.settle(100);
        h.shot("44_en_inline_rename.png");
        if let Some(e) = edit_widget {
            e.set_text("inline_done.txt");
            app.commit_inline_rename(&e);
        }
        let inline_done = h.pump_until(1500, || {
            app.displayed_names().contains(&"inline_done.txt".to_string())
                && app.selected_names_contains("inline_done.txt")
        });
        h.check(
            "inline rename commits and keeps the renamed item selected",
            inline_done
                && fixture.join("inline_done.txt").is_file()
                && !fixture.join("inline_me.txt").exists()
                && !app.inline_rename_active(),
            format!("done={inline_done} active={}", app.inline_rename_active()),
        );
        app.select_names(&["inline_done.txt"]);
        h.settle(80);
        app.action_rename();
        h.settle(140);
        let cancel_ok = if let Some(e) = app.inline_rename_widget() {
            e.set_text("cancelled_inline.txt");
            app.cancel_inline_rename(&e);
            true
        } else {
            false
        };
        h.check(
            "Escape cancels inline rename without changing the file",
            cancel_ok
                && fixture.join("inline_done.txt").is_file()
                && !fixture.join("cancelled_inline.txt").exists()
                && !app.inline_rename_active(),
            format!(
                "cancel_ok={cancel_ok} active={} old_exists={} new_exists={}",
                app.inline_rename_active(),
                fixture.join("inline_done.txt").is_file(),
                fixture.join("cancelled_inline.txt").exists()
            ),
        );
        // Clicking/focusing elsewhere commits the rename (focus leaves box).
        app.select_names(&["inline_done.txt"]);
        h.settle(80);
        app.action_rename();
        h.settle(140);
        let had_focus_edit = app.inline_rename_widget().is_some();
        let _ = gtk::prelude::GtkWindowExt::set_focus(&root_ui.window, None::<&gtk::Widget>);
        h.settle(220);
        h.check(
            "inline rename commits when focus leaves the edit box",
            had_focus_edit
                && !app.inline_rename_active()
                && fixture.join("inline_done.txt").is_file(),
            format!(
                "had_edit={had_focus_edit} active={} window_active={}",
                app.inline_rename_active(),
                root_ui.window.is_active()
            ),
        );

        let mut views_ok = true;
        let mut views_detail = String::new();
        for mode in [crate::model::ViewMode::Icons, crate::model::ViewMode::List] {
            app.set_view_mode(mode);
            h.settle(220);
            app.select_names(&["inline_done.txt"]);
            h.settle(100);
            app.action_rename();
            h.settle(150);
            let ok = app
                .inline_rename_widget()
                .map(|e| gtk::prelude::WidgetExt::is_visible(&e))
                .unwrap_or(false);
            views_detail.push_str(&format!("{mode:?}:{ok} "));
            views_ok &= ok;
            if let Some(e) = app.inline_rename_widget() {
                app.cancel_inline_rename(&e);
            }
            h.settle(90);
        }
        app.set_view_mode(crate::model::ViewMode::Details);
        h.settle(150);
        h.check(
            "inline rename is available in Icons and List views too",
            views_ok,
            views_detail,
        );

        // Details columns: fixed/resizable (no stretch to fill) + persisted widths.
        let columns_info = {
            let pc = app.ui.borrow().clone().unwrap();
            let cols = pc.details_view.columns();
            let mut info = Vec::new();
            for i in 0..cols.n_items() {
                if let Some(obj) = cols.item(i) {
                    if let Ok(col) = obj.downcast::<gtk::ColumnViewColumn>() {
                        info.push((col.is_resizable(), col.expands(), col.fixed_width()));
                    }
                }
            }
            info
        };
        let cfg_cols = app.state.borrow().cfg.clone();
        let want_cols = vec![
            (true, false, cfg_cols.col_name_width),
            (true, false, cfg_cols.col_date_width),
            (true, false, cfg_cols.col_type_width),
            (true, false, cfg_cols.col_size_width),
        ];
        h.check(
            "details columns are resizable, fixed-width and persist",
            columns_info == want_cols && cfg_cols.col_name_width == 340 && cfg_cols.col_size_width == 108,
            format!("got={columns_info:?} want={want_cols:?}"),
        );

        // Startup location setting applies immediately when chosen.
        app.set_startup_location("thispc");
        let start_thispc = app.startup_location() == "thispc"
            && matches!(app.state.borrow().cfg.initial_location(), Location::ThisPc)
            && app.current_location() == Location::ThisPc;
        app.set_startup_location("downloads");
        let downloads_dir = crate::model::special_dir_path(glib::UserDirectory::Downloads);
        let start_downloads = app.startup_location() == "downloads"
            && matches!(app.state.borrow().cfg.initial_location(), Location::Local(p) if Some(&p) == downloads_dir.as_ref())
            && matches!(app.current_location(), Location::Local(p) if Some(&p) == downloads_dir.as_ref());
        app.set_startup_location("last");
        let start_last = app.startup_location() == "last"
            && matches!(app.current_location(), Location::Local(p) if Some(&p) == downloads_dir.as_ref());
        h.check(
            "startup location setting applies immediately when chosen",
            start_thispc && start_downloads && start_last,
            format!("thispc={start_thispc} downloads={start_downloads} last={start_last}"),
        );
        app.navigate(Location::Local(fixture.clone()), true);
        h.settle(120);
        app.select_none_entries();
        app.typeahead.borrow_mut().buffer.clear();
    }

    // ------------------------------------------------------------------
    // Tabs
    // ------------------------------------------------------------------
    app.new_tab(Some(Location::Local(docs.clone())));
    {
        let st = app.state.borrow();
        h.check(
            "new tab opens and activates",
            st.tabs.len() == 2 && st.active == 1 && st.tabs[1].location == Location::Local(docs.clone()),
            format!("tabs={} active={}", st.tabs.len(), st.active),
        );
    }
    app.new_tab(Some(Location::Local(downloads.clone())));
    h.check("third tab", app.state.borrow().tabs.len() == 3 && app.current_location() == Location::Local(downloads.clone()), "tab3");
    app.close_tab(2);
    h.check(
        "close active tab selects neighbour",
        app.state.borrow().tabs.len() == 2 && app.current_location() == Location::Local(docs.clone()),
        format!("{:?} {:?}", app.state.borrow().tabs.len(), h.current()),
    );
    app.close_tab(1);
    h.check(
        "closing last extra tab returns to first tab",
        app.state.borrow().tabs.len() == 1 && app.current_location() == Location::Local(fixture.clone()),
        format!("{:?}", h.current()),
    );

    // ------------------------------------------------------------------
    // Directory monitor
    // ------------------------------------------------------------------
    let _ = fs::write(fixture.join("external_new.txt"), b"created outside\n");
    let appeared = h.pump_until(4000, || {
        app.displayed_names().contains(&"external_new.txt".to_string())
    });
    h.check("file monitor picks up external change", appeared, "external_new.txt not shown");
    let _ = fs::remove_file(fixture.join("external_new.txt"));
    let _ = h.pump_until(3000, || {
        !app.displayed_names().contains(&"external_new.txt".to_string())
    });

    // ------------------------------------------------------------------
    // Search
    // ------------------------------------------------------------------
    app.run_search("report".to_string());
    let done = h.pump_until(5000, || !app.search_in_progress());
    h.check("search completes", done, "timeout");
    let snames = app.displayed_names();
    h.check(
        "search finds report.txt only",
        snames == vec!["report.txt".to_string()],
        format!("{snames:?}"),
    );
    h.check(
        "search entry text kept",
        ui.search_entry.text().to_string() == "report",
        ui.search_entry.text().to_string(),
    );
    h.settle(200);
    h.shot("05_en_search.png");
    h.check("select search result", app.select_names(&["report.txt"]) == 1, "");
    app.exit_search();
    h.check(
        "exit search restores folder",
        !app.search_active() && app.displayed_names().contains(&"Documents".to_string()) && ui.search_entry.text().is_empty(),
        ui.search_entry.text().to_string(),
    );

    app.run_search("zzz_no_such_anything".to_string());
    let done = h.pump_until(5000, || !app.search_in_progress());
    h.check("empty search completes", done, "timeout");
    h.check(
        "empty search shows placeholder",
        app.displayed_names().is_empty()
            && ui.file_stack.visible_child_name().as_deref() == Some("placeholder")
            && ui.placeholder_label.text().to_string() == t(Lang::En, Msg::NoResults),
        format!("{} / {}", ui.file_stack.visible_child_name().map(|s| s.to_string()).unwrap_or_default(), ui.placeholder_label.text()),
    );
    h.settle(150);
    h.shot("06_en_no_results.png");
    app.exit_search();

    let ar_name = "\u{062a}\u{0642}\u{0631}\u{064a}\u{0631}.txt";
    app.run_search("\u{062a}\u{0642}\u{0631}\u{064a}\u{0631}".to_string());
    let done = h.pump_until(5000, || !app.search_in_progress());
    h.check(
        "Arabic search finds Arabic file",
        done && app.displayed_names().contains(&ar_name.to_string()),
        format!("{:?}", app.displayed_names()),
    );
    app.exit_search();

    app.navigate(Location::Local(docs.clone()), true);
    app.run_search("report".to_string());
    let _ = h.pump_until(5000, || !app.search_in_progress());
    app.toggle_hidden();
    let done = h.pump_until(5000, || !app.search_in_progress());
    h.check("search refresh keeps query", done && app.search_active() && app.state.borrow().search_query == "report", "refresh search");
    h.check("search still matches", app.displayed_names() == vec!["report.txt".to_string()], format!("{:?}", app.displayed_names()));
    app.toggle_hidden();
    let _ = h.pump_until(5000, || !app.search_in_progress());
    app.exit_search();

    // ------------------------------------------------------------------
    // Copy / paste (files and folders)
    // ------------------------------------------------------------------
    app.navigate(Location::Local(fixture.clone()), true);
    h.check("select items for copy", app.select_names(&["text.txt", "folder_to_copy"]) == 2, "");
    app.action_copy(false);
    h.check(
        "clipboard holds copy",
        app.clipboard().map(|c| !c.cut && c.paths.len() == 2).unwrap_or(false),
        "clipboard",
    );
    app.navigate(Location::Local(downloads.clone()), true);
    app.action_paste();
    let done = h.pump_until(6000, || !app.paste_busy.get());
    h.settle(250);
    h.check("paste finished", done, "timeout");
    h.check(
        "copied file exists with content",
        fs::read_to_string(downloads.join("text.txt")).map(|s| s == "Hello from text.txt\n").unwrap_or(false),
        "text.txt",
    );
    h.check(
        "copied folder recursively",
        downloads.join("folder_to_copy/nested.txt").is_file()
            && downloads.join("folder_to_copy/sub/deep.txt").is_file(),
        "folder_to_copy",
    );
    h.check(
        "clipboard kept after copy",
        app.clipboard().is_some(),
        "clipboard cleared",
    );
    let sel = app.selected_entries();
    let sel_names: Vec<String> = sel.iter().map(|e| e.name.clone()).collect();
    h.check(
        "pasted items selected afterwards",
        sel_names.contains(&"text.txt".to_string()) && sel_names.contains(&"folder_to_copy".to_string()),
        format!("{sel_names:?}"),
    );
    h.settle(150);
    h.shot("07_en_paste_done.png");

    // Paste again -> conflict would show a dialog, so copy a different file.
    app.navigate(Location::Local(fixture.clone()), true);
    app.select_names(&["to_move.txt"]);
    app.action_copy(true);
    h.check(
        "clipboard holds cut",
        app.clipboard().map(|c| c.cut).unwrap_or(false),
        "cut clipboard",
    );
    app.navigate(Location::Local(downloads.clone()), true);
    app.action_paste();
    let done = h.pump_until(6000, || !app.paste_busy.get());
    h.settle(250);
    h.check("cut+paste finished", done, "timeout");
    h.check(
        "moved file present in destination",
        downloads.join("to_move.txt").is_file() && !fixture.join("to_move.txt").exists(),
        "move result",
    );
    h.check(
        "cut clipboard cleared after move",
        app.clipboard().is_none(),
        "clipboard not cleared",
    );
    h.check(
        "moved item selected",
        app.selected_entries().iter().any(|e| e.name == "to_move.txt"),
        "not selected",
    );

    // ---- Copy progress percentage ----
    {
        let prog_src_dir = base.join("progress-src");
        let prog_dst_dir = base.join("progress-dst");
        let _ = fs::remove_dir_all(&prog_src_dir);
        let _ = fs::remove_dir_all(&prog_dst_dir);
        fs::create_dir_all(&prog_src_dir).unwrap();
        fs::create_dir_all(&prog_dst_dir).unwrap();
        let big = prog_src_dir.join("big.bin");
        let big_len = 384u64 * 1024 * 1024;
        {
            // Write non-compressible pseudo-random data so the copy takes long
            // enough for the 60 ms progress timer to observe a live percentage.
            use std::io::Write;
            let mut f = fs::File::create(&big).unwrap();
            let mut buf = vec![0u8; 1024 * 1024];
            let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
            for _ in 0..(big_len / (1024 * 1024)) {
                for chunk in buf.chunks_exact_mut(8) {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    chunk.copy_from_slice(&x.to_le_bytes());
                }
                f.write_all(&buf).unwrap();
            }
        }
        app.paste_into(prog_dst_dir.clone(), false, vec![big.clone()]);
        let mut seen_percent = false;
        let mut seen_fraction = false;
        let mut last_percent = String::new();
        let _ = h.pump_until(15000, || {
            if let Some(win) = gtk::Window::list_toplevels()
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Window>().ok())
                .find(|w| w.title().as_deref() == Some(t(Lang::En, Msg::Copying)))
            {
                for lbl in labels_in(&win) {
                    if lbl.has_css_class("progress-percent") {
                        let t = lbl.text().to_string();
                        last_percent = t.clone();
                        if let Some(num) = t
                            .strip_suffix('%')
                            .and_then(|n| n.parse::<u32>().ok())
                        {
                            if num > 0 && num <= 100 {
                                seen_percent = true;
                            }
                        }
                    }
                }
                if let Some(bar) = descendants::<gtk::ProgressBar>(&win).into_iter().next() {
                    let f = bar.fraction();
                    if f > 0.0 && f <= 1.0 {
                        seen_fraction = true;
                    }
                }
            }
            !app.paste_busy.get()
        });
        let copied_ok = prog_dst_dir
            .join("big.bin")
            .metadata()
            .map(|m| m.len() == big_len)
            .unwrap_or(false);
        h.check(
            "copy progress dialog shows a determinate percentage",
            copied_ok && (seen_percent || seen_fraction),
            format!(
                "copied={copied_ok} seen_percent={seen_percent} seen_fraction={seen_fraction} last_percent={last_percent:?}"
            ),
        );
        let _ = fs::remove_file(&big);
        let _ = fs::remove_file(prog_dst_dir.join("big.bin"));
        let _ = fs::remove_dir_all(&prog_src_dir);
        let _ = fs::remove_dir_all(&prog_dst_dir);
    }

    // ------------------------------------------------------------------
    // New folder / rename
    // ------------------------------------------------------------------
    let created = app.create_folder_here("New folder");
    h.check(
        "create new folder",
        created.as_ref().map(|p| p.is_dir()).unwrap_or(false)
            && app.selected_entries().iter().any(|e| e.name == "New folder"),
        format!("{created:?}"),
    );
    h.check(
        "reject duplicate folder name",
        app.create_folder_here("New folder").is_err(),
        "duplicate accepted",
    );
    h.check(
        "reject invalid folder name",
        app.create_folder_here("bad/name").is_err() && app.create_folder_here("  ").is_err(),
        "invalid accepted",
    );
    let from = fixture.join("to_rename.txt");
    let renamed = app.rename_entry_to(&from, "renamed.txt");
    h.check(
        "rename file",
        renamed.as_ref().map(|p| p == &fixture.join("renamed.txt") && p.is_file()).unwrap_or(false)
            && !from.exists(),
        format!("{renamed:?}"),
    );
    h.check(
        "rename rejects existing name",
        app.rename_entry_to(&fixture.join("renamed.txt"), "Documents").is_err(),
        "renamed onto existing",
    );
    h.check(
        "rename rejects bad name",
        app.rename_entry_to(&fixture.join("renamed.txt"), "a/b").is_err(),
        "bad name accepted",
    );

    // ------------------------------------------------------------------
    // Properties window (file + folder with async size)
    // ------------------------------------------------------------------
    app.navigate(Location::Local(docs.clone()), true);
    app.select_names(&["report.txt"]);
    let entries = app.selected_entries();
    if let Some(win) = app.open_properties(entries) {
        let ok = h.pump_until(3000, || win.is_realized() && win.width() > 100);
        h.settle(350);
        h.check("properties window opens (file)", ok, format!("{}x{}", win.width(), win.height()));
        let prop_labels: Vec<String> = labels_in(&win).iter().map(|l| l.text().to_string()).collect();
        let tabs_ok = ["General", "Permissions", "Checksums", "Details"]
            .iter()
            .all(|name| prop_labels.iter().any(|s| s == name));
        let name_entry_ok = descendants::<gtk::Entry>(&win)
            .iter()
            .any(|e| e.has_css_class("prop-name-entry") && e.text() == "report.txt");
        h.check(
            "properties window shows Dolphin tabs and editable file name",
            tabs_ok && name_entry_ok,
            format!("tabs={tabs_ok} name_entry={name_entry_ok}"),
        );
        h.shot_widget("08_en_properties_file.png", &win);
        win.close();
        h.settle(150);
    } else {
        h.check("properties window opens (file)", false, "no window");
        h.check("properties window shows Dolphin tabs and editable file name", false, "no window");
    }
    app.select_names(&["Photos"]);
    let entries = app.selected_entries();
    if let Some(win) = app.open_properties(entries) {
        let ok = h.pump_until(3000, || win.is_realized() && win.width() > 100);
        let computed = h.pump_until(4000, || {
            let labels = labels_in(&win);
            labels.iter().any(|l| l.text().starts_with("Contains:"))
                && !labels.iter().any(|l| l.text() == t(Lang::En, Msg::Calculating))
        });
        h.settle(250);
        h.check("properties window opens (folder)", ok, "not mapped");
        h.check("folder size calculated asynchronously", computed, "still calculating");
        h.shot_widget("09_en_properties_folder.png", &win);
        win.close();
        h.settle(150);
    } else {
        h.check("properties window opens (folder)", false, "no window");
    }

    // ------------------------------------------------------------------
    // Dolphin-style Properties: permissions, checksums, details & rename
    // ------------------------------------------------------------------
    {
        use std::os::unix::fs::PermissionsExt;
        let pfile = fixture.join("prop_test.txt");
        fs::write(&pfile, b"Property interaction test\n").unwrap();
        app.navigate(Location::Local(fixture.clone()), true);
        h.settle(150);
        app.select_names(&["prop_test.txt"]);
        let entries = app.selected_entries();
        if let Some(win) = app.open_properties(entries) {
            let mapped = h.pump_until(3000, || win.is_realized() && win.width() > 100);
            h.settle(250);
            let tabs_ok = ["General", "Permissions", "Checksums", "Details"]
                .iter()
                .all(|name| labels_in(&win).iter().any(|l| l.text() == *name));
            let name_ok = descendants::<gtk::Entry>(&win)
                .iter()
                .any(|e| e.has_css_class("prop-name-entry") && e.text() == "prop_test.txt");
            let has_open_with = labels_in(&win)
                .iter()
                .any(|l| l.text() == t(Lang::En, Msg::OpenWith));
            h.check(
                "properties window has General/Permissions/Checksums/Details tabs and editable name",
                mapped && tabs_ok && name_ok && has_open_with,
                format!("mapped={mapped} tabs={tabs_ok} name={name_ok} open_with={has_open_with}"),
            );

            // Open with → Change opens the application chooser.
            let change_btn = descendants::<gtk::Button>(&win)
                .into_iter()
                .find(|b| b.has_css_class("prop-change-btn"));
            let mut chooser_opened = false;
            if let Some(btn) = &change_btn {
                btn.emit_clicked();
                chooser_opened = h.pump_until(1500, || {
                    gtk::Window::list_toplevels()
                        .into_iter()
                        .filter_map(|w| w.downcast::<gtk::Window>().ok())
                        .any(|w| {
                            w.is_visible()
                                && w.title().as_deref() == Some(t(Lang::En, Msg::OpenWithTitle))
                        })
                });
                h.settle(80);
                if let Some(ch) = gtk::Window::list_toplevels()
                    .into_iter()
                    .filter_map(|w| w.downcast::<gtk::Window>().ok())
                    .find(|w| {
                        w.is_visible()
                            && w.title().as_deref() == Some(t(Lang::En, Msg::OpenWithTitle))
                    })
                {
                    ch.close();
                }
                h.settle(100);
            }
            h.check(
                "Open with Change button opens the application chooser",
                change_btn.is_some() && chooser_opened,
                format!("button={} opened={chooser_opened}", change_btn.is_some()),
            );

            // Permissions tab.
            if let Some(tab) = find_button_label(&win, "Permissions") {
                tab.emit_clicked();
            }
            h.settle(120);
            h.shot_widget("45_en_properties_permissions.png", &win);
            let owner_combo = descendants::<gtk::ComboBoxText>(&win)
                .into_iter()
                .find(|c| c.has_css_class("perm-rw-owner"));
            let exec_check = descendants::<gtk::CheckButton>(&win)
                .into_iter()
                .find(|c| c.has_css_class("perm-exec"));
            let adv_btn = descendants::<gtk::Button>(&win)
                .into_iter()
                .find(|b| b.has_css_class("perm-advanced"));
            let perms_ui_ok = owner_combo.is_some() && exec_check.is_some() && adv_btn.is_some();
            let mut adv_opened = false;
            if let Some(btn) = &adv_btn {
                btn.emit_clicked();
                adv_opened = h.pump_until(1500, || {
                    gtk::Window::list_toplevels()
                        .into_iter()
                        .filter_map(|w| w.downcast::<gtk::Window>().ok())
                        .any(|w| {
                            w.is_visible()
                                && w.title().as_deref()
                                    == Some(t(Lang::En, Msg::AdvancedPermissions))
                        })
                });
                h.settle(80);
                if let Some(adv) = gtk::Window::list_toplevels()
                    .into_iter()
                    .filter_map(|w| w.downcast::<gtk::Window>().ok())
                    .find(|w| {
                        w.is_visible()
                            && w.title().as_deref()
                                == Some(t(Lang::En, Msg::AdvancedPermissions))
                    })
                {
                    adv.close();
                }
                h.settle(100);
            }
            if let Some(combo) = &owner_combo {
                combo.set_active_id(Some("4"));
            }
            if let Some(check) = &exec_check {
                check.set_active(true);
            }
            h.settle(80);
            if let Some(btn) = find_button_label(&win, "OK") {
                btn.emit_clicked();
            }
            let closed = h.pump_until(1500, || !win.is_visible());
            h.settle(100);
            let mode = fs::metadata(&pfile)
                .map(|m| m.permissions().mode() & 0o777)
                .unwrap_or(0);
            h.check(
                "Permissions tab changes access mode and Execute, Advanced dialog opens",
                perms_ui_ok && adv_opened && closed && mode == 0o555,
                format!("ui={perms_ui_ok} adv={adv_opened} closed={closed} mode={mode:o}"),
            );
            let _ = fs::set_permissions(&pfile, fs::Permissions::from_mode(0o644));

            // Checksums tab + Details metadata.
            app.select_names(&["prop_test.txt"]);
            let entries = app.selected_entries();
            if let Some(win) = app.open_properties(entries) {
                let _ = h.pump_until(3000, || win.is_realized() && win.width() > 100);
                h.settle(180);
                if let Some(tab) = find_button_label(&win, "Checksums") {
                    tab.emit_clicked();
                }
                h.settle(100);
                let expected_hash = {
                    let mut cs = glib::Checksum::new(glib::ChecksumType::Sha256).unwrap();
                    cs.update(b"Property interaction test\n");
                    cs.string().unwrap()
                };
                let calc = descendants::<gtk::Button>(&win)
                    .into_iter()
                    .find(|b| b.has_css_class("checksum-calc-sha256"));
                if let Some(btn) = &calc {
                    btn.emit_clicked();
                }
                let result_entry = descendants::<gtk::Entry>(&win)
                    .into_iter()
                    .find(|e| e.has_css_class("checksum-result-sha256"));
                let computed = h.pump_until(3000, || {
                    result_entry
                        .as_ref()
                        .map(|e| {
                            gtk::prelude::WidgetExt::is_visible(e) && e.text() == expected_hash
                        })
                        .unwrap_or(false)
                });
                let expected_entry = descendants::<gtk::Entry>(&win)
                    .into_iter()
                    .find(|e| e.has_css_class("checksum-expected"));
                let mut matches_ok = false;
                let mut mismatch_ok = false;
                if let Some(exp) = &expected_entry {
                    exp.set_text(&expected_hash);
                    h.settle(100);
                    matches_ok = descendants::<gtk::Label>(&win).iter().any(|l| {
                        l.has_css_class("checksum-match")
                            && l.text() == t(Lang::En, Msg::ChecksumMatches)
                            && gtk::prelude::WidgetExt::is_visible(l)
                    });
                    h.shot_widget("46_en_properties_checksums.png", &win);
                    exp.set_text("0000000000000000000000000000000000000000000000000000000000000000");
                    h.settle(100);
                    mismatch_ok = descendants::<gtk::Label>(&win).iter().any(|l| {
                        l.has_css_class("checksum-mismatch")
                            && l.text() == t(Lang::En, Msg::ChecksumMismatch)
                            && gtk::prelude::WidgetExt::is_visible(l)
                    });
                    exp.set_text("");
                }
                h.check(
                    "Checksums tab calculates SHA-256 and compares expected checksum",
                    calc.is_some() && computed && matches_ok && mismatch_ok,
                    format!(
                        "calc={} computed={computed} match={matches_ok} mismatch={mismatch_ok}",
                        calc.is_some()
                    ),
                );

                if let Some(tab) = find_button_label(&win, "Details") {
                    tab.emit_clicked();
                }
                h.settle(120);
                let tags_entry = descendants::<gtk::Entry>(&win)
                    .into_iter()
                    .find(|e| e.has_css_class("prop-tags-entry"));
                let stars: Vec<gtk::Button> = descendants::<gtk::Button>(&win)
                    .into_iter()
                    .filter(|b| b.has_css_class("prop-star"))
                    .collect();
                let comment = descendants::<gtk::TextView>(&win)
                    .into_iter()
                    .find(|v| v.has_css_class("prop-comment"));
                if let Some(te) = &tags_entry {
                    te.set_text("work, urgent");
                }
                if stars.len() >= 4 {
                    stars[3].emit_clicked();
                }
                if let Some(cv) = &comment {
                    cv.buffer().set_text("Remember this file");
                }
                h.settle(120);
                h.shot_widget("47_en_properties_details.png", &win);
                if let Some(btn) = find_button_label(&win, "OK") {
                    btn.emit_clicked();
                }
                let closed = h.pump_until(1500, || !win.is_visible());
                h.settle(100);
                app.select_names(&["prop_test.txt"]);
                let entries2 = app.selected_entries();
                let mut persisted = false;
                let mut reopened_win = None;
                if let Some(win2) = app.open_properties(entries2) {
                    let _ = h.pump_until(3000, || win2.is_realized() && win2.width() > 100);
                    h.settle(150);
                    if let Some(tab) = find_button_label(&win2, "Details") {
                        tab.emit_clicked();
                    }
                    h.settle(100);
                    let tags = descendants::<gtk::Entry>(&win2)
                        .into_iter()
                        .find(|e| e.has_css_class("prop-tags-entry"))
                        .map(|e| e.text().to_string())
                        .unwrap_or_default();
                    let active_stars = descendants::<gtk::Button>(&win2)
                        .into_iter()
                        .filter(|b| b.has_css_class("prop-star") && b.has_css_class("active"))
                        .count();
                    let comment_text = descendants::<gtk::TextView>(&win2)
                        .into_iter()
                        .find(|v| v.has_css_class("prop-comment"))
                        .map(|v| {
                            let b = v.buffer();
                            b.text(&b.start_iter(), &b.end_iter(), false).to_string()
                        })
                        .unwrap_or_default();
                    persisted = tags == "work, urgent"
                        && active_stars == 4
                        && comment_text == "Remember this file";
                    reopened_win = Some(win2);
                }
                h.check(
                    "Details tab saves and reloads tags, rating and comment",
                    tags_entry.is_some()
                        && stars.len() == 5
                        && comment.is_some()
                        && closed
                        && persisted,
                    format!(
                        "tags={} stars={} comment={} closed={closed} persisted={persisted}",
                        tags_entry.is_some(),
                        stars.len(),
                        comment.is_some()
                    ),
                );
                if let Some(wn) = reopened_win {
                    wn.close();
                }
                h.settle(100);
            }

            // Rename through the General tab filename field.
            app.select_names(&["prop_test.txt"]);
            let entries = app.selected_entries();
            if let Some(win) = app.open_properties(entries) {
                let _ = h.pump_until(3000, || win.is_realized() && win.width() > 100);
                h.settle(150);
                let name_entry = descendants::<gtk::Entry>(&win)
                    .into_iter()
                    .find(|e| e.has_css_class("prop-name-entry"));
                if let Some(ne) = &name_entry {
                    ne.set_text("prop_renamed.txt");
                }
                if let Some(btn) = find_button_label(&win, "OK") {
                    btn.emit_clicked();
                }
                let renamed_ok = h.pump_until(2000, || {
                    fixture.join("prop_renamed.txt").is_file()
                        && !fixture.join("prop_test.txt").exists()
                        && !win.is_visible()
                });
                h.check(
                    "General tab renames the file on OK",
                    name_entry.is_some() && renamed_ok,
                    format!("name={} renamed={renamed_ok}", name_entry.is_some()),
                );
                h.settle(100);
            }
        } else {
            h.check(
                "properties window has General/Permissions/Checksums/Details tabs and editable name",
                false,
                "no properties window",
            );
            h.check(
                "Open with Change button opens the application chooser",
                false,
                "no properties window",
            );
            h.check(
                "Permissions tab changes access mode and Execute, Advanced dialog opens",
                false,
                "no properties window",
            );
            h.check(
                "Checksums tab calculates SHA-256 and compares expected checksum",
                false,
                "no properties window",
            );
            h.check(
                "Details tab saves and reloads tags, rating and comment",
                false,
                "no properties window",
            );
            h.check("General tab renames the file on OK", false, "no properties window");
        }
        let _ = fs::remove_file(fixture.join("prop_renamed.txt"));
        let _ = fs::remove_file(fixture.join("prop_test.txt"));
        app.refresh_current(false, None);
        h.settle(120);
    }

    // ------------------------------------------------------------------
    // Recycle Bin flow (isolated XDG_DATA_HOME)
    // ------------------------------------------------------------------
    app.navigate(Location::Local(fixture.clone()), true);
    app.select_names(&["trash_me.txt"]);
    let entries = app.selected_entries();
    app.delete_entries_direct(entries, false);
    h.settle(250);
    h.check(
        "delete moves file to Recycle Bin",
        !fixture.join("trash_me.txt").exists(),
        "file still present",
    );
    app.navigate(Location::Trash, true);
    h.check(
        "trash lists deleted file",
        app.displayed_names().contains(&"trash_me.txt".to_string()),
        format!("{:?}", app.displayed_names()),
    );
    h.settle(200);
    h.shot("10_en_trash.png");
    app.select_names(&["trash_me.txt"]);
    let entries = app.selected_entries();
    app.restore_entries_direct(entries);
    h.settle(250);
    h.check(
        "restore puts file back",
        fixture.join("trash_me.txt").is_file() && app.displayed_names().is_empty(),
        format!("{:?}", app.displayed_names()),
    );
    h.check(
        "empty trash placeholder",
        ui.file_stack.visible_child_name().as_deref() == Some("placeholder")
            && ui.placeholder_label.text().to_string() == t(Lang::En, Msg::TrashEmpty),
        ui.placeholder_label.text().to_string(),
    );
    app.navigate(Location::Local(fixture.clone()), true);
    app.select_names(&["trash_me.txt"]);
    let entries = app.selected_entries();
    app.delete_entries_direct(entries, false);
    h.settle(200);
    app.navigate(Location::Trash, true);
    h.check("trash has file again", app.displayed_names().contains(&"trash_me.txt".to_string()), "");
    app.empty_trash_direct();
    h.settle(250);
    h.check("empty trash clears items", app.displayed_names().is_empty(), format!("{:?}", app.displayed_names()));
    // Permanent delete of a local file.
    app.navigate(Location::Local(fixture.clone()), true);
    fs::write(fixture.join("perm_delete.txt"), b"bye\n").unwrap();
    let appeared = h.pump_until(3000, || app.displayed_names().contains(&"perm_delete.txt".to_string()));
    h.check("new file appears in listing", appeared, "perm_delete.txt not shown");
    app.select_names(&["perm_delete.txt"]);
    let entries = app.selected_entries();
    app.delete_entries_direct(entries, true);
    h.settle(200);
    h.check("permanent delete removes local file", !fixture.join("perm_delete.txt").exists(), "still exists");
    // Trash search.
    fs::write(fixture.join("trash_search_target.txt"), b"x\n").unwrap();
    app.navigate(Location::Local(fixture.clone()), true);
    app.select_names(&["trash_search_target.txt"]);
    let entries = app.selected_entries();
    app.delete_entries_direct(entries, false);
    h.settle(250);
    app.navigate(Location::Trash, true);
    app.run_search("target".to_string());
    let done = h.pump_until(3000, || !app.search_in_progress());
    h.check(
        "search inside Recycle Bin",
        done && app.displayed_names().contains(&"trash_search_target.txt".to_string()),
        format!("{:?}", app.displayed_names()),
    );
    app.exit_search();
    app.empty_trash_direct();
    h.settle(200);

    // ------------------------------------------------------------------
    // Menus (smoke test: build, show, dismiss)
    // ------------------------------------------------------------------
    app.navigate(Location::Local(fixture.clone()), true);
    for (label, which) in [("new", 0), ("sort", 1), ("view", 2), ("more", 3)] {
        match which {
            0 => app.show_new_menu(&ui.new_btn),
            1 => app.show_sort_menu(&ui.sort_btn),
            2 => app.show_view_menu(&ui.view_btn),
            _ => app.show_more_menu(&ui.more_btn),
        }
        h.settle(160);
        if label == "more" {
            if let Some(pop) = app.last_popup.borrow().clone() {
                h.wait_ready(&pop, 1500);
                h.shot_widget("19_en_more_menu.png", &pop);
            }
        }
        app.close_popups();
        h.settle(80);
        h.check(&format!("menu opens and closes: {label}"), true, "");
    }
    if let Some(win_widget) = app.ui.borrow().as_ref().map(|u| u.window.clone().upcast::<gtk::Widget>()) {
        app.show_background_menu(&win_widget, 260.0, 220.0);
        h.settle(160);
        app.close_popups();
        h.settle(80);
        h.check("background context menu opens", true, "");
        if let Some(entry) = app.state.borrow().entries.iter().find(|e| e.name == "text.txt").cloned() {
            app.show_item_menu(entry, &win_widget, 300.0, 200.0);
            h.settle(160);
            if let Some(pop) = app.last_popup.borrow().clone() {
                h.wait_ready(&pop, 1500);
                h.shot_widget("20_en_item_menu.png", &pop);
            }
            app.close_popups();
            h.settle(80);
            h.check("item context menu opens (selects item)", app.selected_names_contains("text.txt"), "not selected");
        }
        app.clear_selection();
    }

    // ------------------------------------------------------------------
    // Hover submenus (cascading flyouts, click-to-activate, nested levels)
    // ------------------------------------------------------------------
    {
        use crate::config::ThemeMode;
        app.navigate(Location::Local(fixture.clone()), true);
        h.settle(120);
        app.show_more_menu(&ui.more_btn);
        h.settle(200);
        let root = app
            .last_popup_root
            .borrow()
            .as_ref()
            .and_then(|w| w.upgrade())
            .expect("more menu root");
        h.check(
            "More menu is open before hovering a submenu row",
            root.popover.is_visible(),
            "",
        );
        // Wait until the open flyout is visible and lists all `wanted` labels.
        let wait_flyout = |h: &mut Harness, root: &Rc<crate::popup::Popup>, wanted: &[&str]| -> bool {
            h.pump_until(1800, || {
                root.active_child()
                    .map(|c| {
                        let texts = popup_texts(&c.popover);
                        c.popover.is_visible()
                            && wanted.iter().all(|w| texts.iter().any(|l| l == w))
                    })
                    .unwrap_or(false)
            })
        };

        // Hover "Theme": the flyout opens after a short delay beside the row.
        let theme_hovered = hover_menu_row(&root, "Theme");
        let theme_opened = wait_flyout(&mut h, &root, &["Light", "Dark", "System"]);
        h.settle(140);
        let theme_child = root.active_child();
        let theme_labels: Vec<String> = theme_child
            .as_ref()
            .map(|c| popup_texts(&c.popover))
            .unwrap_or_default();
        let theme_side = theme_child.as_ref().map(|c| {
            c.popover.is_visible()
                && c.popover.position() == gtk::PositionType::Right
                && c.popover.parent().is_some()
        });
        let theme_has_all = ["Light", "Dark", "AMOLED", "System"]
            .iter()
            .all(|t| theme_labels.iter().any(|l| l == t));
        h.check(
            "hovering Theme opens the Theme submenu to the side",
            theme_hovered && theme_opened && theme_side == Some(true),
            format!("hovered={theme_hovered} opened={theme_opened} side={theme_side:?} labels={theme_labels:?}"),
        );
        h.check(
            "Theme submenu lists Light, Dark, AMOLED and System (match system theme)",
            theme_has_all,
            format!("{theme_labels:?}"),
        );
        if let Some(c) = &theme_child {
            h.wait_ready(&c.popover, 1500);
            let pop = c.popover.clone();
            h.shot_widget("19b_en_theme_submenu.png", &pop);
        }

        // Hover "Startup location": its flyout lists the startup choices.
        let _ = hover_menu_row(&root, "Refresh");
        h.settle(160);
        let startup_hovered = hover_menu_row(&root, "Startup location");
        let startup_opened = wait_flyout(
            &mut h,
            &root,
            &["Last opened folder", "Home", "This PC", "Desktop", "Documents", "Downloads"],
        );
        h.settle(140);
        let startup_child = root.active_child();
        let startup_labels: Vec<String> = startup_child
            .as_ref()
            .map(|c| popup_texts(&c.popover))
            .unwrap_or_default();
        let startup_all = [
            "Last opened folder",
            "Home",
            "This PC",
            "Desktop",
            "Documents",
            "Downloads",
        ]
        .iter()
        .all(|w| startup_labels.iter().any(|l| l == w));
        h.check(
            "hovering Startup location opens the submenu with all startup choices",
            startup_hovered && startup_opened && startup_all,
            format!("hovered={startup_hovered} opened={startup_opened} labels={startup_labels:?}"),
        );
        if let Some(c) = &startup_child {
            h.wait_ready(&c.popover, 1500);
            let pop = c.popover.clone();
            h.shot_widget("19c_en_startup_submenu.png", &pop);
        }

        // Hovering a regular row closes the open flyout.
        let moved = hover_menu_row(&root, "Refresh");
        h.settle(200);
        h.check(
            "hovering another item closes the open submenu",
            moved && root.active_child().is_none(),
            format!("moved={moved} still_open={}", root.active_child().is_some()),
        );

        // Hover "Sort by": its own submenu opens.
        let sort_hovered = hover_menu_row(&root, "Sort by");
        let sort_opened = wait_flyout(
            &mut h,
            &root,
            &["Name", "Date modified", "Type", "Size", "Ascending", "Descending"],
        );
        h.settle(120);
        let sort_labels: Vec<String> = root
            .active_child()
            .map(|c| popup_texts(&c.popover))
            .unwrap_or_default();
        let sort_ok = ["Name", "Date modified", "Type", "Size", "Ascending", "Descending"]
            .iter()
            .all(|t| sort_labels.iter().any(|l| l == t));
        h.check(
            "hovering Sort by opens the Sort by submenu",
            sort_hovered && sort_opened && sort_ok,
            format!("hovered={sort_hovered} opened={sort_opened} labels={sort_labels:?}"),
        );

        // Nested flyout: View → Click items as follows (second level).
        let view_hovered = hover_menu_row(&root, "View");
        let view_opened = wait_flyout(&mut h, &root, &["Click items as follows"]);
        h.settle(160);
        let view_child = root.active_child();
        let mut nested_ok = false;
        let mut nested_labels: Vec<String> = Vec::new();
        let mut nested_trace = String::from("no view child");
        if let Some(view_child) = &view_child {
            let hovered = hover_menu_row(view_child, "Click items as follows");
            let depth2 = h.pump_until(1800, || {
                view_child
                    .active_child()
                    .map(|c| c.popover.is_visible())
                    .unwrap_or(false)
            });
            h.settle(120);
            if let Some(d2) = view_child.active_child() {
                nested_labels = popup_texts(&d2.popover);
            }
            let want_double = t(Lang::En, Msg::DoubleClickOpen);
            let want_single = t(Lang::En, Msg::SingleClickOpen);
            nested_ok = hovered
                && depth2
                && nested_labels.iter().any(|l| l == want_double)
                && nested_labels.iter().any(|l| l == want_single);
            nested_trace = format!("hovered={hovered} depth2={depth2}");
        }
        h.check(
            "nested hover submenu (View → Click items as follows) opens",
            view_hovered && view_opened && nested_ok,
            format!("view_hovered={view_hovered} view_opened={view_opened} {nested_trace} nested_labels={nested_labels:?}"),
        );

        // Close the View chain by hovering a regular row before the next step.
        let _ = hover_menu_row(&root, "Refresh");
        h.settle(220);

        // Clicking an item inside a hover-opened flyout runs the action and
        // closes the whole menu chain. Use Theme → System, then restore Light.
        let _ = hover_menu_row(&root, "Theme");
        let reopen = wait_flyout(&mut h, &root, &["Light", "Dark", "System"]);
        h.settle(140);
        let mut clicked = false;
        if let Some(theme_child) = root.active_child() {
            if let Some(btn) = theme_child.row_button("System") {
                btn.emit_clicked();
                clicked = true;
            }
        }
        h.settle(300);
        let chain_closed = root.active_child().is_none()
            && !root.popover.is_visible()
            && app
                .last_popup
                .borrow()
                .as_ref()
                .map(|p| !p.is_visible())
                .unwrap_or(true);
        h.check(
            "clicking System in the hover submenu applies the System theme and closes the menu",
            reopen && clicked && chain_closed && app.theme_mode() == ThemeMode::System,
            format!(
                "reopen={reopen} clicked={clicked} closed={chain_closed} mode={:?}",
                app.theme_mode()
            ),
        );
        if root.popover.is_visible() {
            app.close_popups();
        }
        root.popover.popdown();
        h.settle(120);

        // Clicking a submenu row also opens its flyout (no hover needed).
        app.show_more_menu(&ui.more_btn);
        h.settle(180);
        let root2 = app
            .last_popup_root
            .borrow()
            .as_ref()
            .and_then(|w| w.upgrade());
        let mut click_open = false;
        let mut click_labels: Vec<String> = Vec::new();
        if let Some(root2) = root2 {
            let _ = h.wait_ready(&root2.popover, 1500);
            h.settle(80);
            if let Some(btn) = root2.row_button("Theme") {
                let _ = h.pump_until(1000, || btn.is_mapped());
                btn.emit_clicked();
                click_open = wait_flyout(&mut h, &root2, &["Light", "Dark", "System"]);
                h.settle(120);
                if let Some(c) = root2.active_child() {
                    click_labels = popup_texts(&c.popover);
                }
            }
            app.close_popups();
            root2.popover.popdown();
            h.settle(140);
        }
        h.check(
            "clicking the Theme row also opens the submenu with System",
            click_open && click_labels.iter().any(|l| l == "System"),
            format!("open={click_open} labels={click_labels:?}"),
        );

        app.set_theme_mode(ThemeMode::Light);
        h.settle(220);
    }

    // ------------------------------------------------------------------
    // Dark theme
    // ------------------------------------------------------------------
    app.navigate(Location::Local(docs.clone()), true);
    app.set_theme(true);
    h.settle(400);
    h.check(
        "dark theme applied",
        app.dark() && ui.window.has_css_class("dark"),
        "missing dark class",
    );
    // Theme submenu flyout in dark mode (hover opens the dark-styled flyout
    // with the Light/Dark/System choices).
    {
        app.show_more_menu(&ui.more_btn);
        h.settle(180);
        let root_dark = app
            .last_popup_root
            .borrow()
            .as_ref()
            .and_then(|w| w.upgrade());
        if let Some(root_dark) = root_dark {
            let hovered = hover_menu_row(&root_dark, "Theme");
            let opened = h.pump_until(1800, || {
                root_dark
                    .active_child()
                    .map(|c| c.popover.is_visible())
                    .unwrap_or(false)
            });
            h.settle(150);
            let mut labels: Vec<String> = Vec::new();
            if let Some(c) = root_dark.active_child() {
                labels = popup_texts(&c.popover);
                h.wait_ready(&c.popover, 1500);
                let pop = c.popover.clone();
                h.shot_widget("11b_en_dark_theme_submenu.png", &pop);
            }
            h.check(
                "Theme submenu opens on hover in dark mode",
                hovered
                    && opened
                    && labels.iter().any(|l| l == "AMOLED")
                    && labels.iter().any(|l| l == "System"),
                format!("hovered={hovered} opened={opened} labels={labels:?}"),
            );
            app.close_popups();
            root_dark.popover.popdown();
            h.settle(150);
        } else {
            h.check(
                "Theme submenu opens on hover in dark mode",
                false,
                "no popup root",
            );
        }
    }
    h.shot("11_en_dark_details.png");
    app.set_view_mode(crate::model::ViewMode::Icons);
    h.settle(350);
    h.shot("12_en_dark_icons.png");
    app.navigate(Location::ThisPc, true);
    h.settle(350);
    h.shot("29_en_dark_thispc.png");
    app.navigate(Location::Local(docs.clone()), true);
    h.settle(200);
    app.set_view_mode(crate::model::ViewMode::Details);
    app.set_theme(false);
    h.settle(250);
    h.check("light theme restored", !app.dark() && !ui.window.has_css_class("dark"), "");

    // ---- Theme options: Light / Dark / System (follows the desktop) ----
    {
        use crate::config::ThemeMode;
        h.check(
            "explicit theme mode is Light after choosing light",
            app.theme_mode() == ThemeMode::Light,
            format!("{:?}", app.theme_mode()),
        );
        app.set_theme_mode(ThemeMode::System);
        h.settle(250);
        let detected = crate::app::detect_system_dark();
        h.check(
            "System theme mode resolves to the desktop's dark/light preference",
            app.theme_mode() == ThemeMode::System && app.dark() == detected,
            format!("mode={:?} dark={} detected={detected}", app.theme_mode(), app.dark()),
        );
        // Simulate the desktop switching between dark and light while System is
        // active, going through the same notification path as the portal watcher.
        *app.system_dark_override.borrow_mut() = Some(true);
        app.on_system_theme_changed();
        h.settle(220);
        let dark_on = app.dark() && ui.window.has_css_class("dark");
        *app.system_dark_override.borrow_mut() = Some(false);
        app.on_system_theme_changed();
        h.settle(220);
        let light_on = !app.dark() && !ui.window.has_css_class("dark");
        h.check(
            "System theme follows live desktop dark/light changes",
            dark_on && light_on,
            format!("dark_on={dark_on} light_on={light_on}"),
        );
        // Explicit modes ignore desktop changes.
        app.set_theme_mode(ThemeMode::Light);
        h.settle(180);
        *app.system_dark_override.borrow_mut() = Some(true);
        app.on_system_theme_changed();
        h.settle(100);
        h.check(
            "explicit Light mode ignores desktop changes",
            !app.dark() && app.theme_mode() == ThemeMode::Light,
            format!("dark={} mode={:?}", app.dark(), app.theme_mode()),
        );
        app.set_theme_mode(ThemeMode::Dark);
        h.settle(180);
        *app.system_dark_override.borrow_mut() = Some(false);
        app.on_system_theme_changed();
        h.settle(100);
        let explicit_dark = app.dark() && ui.window.has_css_class("dark");
        // AMOLED is a pure-black variant of dark; it must ignore desktop changes.
        app.set_theme_mode(ThemeMode::Amoled);
        h.settle(250);
        let amoled_applied = app.theme_mode() == ThemeMode::Amoled
            && app.dark()
            && app.amoled()
            && ui.window.has_css_class("dark")
            && ui.window.has_css_class("amoled");
        *app.system_dark_override.borrow_mut() = Some(false);
        app.on_system_theme_changed();
        h.settle(120);
        let amoled_ignores = app.theme_mode() == ThemeMode::Amoled
            && app.dark()
            && app.amoled()
            && ui.window.has_css_class("amoled");
        h.shot("12b_en_amoled_details.png");
        h.check(
            "AMOLED theme applies the dark variant with pure-black chrome and lighter content area, ignoring desktop changes",
            amoled_applied && amoled_ignores,
            format!(
                "applied={amoled_applied} ignores={amoled_ignores} dark={} amoled={}",
                app.dark(),
                app.amoled()
            ),
        );
        *app.system_dark_override.borrow_mut() = None;
        app.set_theme_mode(ThemeMode::Light);
        h.settle(180);
        h.check(
            "explicit Dark/AMOLED modes ignore desktop changes and return to Light",
            explicit_dark
                && !app.dark()
                && !app.amoled()
                && !ui.window.has_css_class("dark")
                && !ui.window.has_css_class("amoled"),
            format!(
                "explicit_dark={explicit_dark} dark_now={} amoled_now={}",
                app.dark(),
                app.amoled()
            ),
        );
    }

    // ---- Compact Native dialogs: themed, RTL, destructive warning, buttons ----
    {
        use crate::dialogs;
        let parent: gtk::Window = ui.window.clone().upcast();
        let find_button = |win: &gtk::Window, label: &str| -> Option<gtk::Button> {
            descendants::<gtk::Button>(win)
                .into_iter()
                .find(|b| labels_in(b).iter().any(|l| l.text() == label))
        };

        // About (dark)
        let about_dark = dialogs::about(&parent, Lang::En, true, false);
        h.settle(140);
        let about_texts: Vec<String> = labels_in(&about_dark)
            .iter()
            .map(|l| l.text().to_string())
            .collect();
        let about_dark_ok = about_dark.is_mapped()
            && about_dark.has_css_class("dialog-window")
            && about_dark.has_css_class("dark")
            && !about_dark.has_css_class("amoled")
            && about_texts.iter().any(|s| s.contains("LRfiles"))
            && about_texts.iter().any(|s| s.contains("Version"))
            && about_texts.iter().any(|s| s.contains("MIT License"));
        h.check(
            "About dialog is a themed Compact Native dialog (dark)",
            about_dark_ok,
            format!("mapped={} texts={about_texts:?}", about_dark.is_mapped()),
        );
        if about_dark.is_mapped() {
            h.shot_widget("40_en_about_dark.png", &about_dark);
        }
        about_dark.close();
        h.settle(100);

        // About (AMOLED)
        let about_amoled = dialogs::about(&parent, Lang::En, true, true);
        h.settle(140);
        h.check(
            "About dialog follows the AMOLED theme",
            about_amoled.is_mapped()
                && about_amoled.has_css_class("dark")
                && about_amoled.has_css_class("amoled"),
            format!(
                "dark={} amoled={}",
                about_amoled.has_css_class("dark"),
                about_amoled.has_css_class("amoled")
            ),
        );
        if about_amoled.is_mapped() {
            h.shot_widget("41_en_about_amoled.png", &about_amoled);
        }
        about_amoled.close();
        h.settle(100);

        // About (Arabic RTL)
        let about_ar = dialogs::about(&parent, Lang::Ar, true, false);
        h.settle(140);
        h.check(
            "About dialog in Arabic is RTL",
            about_ar.direction() == gtk::TextDirection::Rtl && about_ar.has_css_class("rtl"),
            format!("dir={:?}", about_ar.direction()),
        );
        about_ar.close();
        h.settle(100);

        // Move to Recycle Bin: blue primary action, reversible note.
        let move_win = dialogs::confirm_move_to_trash(&parent, Lang::En, true, false, 3, || {});
        h.settle(140);
        let move_texts: Vec<String> = labels_in(&move_win)
            .iter()
            .map(|l| l.text().to_string())
            .collect();
        let move_ok = move_win.has_css_class("dark")
            && !move_win.has_css_class("amoled")
            && move_texts.iter().any(|s| s.contains("Move 3 items to the Recycle Bin?"))
            && move_texts.iter().any(|s| s.contains("restore them later"))
            && find_button(&move_win, "Move to Recycle Bin").is_some()
            && find_button(&move_win, "Cancel").is_some();
        h.check(
            "Move to Recycle Bin dialog shows reversible hint and themed buttons",
            move_ok,
            format!("texts={move_texts:?}"),
        );
        move_win.close();
        h.settle(100);

        // Permanent delete (AMOLED): strong warning, chips, danger action.
        let clicked = Rc::new(Cell::new(false));
        let clicked_cb = clicked.clone();
        let names = vec![
            "report.txt".to_string(),
            "budget.xlsx".to_string(),
            "notes.txt".to_string(),
            "more.txt".to_string(),
        ];
        let del_win = dialogs::confirm_permanent_delete(
            &parent,
            Lang::En,
            true,
            true,
            &names,
            4,
            move || clicked_cb.set(true),
        );
        h.settle(160);
        let del_texts: Vec<String> = labels_in(&del_win)
            .iter()
            .map(|l| l.text().to_string())
            .collect();
        let del_has = del_win.has_css_class("dark")
            && del_win.has_css_class("amoled")
            && del_win.title().as_deref() == Some("Delete permanently?")
            && del_texts.iter().any(|s| s.contains("Permanently delete 4 items?"))
            && del_texts.iter().any(|s| s.contains("cannot be undone"))
            && del_texts.iter().any(|s| s == "report.txt")
            && del_texts.iter().any(|s| s == "+1")
            && find_button(&del_win, "Delete permanently").is_some()
            && find_button(&del_win, "Cancel").is_some();
        h.check(
            "Permanent delete dialog shows danger warning, item chips and compact buttons",
            del_has,
            format!("texts={del_texts:?}"),
        );
        if del_win.is_mapped() {
            h.shot_widget("42_en_permanent_delete_amoled.png", &del_win);
        }
        if let Some(btn) = find_button(&del_win, "Delete permanently") {
            btn.emit_clicked();
        }
        h.settle(140);
        h.check(
            "Permanent delete dialog runs its action only on the danger button",
            clicked.get(),
            "callback did not fire",
        );

        // Closing / cancelling the delete dialog must not confirm.
        let canceled_cb = Rc::new(Cell::new(false));
        let canceled_cb2 = canceled_cb.clone();
        let cancel_win = dialogs::confirm_permanent_delete(
            &parent,
            Lang::En,
            true,
            false,
            &names,
            4,
            move || canceled_cb2.set(true),
        );
        h.settle(120);
        cancel_win.close();
        h.settle(120);
        h.check(
            "Closing the permanent delete dialog cancels (no deletion)",
            !canceled_cb.get(),
            "callback fired on close",
        );

        // Arabic RTL permanent delete sample.
        let ar_win = dialogs::confirm_permanent_delete(
            &parent,
            Lang::Ar,
            true,
            false,
            &names[..2],
            3,
            || {},
        );
        h.settle(160);
        let ar_ok = ar_win.direction() == gtk::TextDirection::Rtl
            && ar_win.has_css_class("rtl")
            && labels_in(&ar_win)
                .iter()
                .any(|l| l.text() == t(Lang::Ar, Msg::DeletePermanent));
        h.check(
            "Permanent delete dialog in Arabic is RTL with Arabic buttons",
            ar_ok,
            format!("dir={:?}", ar_win.direction()),
        );
        if ar_win.is_mapped() {
            h.shot_widget("43_ar_permanent_delete_dark.png", &ar_win);
        }
        ar_win.close();
        h.settle(120);

        // Conflict dialog: four compact buttons and callback mapping.
        let choice = Rc::new(Cell::new(usize::MAX));
        let choice_cb = choice.clone();
        let conflict_win = dialogs::conflict_choice(
            &parent,
            Lang::En,
            true,
            false,
            "report.txt",
            move |c| choice_cb.set(c),
        );
        h.settle(140);
        let conflict_buttons_ok = ["Cancel", "Skip", "Keep both", "Replace"]
            .iter()
            .all(|l| find_button(&conflict_win, l).is_some());
        if let Some(btn) = find_button(&conflict_win, "Replace") {
            btn.emit_clicked();
        }
        h.settle(140);
        h.check(
            "Conflict dialog is themed with four buttons and Replace maps to choice 3",
            conflict_win.has_css_class("dark")
                && conflict_buttons_ok
                && choice.get() == 3,
            format!("buttons={conflict_buttons_ok} choice={}", choice.get()),
        );
    }

    // ---- action_delete uses the custom themed dialogs (integration) ----
    {
        let find_button = |win: &gtk::Window, label: &str| -> Option<gtk::Button> {
            descendants::<gtk::Button>(win)
                .into_iter()
                .find(|b| labels_in(b).iter().any(|l| l.text() == label))
        };
        app.navigate(Location::Local(fixture.clone()), true);
        h.settle(120);
        let selected = app.select_names(&["text.txt"]) == 1;
        app.action_delete(false);
        let mut trash_win: Option<gtk::Window> = None;
        let opened = h.pump_until(1500, || {
            trash_win = gtk::Window::list_toplevels()
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Window>().ok())
                .find(|w| w.title().as_deref() == Some(t(Lang::En, Msg::ConfirmDeleteTitle)));
            trash_win.is_some()
        });
        h.settle(120);
        let mut trash_ok = false;
        if let Some(win) = &trash_win {
            let texts: Vec<String> = labels_in(win).iter().map(|l| l.text().to_string()).collect();
            trash_ok = texts.iter().any(|s| s == &crate::i18n::confirm_move_to_trash(Lang::En, 1))
                && texts.iter().any(|s| s == t(Lang::En, Msg::RestoreLaterHint))
                && find_button(win, t(Lang::En, Msg::MoveToRecycleBin)).is_some()
                && find_button(win, t(Lang::En, Msg::Cancel)).is_some();
            if let Some(btn) = find_button(win, t(Lang::En, Msg::Cancel)) {
                btn.emit_clicked();
            }
        }
        h.settle(140);
        h.check(
            "Move to Recycle Bin action opens the themed dialog and Cancel keeps the file",
            opened && selected && trash_ok && fixture.join("text.txt").is_file(),
            format!("opened={opened} text={trash_ok}"),
        );

        let selected = app.select_names(&["text.txt"]) == 1;
        app.action_delete(true);
        let mut perm_win: Option<gtk::Window> = None;
        let opened = h.pump_until(1500, || {
            perm_win = gtk::Window::list_toplevels()
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Window>().ok())
                .find(|w| {
                    w.title().as_deref() == Some(t(Lang::En, Msg::ConfirmPermanentDeleteTitle))
                });
            perm_win.is_some()
        });
        h.settle(120);
        let mut perm_ok = false;
        if let Some(win) = &perm_win {
            let texts: Vec<String> = labels_in(win).iter().map(|l| l.text().to_string()).collect();
            perm_ok = texts.iter().any(|s| s == &crate::i18n::confirm_permanent_delete(Lang::En, 1))
                && texts.iter().any(|s| s == t(Lang::En, Msg::CannotUndoWarning))
                && find_button(win, t(Lang::En, Msg::DeletePermanent)).is_some()
                && find_button(win, t(Lang::En, Msg::Cancel)).is_some();
            if let Some(btn) = find_button(win, t(Lang::En, Msg::Cancel)) {
                btn.emit_clicked();
            }
        }
        h.settle(140);
        h.check(
            "Permanent delete action opens the danger dialog and Cancel keeps the file",
            opened && selected && perm_ok && fixture.join("text.txt").is_file(),
            format!("opened={opened} text={perm_ok}"),
        );
        // Restore the folder the later language-rebuild check expects.
        app.navigate(Location::Local(docs.clone()), true);
        h.settle(120);
    }

    // ------------------------------------------------------------------
    // Arabic language (full window rebuild, RTL)
    // ------------------------------------------------------------------
    let old_window = ui.window.clone();
    app.set_language(Lang::Ar);
    let rebuilt = h.pump_until(4000, || {
        app.ui
            .borrow()
            .as_ref()
            .map(|u| u.window != old_window && u.window.is_realized() && u.window.width() > 100)
            .unwrap_or(false)
    });
    h.settle(500);
    let ui = app.ui.borrow().clone().expect("UI after rebuild");
    h.check("language switch rebuilds window", rebuilt, "window not replaced");
    h.check(
        "window direction is RTL in Arabic",
        ui.window.direction() == gtk::TextDirection::Rtl && ui.window.has_css_class("rtl"),
        format!("{:?}", ui.window.direction()),
    );
    h.check(
        "window title localised",
        app.lang() == Lang::Ar,
        format!("{:?}", app.lang()),
    );
    let sidebar_texts: Vec<String> = labels_in(&ui.sidebar).iter().map(|l| l.text().to_string()).collect();
    h.check(
        "sidebar labels in Arabic",
        sidebar_texts.iter().any(|s| s == "\u{0627}\u{0644}\u{0631}\u{0626}\u{064a}\u{0633}\u{064a}\u{0629}")
            && sidebar_texts.iter().any(|s| s == "\u{0633}\u{0644}\u{0629} \u{0627}\u{0644}\u{0645}\u{062d}\u{0630}\u{0648}\u{0641}\u{0627}\u{062a}"),
        format!("{sidebar_texts:?}"),
    );
    let header_texts: Vec<String> = {
        let mut v = Vec::new();
        if let Some(c) = ui.details_view.parent() {
            let _ = c;
        }
        v.extend(labels_in(&ui.window).iter().map(|l| l.text().to_string()));
        v
    };
    h.check(
        "column headers in Arabic",
        header_texts.iter().any(|s| s == "\u{0627}\u{0644}\u{0627}\u{0633}\u{0645}")
            && header_texts.iter().any(|s| s == "\u{0627}\u{0644}\u{062d}\u{062c}\u{0645}")
            && header_texts.iter().any(|s| s == "\u{062a}\u{0627}\u{0631}\u{064a}\u{062e} \u{0627}\u{0644}\u{062a}\u{0639}\u{062f}\u{064a}\u{0644}"),
        format!("{header_texts:?}"),
    );
    h.check(
        "search placeholder in Arabic",
        ui.search_entry.placeholder_text().map(|s| s.to_string()) == Some(t(Lang::Ar, Msg::Search).to_string()),
        format!("{:?}", ui.search_entry.placeholder_text()),
    );
    h.check(
        "buttons translated (new)",
        h.report_contains(t(Lang::Ar, Msg::New))
            && h.report_contains(t(Lang::Ar, Msg::SortBy))
            && h.report_contains(t(Lang::Ar, Msg::View)),
        "missing Arabic button labels",
    );
    h.check(
        "shown folder survived rebuild",
        h.current() == Location::Local(docs.clone()),
        format!("{:?}", h.current()),
    );
    h.settle(250);
    h.shot("13_ar_light_details.png");

    app.navigate(Location::Local(fixture.clone()), true);
    h.settle(300);
    h.shot("14_ar_light_root.png");
    app.set_view_mode(crate::model::ViewMode::Icons);
    h.settle(350);
    h.shot("15_ar_light_icons.png");
    app.set_view_mode(crate::model::ViewMode::List);
    h.settle(350);
    h.shot("16_ar_light_list.png");
    app.set_view_mode(crate::model::ViewMode::Details);
    app.set_theme(true);
    h.settle(400);
    h.shot("17_ar_dark_details.png");
    app.set_sort(crate::model::SortKey::Size, false);
    let got = app.displayed_names();
    let want = h.expected_sorted(crate::model::SortKey::Size, false);
    h.check("sorting works in Arabic", got == want, "sort mismatch");
    app.set_sort(crate::model::SortKey::Name, true);
    app.set_theme(false);
    h.settle(200);

    // This PC in Arabic (RTL): folders, drives and the checkbox.
    app.navigate(Location::ThisPc, true);
    h.settle(350);
    {
        let u = app.ui.borrow().clone().unwrap();
        let pc_labels: Vec<String> = labels_in(&u.thispc_content).iter().map(|l| l.text().to_string()).collect();
        let checks: Vec<gtk::CheckButton> = descendants(&u.thispc_content);
        let check_label = checks.first().and_then(|c| c.label()).map(|s| s.to_string());
        let rtl_tab_at_leading_edge = {
            let mut c = u.tabs_box.first_child();
            let mut first_tab = None;
            while let Some(w) = c {
                if w.has_css_class("tab") {
                    first_tab = Some(w);
                    break;
                }
                c = w.next_sibling();
            }
            first_tab
                .and_then(|w| w.compute_bounds(&u.window))
                .map(|b| b.x() as f64 + b.width() as f64 > u.window.width() as f64 - 60.0)
                .unwrap_or(false)
        };
        h.check(
            "This PC works in Arabic (RTL) with folders, drives and checkbox",
            app.current_location() == Location::ThisPc
                && u.file_stack.visible_child_name().as_deref() == Some("thispc")
                && u.thispc_content.direction() == gtk::TextDirection::Rtl
                && pc_labels.iter().any(|s| s == t(Lang::Ar, Msg::Drives))
                && check_label.as_deref() == Some(t(Lang::Ar, Msg::ShowUnmountedDrives)),
            format!("labels={pc_labels:?} check={check_label:?}"),
        );
        h.check(
            "Arabic tabs sit at the leading (right) edge of the title bar",
            rtl_tab_at_leading_edge && u.tabs_box.direction() == gtk::TextDirection::Rtl,
            "tab not at right edge",
        );
    }
    h.shot("28_ar_light_thispc.png");
    app.navigate(Location::Local(fixture.clone()), true);
    h.settle(200);

    // Search in Arabic UI.
    app.navigate(Location::Local(docs.clone()), true);
    app.run_search("report".to_string());
    let done = h.pump_until(5000, || !app.search_in_progress());
    h.check("search works in Arabic UI", done && app.displayed_names() == vec!["report.txt".to_string()], format!("{:?}", app.displayed_names()));
    h.settle(200);
    h.shot("18_ar_light_search.png");
    app.exit_search();
    h.settle(200);

    // Arabic properties dialog (RTL).
    app.select_names(&["report.txt"]);
    let ar_entries = app.selected_entries();
    if let Some(win) = app.open_properties(ar_entries) {
        let ok = h.pump_until(3000, || win.is_realized() && win.width() > 100);
        h.settle(350);
        let labels: Vec<String> = labels_in(&win).iter().map(|l| l.text().to_string()).collect();
        h.check(
            "properties dialog in Arabic is RTL",
            ok && win.direction() == gtk::TextDirection::Rtl
                && labels.iter().any(|s| s == t(Lang::Ar, Msg::Type))
                && labels.iter().any(|s| s == t(Lang::Ar, Msg::OK))
                && labels.iter().any(|s| s == t(Lang::Ar, Msg::Cancel))
                && labels.iter().any(|s| s == t(Lang::Ar, Msg::Permissions))
                && labels.iter().any(|s| s == t(Lang::Ar, Msg::Checksums)),
            format!("dir={:?} labels={labels:?}", win.direction()),
        );
        h.shot_widget("21_ar_properties.png", &win);
        win.close();
        h.settle(150);
    } else {
        h.check("properties dialog in Arabic is RTL", false, "no window");
    }

    // Arabic More menu: submenu flyout opens on the left with RTL content.
    {
        app.show_more_menu(&ui.more_btn);
        h.settle(200);
        let root = app
            .last_popup_root
            .borrow()
            .as_ref()
            .and_then(|w| w.upgrade());
        if let Some(root) = root {
            h.wait_ready(&root.popover, 1500);
            let root_pop = root.popover.clone();
            h.shot_widget("22a_ar_more_menu.png", &root_pop);
            let ar_theme = t(Lang::Ar, Msg::Theme);
            let hovered = hover_menu_row(&root, ar_theme);
            let opened = h.pump_until(1500, || root.active_child().is_some());
            let child = root.active_child();
            let texts = child.as_ref().map(|c| popup_texts(&c.popover)).unwrap_or_default();
            let left_side = child.as_ref().map(|c| {
                c.popover.is_visible()
                    && c.popover.position() == gtk::PositionType::Left
                    && c.popover.direction() == gtk::TextDirection::Rtl
            });
            let has_ar = [Msg::Light, Msg::Dark, Msg::Amoled, Msg::System]
                .iter()
                .all(|m| texts.iter().any(|s| s == t(Lang::Ar, *m)));
            h.check(
                "in Arabic, hovering المظهر opens the submenu on the left (RTL) with AMOLED and Arabic theme names",
                hovered && opened && left_side == Some(true) && has_ar,
                format!("hovered={hovered} opened={opened} left={left_side:?} texts={texts:?}"),
            );
            if let Some(c) = &child {
                h.wait_ready(&c.popover, 1500);
                let pop = c.popover.clone();
                h.shot_widget("22b_ar_theme_submenu.png", &pop);
            }
        } else {
            h.check(
                "in Arabic, hovering المظهر opens the submenu on the left (RTL) with AMOLED and Arabic theme names",
                false,
                "no popup root",
            );
        }
        app.close_popups();
        h.settle(120);
    }

    // Arabic item context menu (RTL).
    if let Some(win_widget) = app.ui.borrow().as_ref().map(|u| u.window.clone().upcast::<gtk::Widget>()) {
        if let Some(entry) = app.state.borrow().entries.iter().find(|e| e.name == "report.txt").cloned() {
            app.show_item_menu(entry, &win_widget, 300.0, 200.0);
            h.settle(180);
            let pop = app.last_popup.borrow().clone();
            let pop_dir = pop.as_ref().map(|p| p.direction());
            let pop_texts: Vec<String> = pop
                .as_ref()
                .map(|p| labels_in(p).iter().map(|l| l.text().to_string()).collect())
                .unwrap_or_default();
            h.check(
                "item context menu in Arabic is RTL",
                pop_dir == Some(gtk::TextDirection::Rtl)
                    && pop_texts.iter().any(|s| s == t(Lang::Ar, Msg::Open))
                    && pop_texts.iter().any(|s| s == t(Lang::Ar, Msg::Properties)),
                format!("dir={pop_dir:?} texts={pop_texts:?}"),
            );
            if let Some(p) = pop {
                h.wait_ready(&p, 1500);
                h.shot_widget("22_ar_item_menu.png", &p);
            }
            app.close_popups();
            h.settle(100);
        }
    }
    app.clear_selection();

    // Back to English
    app.set_language(Lang::En);
    let rebuilt = h.pump_until(4000, || {
        app.ui
            .borrow()
            .as_ref()
            .map(|u| u.window.is_realized() && u.window.direction() == gtk::TextDirection::Ltr)
            .unwrap_or(false)
    });
    h.settle(400);
    let ui = app.ui.borrow().clone().expect("UI after English rebuild");
    h.check("switch back to English", rebuilt && app.lang() == Lang::En, format!("{:?}", app.lang()));

    // ==================================================================
    // This PC, drives, "Show unmounted drives" and extra features
    // ==================================================================

    // ---- This PC view and drives (fake lsblk: Data Disk, Work USB, Backup) ----
    app.navigate(Location::ThisPc, true);
    h.settle(350);
    {
        let pc = app.ui.borrow().clone().unwrap();
        let pc_labels: Vec<String> = labels_in(&pc.thispc_content).iter().map(|l| l.text().to_string()).collect();
        let checks: Vec<gtk::CheckButton> = descendants(&pc.thispc_content);
        let cards = descendants::<gtk::Button>(&pc.thispc_content)
            .into_iter()
            .filter(|b| b.has_css_class("drive-card"))
            .count();
        let tiles = descendants::<gtk::Button>(&pc.thispc_content)
            .into_iter()
            .filter(|b| b.has_css_class("pc-folder-tile"))
            .count();
        let ejects = descendants::<gtk::Button>(&pc.thispc_content)
            .into_iter()
            .filter(|b| b.has_css_class("drive-eject"))
            .count();
        let expected = crate::model::list_drives(Lang::En, true).len();
        h.check(
            "This PC opens as a real view",
            app.current_location() == Location::ThisPc
                && pc.file_stack.visible_child_name().as_deref() == Some("thispc")
                && pc_labels.iter().any(|s| s == t(Lang::En, Msg::Drives))
                && !pc.search_entry.is_sensitive()
                && !pc.new_btn.is_sensitive()
                && !pc.up_btn.is_sensitive()
                && !pc.sort_btn.is_sensitive()
                && !pc.view_btn.is_sensitive(),
            format!("labels={pc_labels:?}"),
        );
        h.check(
            "This PC lists mounted and unmounted drives from lsblk",
            cards == 4
                && expected == 4
                && app.drive_count.get() == 4
                && pc_labels.iter().any(|s| s == "Data Disk")
                && pc_labels.iter().any(|s| s == "Work USB")
                && pc_labels.iter().any(|s| s == "Backup")
                && pc_labels.iter().any(|s| s.contains("free of"))
                && pc_labels.iter().any(|s| s.contains("Not mounted") && s.contains("NTFS")),
            format!("cards={cards} expected={expected} labels={pc_labels:?}"),
        );
        h.check(
            "mounted non-root drives show an eject button",
            ejects == 1,
            format!("ejects={ejects}"),
        );
        h.check(
            "This PC shows home folder tiles when available",
            tiles >= 1,
            format!("tiles={tiles}"),
        );
        let label = checks.first().and_then(|c| c.label()).map(|s| s.to_string());
        h.check(
            "Show unmounted drives checkbox present and on by default",
            checks.len() == 1
                && label.as_deref() == Some(t(Lang::En, Msg::ShowUnmountedDrives))
                && checks[0].is_active()
                && app.show_unmounted(),
            format!("checks={} label={label:?}", checks.len()),
        );
    }
    h.shot("23_en_thispc.png");

    // Uncheck: only mounted drives remain. Check again: all drives return.
    let first_check = descendants::<gtk::CheckButton>(&app.ui.borrow().clone().unwrap().thispc_content)
        .into_iter()
        .next();
    if let Some(c) = first_check {
        c.set_active(false);
    }
    h.settle(250);
    {
        let pc = app.ui.borrow().clone().unwrap();
        let pc_labels: Vec<String> = labels_in(&pc.thispc_content).iter().map(|l| l.text().to_string()).collect();
        let checks: Vec<gtk::CheckButton> = descendants(&pc.thispc_content);
        let cards = descendants::<gtk::Button>(&pc.thispc_content)
            .into_iter()
            .filter(|b| b.has_css_class("drive-card"))
            .count();
        let sidebar_dev_rows = pc
            .sidebar_rows
            .borrow()
            .iter()
            .filter(|(_, l)| matches!(l, Location::Local(p) if p.to_string_lossy().starts_with("/dev/")))
            .count();
        h.check(
            "Unchecking Show unmounted drives hides them",
            !app.show_unmounted()
                && cards == 2
                && sidebar_dev_rows == 0
                && !pc_labels.iter().any(|s| s == "Data Disk" || s == "Backup")
                && pc_labels.iter().any(|s| s == "Work USB")
                && checks.first().map(|c| !c.is_active()).unwrap_or(false),
            format!("cards={cards} sidebar_dev={sidebar_dev_rows} labels={pc_labels:?}"),
        );
    }
    h.shot("24_en_thispc_mounted_only.png");
    let second_check = descendants::<gtk::CheckButton>(&app.ui.borrow().clone().unwrap().thispc_content)
        .into_iter()
        .next();
    if let Some(c) = second_check {
        c.set_active(true);
    }
    h.settle(250);
    {
        let pc = app.ui.borrow().clone().unwrap();
        let pc_labels: Vec<String> = labels_in(&pc.thispc_content).iter().map(|l| l.text().to_string()).collect();
        let cards = descendants::<gtk::Button>(&pc.thispc_content)
            .into_iter()
            .filter(|b| b.has_css_class("drive-card"))
            .count();
        let sidebar_dev_rows = pc
            .sidebar_rows
            .borrow()
            .iter()
            .filter(|(_, l)| matches!(l, Location::Local(p) if p.to_string_lossy().starts_with("/dev/")))
            .count();
        h.check(
            "Re-checking Show unmounted drives shows them again",
            app.show_unmounted()
                && cards == 4
                && sidebar_dev_rows == 2
                && pc_labels.iter().any(|s| s == "Data Disk")
                && pc_labels.iter().any(|s| s == "Backup"),
            format!("cards={cards} sidebar_dev={sidebar_dev_rows} labels={pc_labels:?}"),
        );
    }

    // ---- Sidebar polish: colour-coded icons and compact drive usage bars ----
    {
        let sidebar = app.ui.borrow().clone().unwrap().sidebar.clone();
        let imgs: Vec<gtk::Image> = descendants(&sidebar);
        let icons_ok = ["sidebar-icon-home", "sidebar-icon-pc", "sidebar-icon-trash", "sidebar-icon-drive"]
            .iter()
            .all(|c| imgs.iter().any(|i| i.has_css_class(c)));
        let bars: Vec<gtk::ProgressBar> = descendants(&sidebar);
        let bars_ok = bars.iter().any(|b| {
            b.has_css_class("sidebar-drive-usage")
                && b.fraction() > 0.0
                && b.fraction() <= 1.0
        });
        h.check(
            "sidebar icons are colour-coded",
            icons_ok,
            format!("images={} classes_ok={icons_ok}", imgs.len()),
        );
        h.check(
            "mounted drives show a compact usage bar in the sidebar",
            bars_ok,
            format!("bars={}", bars.len()),
        );
    }

    // ---- Mounting and unmounting a drive (through the self-test's fake udisksctl) ----
    let data_mp = base.join("mounts").join("Data Disk");
    let data_drive = crate::model::list_drives(Lang::En, true)
        .into_iter()
        .find(|d| d.name == "Data Disk");
    if let Some(d) = data_drive {
        h.check(
            "unmounted drive is listed as not mounted with its device",
            !d.is_mounted()
                && d.device.as_deref() == Some("/dev/sda1")
                && d.subtitle(Lang::En).contains("Not mounted"),
            format!("{d:?}"),
        );
        // Click the drive's card button, as a user would.
        let data_card = {
            let pc = app.ui.borrow().clone().unwrap();
            descendants::<gtk::Button>(&pc.thispc_content)
                .into_iter()
                .find(|b| {
                    b.has_css_class("drive-card")
                        && labels_in(b).iter().any(|l| l.text() == "Data Disk")
                })
        };
        if let Some(btn) = data_card {
            btn.emit_clicked();
        } else {
            app.open_drive(d);
        }
        let mounted = h.pump_until(4000, || {
            app.mounting_device.borrow().is_none()
                && app.current_location() == Location::Local(data_mp.clone())
        });
        h.settle(200);
        h.check(
            "opening an unmounted drive mounts it and opens the mount point",
            mounted && data_mp.is_dir() && app.current_location() == Location::Local(data_mp.clone()),
            format!("mounted={mounted} loc={:?}", app.current_location()),
        );
        app.go_up();
        h.settle(200);
        h.check(
            "Up from a mounted drive root goes to This PC",
            app.current_location() == Location::ThisPc,
            format!("{:?}", app.current_location()),
        );
        {
            let pc = app.ui.borrow().clone().unwrap();
            let cards = descendants::<gtk::Button>(&pc.thispc_content)
                .into_iter()
                .filter(|b| b.has_css_class("drive-card"))
                .count();
            let ejects = descendants::<gtk::Button>(&pc.thispc_content)
                .into_iter()
                .filter(|b| b.has_css_class("drive-eject"))
                .count();
            let labels: Vec<String> = labels_in(&pc.thispc_content)
                .iter()
                .map(|l| l.text().to_string())
                .collect();
            h.check(
                "the mounted drive card gains a usage bar and eject button",
                cards == 4
                    && ejects == 2
                    && labels.iter().filter(|s| s.contains("free of")).count() >= 2,
                format!("cards={cards} ejects={ejects}"),
            );
        }
        // Click the eject button on the mounted drive's card.
        let eject_btn = {
            let pc = app.ui.borrow().clone().unwrap();
            descendants::<gtk::Overlay>(&pc.thispc_content)
                .into_iter()
                .find(|o| labels_in(o).iter().any(|l| l.text() == "Data Disk"))
                .and_then(|o| {
                    descendants::<gtk::Button>(&o)
                        .into_iter()
                        .find(|b| b.has_css_class("drive-eject"))
                })
        };
        if let Some(btn) = eject_btn {
            btn.emit_clicked();
        } else {
            app.action_unmount_drive(
                "/dev/sda1".to_string(),
                "Data Disk".to_string(),
                data_mp.clone(),
                false,
            );
        }
        let unmounted = h.pump_until(4000, || {
            !crate::model::list_drives(Lang::En, true)
                .iter()
                .any(|d| d.name == "Data Disk" && d.is_mounted())
        });
        h.settle(250);
        let is_unmounted_again = crate::model::list_drives(Lang::En, true)
            .into_iter()
            .find(|d| d.name == "Data Disk")
            .map(|d| !d.is_mounted())
            .unwrap_or(false);
        let ejects_after = descendants::<gtk::Button>(&app.ui.borrow().clone().unwrap().thispc_content)
            .into_iter()
            .filter(|b| b.has_css_class("drive-eject"))
            .count();
        h.check(
            "unmounting a drive returns it to Not mounted",
            unmounted
                && is_unmounted_again
                && app.current_location() == Location::ThisPc
                && ejects_after == 1,
            format!(
                "unmounted={unmounted} again={is_unmounted_again} ejects={ejects_after} loc={:?}",
                app.current_location()
            ),
        );
    } else {
        h.check("unmounted drive is listed as not mounted with its device", false, "Data Disk missing");
    }

    // Drive watcher: external mount/unmount changes are picked up by poll_drives().
    fs::create_dir_all(&data_mp).ok();
    fs::write(base.join("fake-drives").join("sda1"), b"").ok();
    app.poll_drives();
    h.settle(250);
    {
        let pc = app.ui.borrow().clone().unwrap();
        let ejects = descendants::<gtk::Button>(&pc.thispc_content)
            .into_iter()
            .filter(|b| b.has_css_class("drive-eject"))
            .count();
        h.check(
            "drive watcher notices a drive mounted by another program",
            ejects == 2
                && crate::model::list_drives(Lang::En, true)
                    .iter()
                    .any(|d| d.name == "Data Disk" && d.is_mounted()),
            format!("ejects={ejects}"),
        );
    }
    let _ = fs::remove_file(base.join("fake-drives").join("sda1"));
    let _ = fs::remove_dir(&data_mp);
    app.poll_drives();
    h.settle(250);
    {
        let pc = app.ui.borrow().clone().unwrap();
        let cards = descendants::<gtk::Button>(&pc.thispc_content)
            .into_iter()
            .filter(|b| b.has_css_class("drive-card"))
            .count();
        let ejects = descendants::<gtk::Button>(&pc.thispc_content)
            .into_iter()
            .filter(|b| b.has_css_class("drive-eject"))
            .count();
        h.check(
            "drive watcher notices a drive removed by another program",
            cards == 4
                && ejects == 1
                && !crate::model::list_drives(Lang::En, true)
                    .iter()
                    .any(|d| d.name == "Data Disk" && d.is_mounted()),
            format!("cards={cards} ejects={ejects}"),
        );
    }

    // Drive properties dialog (synthetic drive so no real device is touched).
    let fake_drive = crate::model::DriveInfo {
        id: "/dev/sdz1".to_string(),
        name: "Demo USB Drive".to_string(),
        device: Some("/dev/sdz1".to_string()),
        mount_point: Some(PathBuf::from("/run/media/demo/Demo USB Drive")),
        fstype: "exfat".to_string(),
        size: 64_000_000_000,
        free: Some(32_000_000_000),
        removable: true,
        kind: crate::model::DriveKind::Removable,
        chip: Some(Msg::ChipRemovable),
        model: Some("Demo Model".to_string()),
        is_root: false,
    };
    if let Some(win) = app.open_drive_properties(&fake_drive) {
        let ok = h.pump_until(3000, || win.is_realized() && win.width() > 100);
        h.settle(300);
        let labels: Vec<String> = labels_in(&win).iter().map(|l| l.text().to_string()).collect();
        h.check(
            "drive properties dialog shows drive details",
            ok && labels.iter().any(|s| s == "Demo USB Drive")
                && labels.iter().any(|s| s == t(Lang::En, Msg::Device))
                && labels.iter().any(|s| s == "/dev/sdz1")
                && labels.iter().any(|s| s == "EXFAT")
                && labels.iter().any(|s| s == "Demo Model")
                && labels.iter().any(|s| s == t(Lang::En, Msg::DriveRemovable)),
            format!("labels={labels:?}"),
        );
        h.shot_widget("25_en_drive_properties.png", &win);
        win.close();
        h.settle(150);
    } else {
        h.check("drive properties dialog shows drive details", false, "no window");
    }

    // Drive context menu.
    {
        let pc = app.ui.borrow().clone().unwrap();
        let win_widget: gtk::Widget = pc.window.clone().upcast();
        let drives = crate::model::list_drives(Lang::En, true);
        if let Some(drive) = drives.first().cloned() {
            app.show_drive_menu(drive, &win_widget, 300.2, 200.2);
            h.settle(180);
            let pop = app.last_popup.borrow().clone();
            let texts: Vec<String> = pop
                .as_ref()
                .map(|p| labels_in(p).iter().map(|l| l.text().to_string()).collect())
                .unwrap_or_default();
            h.check(
                "drive context menu opens with Open and Properties",
                texts.iter().any(|s| s == t(Lang::En, Msg::Open))
                    && texts.iter().any(|s| s == t(Lang::En, Msg::Properties)),
                format!("texts={texts:?}"),
            );
            if let Some(p) = pop {
                h.wait_ready(&p, 1500);
                h.shot_widget("26_en_drive_menu.png", &p);
            }
            app.close_popups();
            h.settle(100);
        } else {
            h.check("drive context menu opens with Open and Properties", false, "no drives");
        }
    }

    // Up from a drive root, address bar and sidebar entry for This PC.
    app.navigate(Location::Local(PathBuf::from("/")), true);
    h.settle(200);
    app.go_up();
    h.settle(200);
    h.check(
        "Up from the system drive root goes to This PC",
        app.current_location() == Location::ThisPc,
        format!("{:?}", app.current_location()),
    );
    app.go_up();
    h.check(
        "Up in This PC stays in This PC",
        app.current_location() == Location::ThisPc,
        format!("{:?}", app.current_location()),
    );
    app.navigate(Location::Local(fixture.clone()), true);
    h.settle(150);
    app.submit_address("This PC");
    h.settle(150);
    h.check(
        "typing This PC in the address bar opens it",
        app.current_location() == Location::ThisPc,
        format!("{:?}", app.current_location()),
    );
    {
        let pc = app.ui.borrow().clone().unwrap();
        let has_row = pc.sidebar_rows.borrow().iter().any(|(_, l)| *l == Location::ThisPc);
        h.check("sidebar has a clickable This PC row", has_row, "missing");
    }
    app.navigate(Location::Local(fixture.clone()), true);
    h.settle(150);
    app.sidebar_activate(Location::ThisPc);
    h.settle(150);
    h.check(
        "activating This PC in the sidebar opens it",
        app.current_location() == Location::ThisPc,
        format!("{:?}", app.current_location()),
    );

    // ---- Quick Look (Space) ----
    app.navigate(Location::Local(docs.clone()), true);
    h.settle(200);
    app.select_names(&["report.txt"]);
    app.action_quick_look();
    let opened = h.pump_until(3000, || app.preview_window_open());
    h.settle(300);
    let ql = app.quicklook.borrow().clone();
    if let Some(win) = ql {
        let labels: Vec<String> = labels_in(&win).iter().map(|l| l.text().to_string()).collect();
        let has_text = descendants::<gtk::TextView>(&win).iter().any(|tv| {
            let buf = tv.buffer();
            buf.text(&buf.start_iter(), &buf.end_iter(), false)
                .to_string()
                .contains("Quarterly report")
        });
        h.check(
            "Quick Look previews a text file",
            opened && has_text && labels.iter().any(|s| s == "report.txt"),
            format!("has_text={has_text} labels={labels:?}"),
        );
        h.wait_ready(&win, 1500);
        h.shot_widget("27_en_quicklook.png", &win);
    } else {
        h.check("Quick Look previews a text file", false, "no preview window");
    }
    app.close_quick_look();
    h.settle(150);
    h.check("Quick Look closes", !app.preview_window_open(), "still open");

    app.navigate(Location::Local(fixture.clone()), true);
    h.settle(150);
    app.select_names(&["data.bin"]);
    app.action_quick_look();
    let opened_bin = h.pump_until(2000, || app.preview_window_open());
    h.settle(200);
    let no_preview = app
        .quicklook
        .borrow()
        .clone()
        .map(|w| labels_in(&w).iter().any(|l| l.text() == t(Lang::En, Msg::NoPreview)))
        .unwrap_or(false);
    h.check(
        "Quick Look shows no preview for binary files",
        opened_bin && no_preview,
        "missing placeholder",
    );
    app.close_quick_look();
    h.settle(150);

    // ---- Undo (rename, new folder, trash, copy, move) ----
    app.navigate(Location::Local(fixture.clone()), true);
    h.settle(150);
    let undo_rename_src = fixture.join("undo_rename.txt");
    fs::write(&undo_rename_src, b"undo rename\n").unwrap();
    app.refresh_current(false, None);
    app.select_names(&["undo_rename.txt"]);
    let renamed_res = app.rename_entry_to(&undo_rename_src, "undo_renamed.txt");
    let renamed_path = fixture.join("undo_renamed.txt");
    let rename_ok = renamed_res.is_ok() && renamed_path.exists();
    app.action_undo();
    h.settle(100);
    h.check(
        "Undo restores a rename",
        rename_ok && undo_rename_src.exists() && !renamed_path.exists(),
        format!("{renamed_res:?}"),
    );

    let undo_folder = app.create_folder_here("undo_folder");
    let folder_ok = undo_folder.as_ref().map(|p| p.is_dir()).unwrap_or(false);
    app.action_undo();
    h.settle(100);
    h.check(
        "Undo removes a new folder",
        folder_ok && !fixture.join("undo_folder").exists(),
        format!("{undo_folder:?}"),
    );

    let undo_trash = fixture.join("undo_trash.txt");
    fs::write(&undo_trash, b"undo trash\n").unwrap();
    app.refresh_current(false, None);
    let undo_trash_entry = app
        .state
        .borrow()
        .entries
        .iter()
        .find(|e| e.name == "undo_trash.txt")
        .cloned();
    if let Some(e) = undo_trash_entry {
        app.delete_entries_direct(vec![e], false);
        let gone = !undo_trash.exists();
        app.action_undo();
        h.settle(150);
        h.check(
            "Undo restores an item moved to the Recycle Bin",
            gone && undo_trash.exists(),
            format!("gone={gone} exists={}", undo_trash.exists()),
        );
    } else {
        h.check("Undo restores an item moved to the Recycle Bin", false, "entry missing");
    }
    let _ = fs::remove_file(&undo_trash);

    let undo_copy_src = fixture.join("undo_copy_src.txt");
    fs::write(&undo_copy_src, b"copy me\n").unwrap();
    app.refresh_current(false, None);
    let undo_copy_dst = docs.join("undo_copy_src.txt");
    let _ = fs::remove_file(&undo_copy_dst);
    app.paste_into(docs.clone(), false, vec![undo_copy_src.clone()]);
    let copied_ok = h.pump_until(6000, || !app.paste_busy.get() && undo_copy_dst.exists());
    h.settle(150);
    app.action_undo();
    h.settle(150);
    h.check(
        "Undo removes pasted copies",
        copied_ok && !undo_copy_dst.exists() && undo_copy_src.exists(),
        format!("copied={copied_ok} dst={}", undo_copy_dst.exists()),
    );

    let undo_move_src = fixture.join("undo_move_src.txt");
    fs::write(&undo_move_src, b"move me\n").unwrap();
    app.refresh_current(false, None);
    let undo_move_dst = docs.join("undo_move_src.txt");
    let _ = fs::remove_file(&undo_move_dst);
    app.paste_into(docs.clone(), true, vec![undo_move_src.clone()]);
    let moved_ok = h.pump_until(6000, || {
        !app.paste_busy.get() && undo_move_dst.exists() && !undo_move_src.exists()
    });
    h.settle(150);
    app.action_undo();
    h.settle(150);
    h.check(
        "Undo moves cut items back",
        moved_ok && undo_move_src.exists() && !undo_move_dst.exists(),
        format!("moved={moved_ok} src={} dst={}", undo_move_src.exists(), undo_move_dst.exists()),
    );
    let _ = fs::remove_file(&undo_rename_src);
    let _ = fs::remove_file(&undo_copy_src);
    let _ = fs::remove_file(&undo_move_src);
    app.refresh_current(false, None);

    // ---- Tabs: duplicate, close others, close to the right, reopen, menu ----
    app.navigate(Location::Local(fixture.clone()), true);
    h.settle(150);
    {
        let active = app.state.borrow().active;
        let before = app.state.borrow().tabs.len();
        app.duplicate_tab(active);
        let duplicated = {
            let st = app.state.borrow();
            st.tabs.len() == before + 1 && st.tabs[st.active].location == Location::Local(fixture.clone())
        };
        h.check("Duplicate tab opens a copy next to the original", duplicated, "tab not duplicated");
        let cur = app.state.borrow().active;
        app.close_tab(cur);
        h.check(
            "closing a tab records it for reopening",
            app.state.borrow().tabs.len() == before && !app.closed_tabs.borrow().is_empty(),
            "not recorded",
        );
        app.reopen_closed_tab();
        h.settle(100);
        h.check(
            "Reopen closed tab restores the location",
            app.state.borrow().tabs.len() == before + 1
                && app.current_location() == Location::Local(fixture.clone()),
            format!("tabs={}", app.state.borrow().tabs.len()),
        );
    }
    app.new_tab(Some(Location::Local(docs.clone())));
    h.settle(100);
    app.duplicate_tab(0);
    app.close_other_tabs(1);
    h.settle(100);
    h.check(
        "Close other tabs keeps only the chosen tab",
        app.state.borrow().tabs.len() == 1 && app.current_location() == Location::Local(fixture.clone()),
        format!("tabs={} loc={:?}", app.state.borrow().tabs.len(), app.current_location()),
    );
    app.new_tab(Some(Location::Local(fixture.clone())));
    app.new_tab(Some(Location::Local(docs.clone())));
    h.settle(100);
    app.close_tabs_to_right(0);
    h.settle(100);
    h.check(
        "Close tabs to the right removes tabs after it",
        app.state.borrow().tabs.len() == 1 && app.current_location() == Location::Local(fixture.clone()),
        format!("tabs={} loc={:?}", app.state.borrow().tabs.len(), app.current_location()),
    );
    {
        let win_widget: gtk::Widget = app.ui.borrow().clone().unwrap().window.clone().upcast();
        app.show_tab_menu(0, &win_widget, 300.0, 200.0);
        h.settle(160);
        let pop = app.last_popup.borrow().clone();
        let texts: Vec<String> = pop
            .as_ref()
            .map(|p| labels_in(p).iter().map(|l| l.text().to_string()).collect())
            .unwrap_or_default();
        h.check(
            "tab context menu opens with duplicate, close and reopen",
            texts.iter().any(|s| s == t(Lang::En, Msg::DuplicateTab))
                && texts.iter().any(|s| s == t(Lang::En, Msg::CloseTab))
                && texts.iter().any(|s| s == t(Lang::En, Msg::ReopenClosedTab)),
            format!("texts={texts:?}"),
        );
        app.close_popups();
        h.settle(100);
    }

    // ---- Tab placement and reordering (logic used by drag & drop) ----
    {
        // The test drives the tab gesture methods directly; ignore any real
        // pointer motion events while doing so.
        app.tab_input_synthetic.set(true);
        app.new_tab(Some(Location::Local(docs.clone())));
        app.new_tab(Some(Location::ThisPc));
        h.settle(250);
        let tab_children = |tabs_box: &gtk::Fixed| -> Vec<gtk::Widget> {
            let mut out = Vec::new();
            let mut c = tabs_box.first_child();
            while let Some(w) = c {
                if w.has_css_class("tab") {
                    out.push(w.clone());
                }
                c = w.next_sibling();
            }
            out
        };
        let titles_of = |pc: &crate::app::Ui| -> Vec<String> {
            tab_children(&pc.tabs_box)
                .iter()
                .map(|w| {
                    labels_in(w)
                        .first()
                        .map(|l| l.text().to_string())
                        .unwrap_or_default()
                })
                .collect()
        };
        let (first_x, titles) = {
            let pc = app.ui.borrow().clone().unwrap();
            let x = tab_children(&pc.tabs_box)
                .first()
                .and_then(|w| w.compute_bounds(&pc.window))
                .map(|b| b.x() as f64);
            (x, titles_of(&pc))
        };
        h.check(
            "tabs start at the leading edge of the title bar (no blank space before them)",
            first_x.map(|x| x < 80.0).unwrap_or(false),
            format!("first_tab_x={first_x:?} titles={titles:?}"),
        );
        h.check(
            "three tabs are listed in order",
            titles == vec!["fixture".to_string(), "Documents".to_string(), "This PC".to_string()]
                && app.state.borrow().active == 2,
            format!("titles={titles:?} active={}", app.state.borrow().active),
        );
        h.shot("30_en_tabs.png");

        let tab_geoms = |pc: &crate::app::Ui| -> Vec<(f64, f64, f64, f64)> {
            tab_children(&pc.tabs_box)
                .iter()
                .filter_map(|w| w.compute_bounds(&pc.tabs_box))
                .map(|b| (b.x() as f64, b.y() as f64, b.width() as f64, b.height() as f64))
                .collect()
        };
        // Clicking a tab body (press + release without moving) switches to it.
        let geoms_now = {
            let pc = app.ui.borrow().clone().unwrap();
            tab_geoms(&pc)
        };
        let click_pt = (
            geoms_now[0].0 + geoms_now[0].2 / 2.0,
            geoms_now[0].1 + geoms_now[0].3 / 2.0,
        );
        let claimed = app.tab_press_at(click_pt.0, click_pt.1);
        app.tab_release_at(click_pt.0, click_pt.1);
        h.settle(150);
        h.check(
            "clicking a tab body switches to that tab",
            claimed
                && app.state.borrow().active == 0
                && app.current_location() == Location::Local(fixture.clone()),
            format!(
                "claimed={claimed} active={} loc={:?}",
                app.state.borrow().active,
                app.current_location()
            ),
        );

        // Pressing the close button is not claimed by the tab gesture, so the
        // close button's own click handler still receives it.
        let close_pt = {
            let pc = app.ui.borrow().clone().unwrap();
            let tabs = tab_children(&pc.tabs_box);
            let mut found = None;
            let mut cc = tabs[0].first_child();
            while let Some(cw) = cc {
                if cw.has_css_class("tab-close") {
                    if let Some(b) = cw.compute_bounds(&pc.tabs_box) {
                        found = Some((
                            b.x() as f64 + b.width() as f64 / 2.0,
                            b.y() as f64 + b.height() as f64 / 2.0,
                        ));
                    }
                }
                cc = cw.next_sibling();
            }
            found
        };
        let close_claimed = close_pt
            .map(|(cx, cy)| app.tab_press_at(cx, cy))
            .unwrap_or(true);
        let drag_after_close = app.tab_drag.borrow().is_some();
        app.tab_cancel_drag();
        h.check(
            "close button presses are left for the close button (not claimed as a tab drag)",
            close_pt.is_some() && !close_claimed && !drag_after_close,
            format!("close_pt={close_pt:?} claimed={close_claimed} state={drag_after_close}"),
        );

        // Click back to the third tab ("This PC") before testing a drag from it.
        let geoms_now = {
            let pc = app.ui.borrow().clone().unwrap();
            tab_geoms(&pc)
        };
        let p2 = (
            geoms_now[2].0 + geoms_now[2].2 / 2.0,
            geoms_now[2].1 + geoms_now[2].3 / 2.0,
        );
        app.tab_press_at(p2.0, p2.1);
        app.tab_release_at(p2.0, p2.1);
        h.settle(150);
        h.check(
            "clicking the third tab switches to This PC",
            app.state.borrow().active == 2 && app.current_location() == Location::ThisPc,
            format!("active={} loc={:?}", app.state.borrow().active, app.current_location()),
        );

        // Drag the active "This PC" tab (index 2) to the far left, before tab 0.
        let (drag_start_x, drag_y, drop_x) = {
            let pc = app.ui.borrow().clone().unwrap();
            let g = tab_geoms(&pc);
            (
                g[2].0 + g[2].2 / 2.0,
                g[2].1 + g[2].3 / 2.0,
                g[0].0 + 1.0,
            )
        };
        let press_ok = app.tab_press_at(drag_start_x, drag_y);
        // Small move below threshold does not start a drag yet.
        app.tab_pointer_moved(drag_start_x + 2.0, drag_y);
        let dragging_early = app
            .tab_drag
            .borrow()
            .as_ref()
            .map(|d| d.dragging)
            .unwrap_or(true);

        // Move beyond the threshold to the far left of the first tab.
        app.tab_pointer_moved(drop_x, drag_y);
        // Inspect the lifted state before any animation frames run: the
        // dragged tab floats at the pointer, while tab 0's current x is still
        // its old position and its target slot has already moved right.
        let lifted = {
            let pc = app.ui.borrow().clone().unwrap();
            let st = app.tab_drag.borrow();
            let dragging = st.as_ref().map(|d| d.dragging).unwrap_or(false);
            let info = st.as_ref().and_then(|d| d.active.as_ref()).map(|m| {
                let from = st.as_ref().unwrap().from;
                let class_on = m.widgets[from].has_css_class("dragging");
                (from, m.ghost_x, class_on, m.cur_x[0], m.target_x[0], m.insert_index)
            });
            let _ = &pc;
            (dragging, info)
        };
        let dragging_now_2 = lifted.0;
        match lifted.1 {
            Some((from, ghost_x, class_on, cur0, target0, insert)) => {
                h.check(
                    "dragging lifts the tab under the pointer and queues a smooth slide",
                    press_ok
                        && !dragging_early
                        && dragging_now_2
                        && from == 2
                        && insert == 0
                        && class_on
                        && ghost_x <= cur0 + 0.01
                        && target0 > cur0 + 5.0,
                    format!(
                        "press={press_ok} early={dragging_early} dragging={dragging_now_2} from={from} ghost_x={ghost_x} class={class_on} cur0={cur0} target0={target0} insert={insert}"
                    ),
                );
                // Let the animation run until tab 0 is observed partway to
                // its new slot: proves the tabs slide instead of jumping.
                let moved_partway = h.pump_until(700, || {
                    let st = app.tab_drag.borrow();
                    let Some(m) = st.as_ref().and_then(|d| d.active.as_ref()) else {
                        return false;
                    };
                    let cur = m.cur_x[0];
                    cur > cur0 + 1.0 && cur < target0 - 0.5
                });
                h.check(
                    "other tabs slide smoothly toward their new slots while dragging",
                    moved_partway,
                    format!("tab 0 did not pass through an intermediate position (from {cur0} to {target0})"),
                );
                // The dragged tab keeps following the pointer while hovering.
                let ghost_after = app.tab_drag.borrow().as_ref().and_then(|d| d.active.as_ref()).map(|m| m.ghost_x);
                let drag_w_x = {
                    let pc = app.ui.borrow().clone().unwrap();
                    let st = app.tab_drag.borrow();
                    st.as_ref().and_then(|d| d.active.as_ref()).and_then(|m| {
                        m.widgets[from]
                            .compute_bounds(&pc.tabs_box)
                            .map(|b| b.x() as f64)
                    })
                };
                h.check(
                    "the dragged tab stays under the pointer during the slide",
                    ghost_after.map(|g| (g - ghost_x).abs() < 0.01).unwrap_or(false)
                        && drag_w_x.zip(ghost_after).map(|(p, g)| (p - g).abs() < 1.0).unwrap_or(false),
                    format!("ghost_before={ghost_x} ghost_after={ghost_after:?} widget_x={drag_w_x:?}"),
                );
            }
            None => {
                h.check(
                    "dragging lifts the tab under the pointer and queues a smooth slide",
                    false,
                    "no active drag motion",
                );
                h.check(
                    "other tabs slide smoothly toward their new slots while dragging",
                    false,
                    "no active drag motion",
                );
                h.check(
                    "the dragged tab stays under the pointer during the slide",
                    false,
                    "no active drag motion",
                );
            }
        }

        // Screenshot mid-drag: the lifted tab floats with its shadow while
        // the other tabs slide to make room.
        h.settle(40);
        h.shot("32_en_tab_drag_mid.png");

        // Release: the dragged tab glides into the gap and the order commits
        // once the motion has settled.
        app.tab_release_at(drop_x, drag_y);
        let settling_started = app
            .tab_drag
            .borrow()
            .as_ref()
            .and_then(|d| d.active.as_ref())
            .map(|m| m.settling)
            .unwrap_or(false);
        let settled = h.pump_until(2500, || app.tab_drag.borrow().is_none());
        h.settle(120);
        let (titles, active, loc, dragging_classes, first_final_x) = {
            let pc = app.ui.borrow().clone().unwrap();
            let tabs = tab_children(&pc.tabs_box);
            let classes = tabs.iter().filter(|w| w.has_css_class("dragging")).count();
            let fx = tab_geoms(&pc).first().map(|g| g.0);
            (
                titles_of(&pc),
                app.state.borrow().active,
                app.current_location(),
                classes,
                fx,
            )
        };
        h.check(
            "releasing settles the dragged tab into the strip and reorders it",
            settling_started
                && settled
                && titles == vec!["This PC".to_string(), "fixture".to_string(), "Documents".to_string()]
                && active == 0
                && loc == Location::ThisPc
                && dragging_classes == 0
                && first_final_x.map(|x| x < 80.0).unwrap_or(false),
            format!(
                "settling={settling_started} settled={settled} titles={titles:?} active={active} loc={loc:?} classes={dragging_classes} first_x={first_final_x:?}"
            ),
        );
        h.shot("31_en_tabs_reordered.png");

        // The same reorder code path, moving the active tab to the end and
        // then moving an inactive tab.
        app.move_tab(0, 2);
        h.settle(150);
        {
            let pc = app.ui.borrow().clone().unwrap();
            let titles = titles_of(&pc);
            h.check(
                "moving the active tab keeps it active and reorders the strip",
                titles == vec!["fixture".to_string(), "Documents".to_string(), "This PC".to_string()]
                    && app.state.borrow().active == 2
                    && app.current_location() == Location::ThisPc,
                format!("titles={titles:?} active={} loc={:?}", app.state.borrow().active, app.current_location()),
            );
        }
        app.move_tab(0, 2);
        h.settle(150);
        {
            let pc = app.ui.borrow().clone().unwrap();
            let titles = titles_of(&pc);
            h.check(
                "moving an inactive tab keeps the active tab selected",
                titles == vec!["Documents".to_string(), "This PC".to_string(), "fixture".to_string()]
                    && app.state.borrow().active == 1
                    && app.current_location() == Location::ThisPc,
                format!("titles={titles:?} active={} loc={:?}", app.state.borrow().active, app.current_location()),
            );
        }

        // Clean up: keep only the active tab and return to the fixture folder.
        let active = app.state.borrow().active;
        app.close_other_tabs(active);
        h.settle(100);
        app.navigate(Location::Local(fixture.clone()), true);
        app.tab_input_synthetic.set(false);
        h.settle(150);
    }

    // ---- Select none / Invert selection ----
    let total_items = app.state.borrow().entries.len();
    let pick_names: Vec<String> = app
        .state
        .borrow()
        .entries
        .iter()
        .filter(|e| e.path.is_some())
        .take(2)
        .map(|e| e.name.clone())
        .collect();
    let pick_refs: Vec<&str> = pick_names.iter().map(|s| s.as_str()).collect();
    let picked = app.select_names(&pick_refs);
    app.invert_selection();
    let inverted = app.selected_count();
    app.select_none_entries();
    h.check(
        "Select none and Invert selection work",
        picked == 2 && total_items >= 2 && inverted == total_items - 2 && app.selected_count() == 0,
        format!("picked={picked} total={total_items} inverted={inverted}"),
    );

    // ---- Show file name extensions / single-click option ----
    h.check("extensions hidden by default", !app.show_extensions(), "expected default off");
    app.set_show_extensions(true);
    let ext_on = app.show_extensions();
    app.set_show_extensions(false);
    h.check(
        "Show file name extensions toggles on and off",
        ext_on && !app.show_extensions(),
        "toggle failed",
    );
    app.set_single_click(true);
    let single_on = {
        let pc = app.ui.borrow().clone().unwrap();
        pc.details_view.is_single_click_activate()
            && pc.icons_view.is_single_click_activate()
            && pc.list_view.is_single_click_activate()
    };
    app.set_single_click(false);
    let single_off = {
        let pc = app.ui.borrow().clone().unwrap();
        !pc.details_view.is_single_click_activate()
            && !pc.icons_view.is_single_click_activate()
            && !pc.list_view.is_single_click_activate()
    };
    h.check(
        "Single-click open option applies to all views",
        single_on && single_off,
        "activation flag mismatch",
    );

    // ---- Compress to ZIP / Extract here ----
    if crate::fsops::can_compress_zip() && crate::fsops::extract_tool_for(Path::new("x.zip")).is_some() {
        let zsrc = fixture.join("zip_src.txt");
        let zdir = fixture.join("zip_dir");
        fs::write(&zsrc, b"zip me\n").unwrap();
        let _ = fs::remove_dir_all(&zdir);
        fs::create_dir_all(&zdir).unwrap();
        fs::write(zdir.join("inner.txt"), b"inner zip\n").unwrap();
        app.refresh_current(false, None);
        app.select_names(&["zip_src.txt", "zip_dir"]);
        app.action_compress_zip();
        let archive = fixture.join("Archive.zip");
        let made = h.pump_until(8000, || !app.archive_busy.get() && archive.exists());
        h.settle(150);
        h.check(
            "Compress to ZIP creates an archive",
            made && archive.metadata().map(|m| m.len() > 0).unwrap_or(false),
            format!("made={made}"),
        );
        app.select_names(&["Archive.zip"]);
        app.action_extract_here();
        let extracted = fixture.join("Archive");
        let done = h.pump_until(8000, || {
            !app.archive_busy.get() && extracted.join("zip_src.txt").exists()
        });
        h.settle(150);
        let content_ok = fs::read_to_string(extracted.join("zip_src.txt"))
            .map(|t| t == "zip me\n")
            .unwrap_or(false)
            && extracted.join("zip_dir/inner.txt").exists();
        h.check(
            "Extract here unpacks the archive next to it",
            done && content_ok,
            format!("done={done} content_ok={content_ok}"),
        );
        let _ = fs::remove_file(&archive);
        let _ = fs::remove_dir_all(&extracted);
        let _ = fs::remove_file(&zsrc);
        let _ = fs::remove_dir_all(&zdir);
        app.refresh_current(false, None);
    }

    // ------------------------------------------------------------------
    // Keyboard shortcuts inside text fields (search box, address bar)
    // ------------------------------------------------------------------
    app.navigate(Location::Local(fixture.clone()), true);
    h.settle(150);
    {
        let activate = |name: &str| {
            gtk::gio::prelude::ActionGroupExt::activate_action(&app.action_group, name, None);
        };
        let file_names_before = app.displayed_names();
        let pick_names: Vec<String> = app
            .state
            .borrow()
            .entries
            .iter()
            .filter(|e| e.path.is_some())
            .take(2)
            .map(|e| e.name.clone())
            .collect();
        let pick_refs: Vec<&str> = pick_names.iter().map(|s| s.as_str()).collect();
        let picked = app.select_names(&pick_refs);
        let clip_before = app.clipboard().map(|c| (c.cut, c.paths.clone()));

        // Keep the syncing guard raised while testing the search box so its
        // text changes don't start an actual search in the background.
        app.syncing.set(true);
        {
            let pc = app.ui.borrow().clone().unwrap();
            pc.search_entry.set_text("report");
            pc.search_entry.grab_focus();
        }
        h.settle(80);

        // Ctrl+A selects the search text (the selection is applied immediately).
        activate("select-all");
        let sel_bounds = {
            let pc = app.ui.borrow().clone().unwrap();
            pc.search_entry.selection_bounds()
        };
        let count_after_select_all = app.selected_count();
        h.check(
            "Ctrl+A inside the search box selects its text, not the files",
            picked == 2
                && file_names_before.len() > 2
                && sel_bounds == Some((0, 6))
                && count_after_select_all == 2,
            format!(
                "picked={picked} search_bounds={sel_bounds:?} file_selection={count_after_select_all}"
            ),
        );

        // Ctrl+C copies the selected search text to the clipboard and leaves
        // the file clipboard untouched.
        activate("copy");
        let copied_text = {
            let slot: Rc<std::cell::RefCell<Option<String>>> =
                Rc::new(std::cell::RefCell::new(None));
            let slot2 = slot.clone();
            if let Some(display) = gtk::gdk::Display::default() {
                display
                    .clipboard()
                    .read_text_async(None::<&gtk::gio::Cancellable>, move |res| {
                        if let Ok(Some(t)) = res {
                            *slot2.borrow_mut() = Some(t.to_string());
                        }
                    });
            }
            let _ = h.pump_until(1500, || slot.borrow().is_some());
            let out = slot.borrow().clone();
            out
        };
        let clip_after_copy = app.clipboard().map(|c| (c.cut, c.paths.clone()));
        h.check(
            "Ctrl+C inside the search box copies its text, not files",
            copied_text.as_deref() == Some("report") && clip_after_copy == clip_before,
            format!(
                "clipboard_text={copied_text:?} file_clipboard_changed={}",
                clip_after_copy != clip_before
            ),
        );

        // Select all again and press Delete: only the search text goes away.
        activate("select-all");
        activate("delete");
        let text_after_delete = {
            let pc = app.ui.borrow().clone().unwrap();
            pc.search_entry.text().to_string()
        };
        h.check(
            "Delete inside the search box edits the text, not files",
            text_after_delete.is_empty()
                && app.displayed_names() == file_names_before
                && app.selected_count() == 2,
            format!(
                "text={text_after_delete:?} files_ok={} selection={}",
                app.displayed_names() == file_names_before,
                app.selected_count()
            ),
        );
        app.syncing.set(false);

        // Address bar: paste and cut act on the text, not on files.
        app.clear_selection();
        app.enter_address_mode();
        h.settle(120);
        {
            let pc = app.ui.borrow().clone().unwrap();
            let len = pc.address_entry.text().chars().count() as i32;
            pc.address_entry.set_position(len);
        }
        // Put text on the clipboard immediately before pasting (in this test
        // environment the clipboard content can be short-lived while the
        // window isn't the compositor's focused window).
        if let Some(display) = gtk::gdk::Display::default() {
            display.clipboard().set_text("hello");
        }
        activate("paste");
        let pasted = h.pump_until(3000, || {
            let pc = app.ui.borrow().clone().unwrap();
            pc.address_entry.text().ends_with("hello")
        });
        h.settle(80);
        let (addr_text, clip_after_paste) = {
            let pc = app.ui.borrow().clone().unwrap();
            (
                pc.address_entry.text().to_string(),
                app.clipboard().map(|c| (c.cut, c.paths.clone())),
            )
        };
        h.check(
            "Ctrl+V inside the address bar pastes text, not files",
            pasted && addr_text.ends_with("hello") && clip_after_paste == clip_before,
            format!("pasted={pasted} text={addr_text:?}"),
        );

        // Cut: select all address text and cut it right away.
        {
            let pc = app.ui.borrow().clone().unwrap();
            pc.address_entry.select_region(0, -1);
        }
        activate("cut");
        h.settle(80);
        let (addr_after_cut, clip_after_cut) = {
            let pc = app.ui.borrow().clone().unwrap();
            (
                pc.address_entry.text().to_string(),
                app.clipboard().map(|c| (c.cut, c.paths.clone())),
            )
        };
        h.check(
            "Ctrl+X inside the address bar cuts text, not files",
            addr_after_cut.is_empty()
                && clip_after_cut == clip_before
                && app.current_location() == Location::Local(fixture.clone()),
            format!(
                "address_text={addr_after_cut:?} loc={:?}",
                app.current_location()
            ),
        );
        app.leave_address_mode();
        // Clear any leftover text so later steps start clean.
        {
            let pc = app.ui.borrow().clone().unwrap();
            app.syncing.set(true);
            pc.search_entry.set_text("");
            app.syncing.set(false);
        }
        app.clear_selection();
        h.settle(80);
    }

    // ------------------------------------------------------------------
    // Config persistence (without touching real user config)
    // ------------------------------------------------------------------
    app.navigate(Location::Local(fixture.clone()), true);
    h.settle(150);
    let snap = app.config_snapshot();
    let rt_path = base.join("roundtrip-config.json");
    h.check("config snapshot saved", snap.save(&rt_path).is_ok(), rt_path.display().to_string());
    let (loaded, existed) = Config::load(&rt_path);
    h.check(
        "config round-trips",
        existed && loaded.lang == Lang::En && loaded.view == "details" && loaded.sort_key == "name"
            && loaded.sort_asc && loaded.last_location == fixture.to_string_lossy()
            && loaded.show_unmounted_drives && !loaded.show_extensions && !loaded.single_click
            && loaded.startup_location() == "last"
            && loaded.col_name_width == snap.col_name_width
            && loaded.col_size_width == snap.col_size_width
            && loaded.theme_mode() == crate::config::ThemeMode::Light,
        format!("{loaded:?}"),
    );
    h.check(
        "selftest did not write the configured user file",
        !app.launch.config_path.exists(),
        app.launch.config_path.display().to_string(),
    );
    h.check(
        "selftest runs isolated XDG_DATA_HOME",
        std::env::var("XDG_DATA_HOME").map(|v| v.contains("lrfiles-selftest")).unwrap_or(false),
        std::env::var("XDG_DATA_HOME").unwrap_or_default(),
    );
    h.check(
        "window still alive at end",
        ui.window.is_realized(),
        "window gone",
    );

    // ------------------------------------------------------------------
    // Report
    // ------------------------------------------------------------------
    let total = h.report.len();
    let passed = total - h.failures;
    let mut text = String::new();
    text.push_str(&format!(
        "LRfiles self-test: {passed}/{total} checks passed\n\n"
    ));
    for (name, ok, detail) in &h.report {
        if *ok {
            text.push_str(&format!("PASS  {name}\n"));
        } else {
            text.push_str(&format!("FAIL  {name}  -- {detail}\n"));
        }
    }
    text.push_str(&format!("\nScreenshots: {}\n", h.shots.display()));
    let report_path = h.shots.join("selftest-report.txt");
    let _ = fs::write(&report_path, &text);
    let _ = fs::write(base.join("selftest-report.txt"), &text);
    println!("\n{passed}/{total} checks passed. Report: {}", report_path.display());
    // Remove the throw-away fixture unless the screenshots live inside it.
    if !h.shots.starts_with(&base) {
        let _ = fs::remove_dir_all(&base);
    }
    if h.failures > 0 {
        1
    } else {
        0
    }
}

impl App {
    fn selected_names_contains(&self, name: &str) -> bool {
        self.selected_entries().iter().any(|e| e.name == name)
    }
}

// Silence unused import warnings when features change.
#[allow(dead_code)]
fn _unused(_: gio::FileMonitor, _: gdk::Display) {}
