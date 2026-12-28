//! `org.freedesktop.FileManager1` D-Bus service.
//!
//! Browsers (Chromium/Brave) and many desktop apps use this freedesktop
//! interface for "Show in folder" instead of calling `xdg-open`. The session
//! D-Bus service installed with LRfiles activates `lrfiles --file-manager1`
//! on demand. It opens the request in LRfiles when LRfiles is the default
//! handler for `inode/directory`, and delegates to the configured default
//! file manager otherwise (for example after switching back to Dolphin).

use std::cell::RefCell;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;

use gio::prelude::*;
use gtk::gio;
use gtk::glib;

const BUS_NAME: &str = "org.freedesktop.FileManager1";
const OBJECT_PATH: &str = "/org/freedesktop/FileManager1";

const IFACE_XML: &str = r#"<node>
  <interface name="org.freedesktop.FileManager1">
    <method name="ShowItems">
      <arg type="as" name="URIs" direction="in"/>
      <arg type="s" name="StartupId" direction="in"/>
    </method>
    <method name="ShowFolders">
      <arg type="as" name="URIs" direction="in"/>
      <arg type="s" name="StartupId" direction="in"/>
    </method>
    <method name="ShowItemProperties">
      <arg type="as" name="URIs" direction="in"/>
      <arg type="s" name="StartupId" direction="in"/>
    </method>
  </interface>
</node>"#;

type QuitTimer = Rc<RefCell<Option<glib::SourceId>>>;

fn schedule_quit(timer: &QuitTimer, main_loop: &glib::MainLoop, seconds: u32) {
    if let Some(id) = timer.borrow_mut().take() {
        id.remove();
    }
    let main_loop = main_loop.clone();
    let id = glib::timeout_add_seconds_local(seconds, move || {
        main_loop.quit();
        glib::ControlFlow::Break
    });
    *timer.borrow_mut() = Some(id);
}

/// Run the D-Bus service until the queued requests have been handled.
/// Returns the process exit code.
pub fn run_service() -> i32 {
    let conn = match gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) {
        Ok(c) => c,
        Err(_) => return 1,
    };
    let node = match gio::DBusNodeInfo::for_xml(IFACE_XML) {
        Ok(n) => n,
        Err(_) => return 1,
    };
    let Some(iface) = node.lookup_interface(BUS_NAME) else {
        return 1;
    };
    let main_loop = glib::MainLoop::new(None, false);
    let timer: QuitTimer = Rc::new(RefCell::new(None));
    let timer_cb = timer.clone();
    let loop_cb = main_loop.clone();
    let _registration = match conn
        .register_object(OBJECT_PATH, &iface)
        .method_call(move |_conn, _sender, _path, _iface, method, params, invocation| {
            match method {
                "ShowItems" | "ShowFolders" | "ShowItemProperties" => {
                    handle_method(method, &params);
                    invocation.return_value(None);
                    schedule_quit(&timer_cb, &loop_cb, 2);
                }
                _ => {
                    invocation.return_dbus_error(
                        "org.freedesktop.DBus.Error.UnknownMethod",
                        "Unknown method",
                    );
                }
            }
        })
        .build()
    {
        Ok(r) => r,
        Err(_) => return 1,
    };

    // Own the well-known name. When activated by the session bus this makes the
    // queued call deliver to us; if another file-manager daemon already owns it,
    // exit quietly instead of fighting over it.
    let flags = 4u32; // DBUS_NAME_FLAG_DO_NOT_QUEUE
    let params = (BUS_NAME, flags).to_variant();
    let Ok(reply_type) = glib::VariantTy::new("(u)") else {
        return 1;
    };
    let reply = match conn.call_sync(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "RequestName",
        Some(&params),
        Some(&reply_type),
        gio::DBusCallFlags::NONE,
        3000,
        None::<&gio::Cancellable>,
    ) {
        Ok(r) => r,
        Err(_) => return 1,
    };
    let code = reply.child_value(0).get::<u32>().unwrap_or(0);
    // 1 = primary owner, 4 = already owner.
    if code != 1 && code != 4 {
        return 0;
    }

    // Safety net: never linger as an unused background process.
    schedule_quit(&timer, &main_loop, 20);
    main_loop.run();
    0
}

fn handle_method(method: &str, params: &glib::Variant) {
    let uris = parse_uris(params);
    let paths: Vec<PathBuf> = uris.iter().filter_map(|u| uri_to_path(u)).collect();
    if paths.is_empty() {
        return;
    }
    if default_is_lrfiles() {
        open_with_lrfiles(method, &paths);
    } else {
        delegate_to_default(method, &paths);
    }
}

fn parse_uris(params: &glib::Variant) -> Vec<String> {
    if params.n_children() == 0 {
        return Vec::new();
    }
    let first = params.child_value(0);
    first.get::<Vec<String>>().unwrap_or_default()
}

fn uri_to_path(uri: &str) -> Option<PathBuf> {
    if uri.starts_with("file://") {
        gio::File::for_uri(uri).path()
    } else if uri.starts_with('/') {
        Some(PathBuf::from(uri))
    } else {
        None
    }
}

fn default_is_lrfiles() -> bool {
    gio::AppInfo::default_for_type("inode/directory", true)
        .and_then(|info| info.id())
        .map(|id| {
            id == "org.lrfiles.LRfiles.desktop" || id.starts_with("org.lrfiles.LRfiles")
        })
        .unwrap_or(false)
}

fn spawn_detached(mut cmd: Command) {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let _ = cmd.spawn();
}

fn open_with_lrfiles(method: &str, paths: &[PathBuf]) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let first = &paths[0];
    let mut cmd = Command::new(exe);
    match method {
        "ShowFolders" => {
            let folder = if first.is_dir() {
                first.clone()
            } else {
                first
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| first.clone())
            };
            cmd.arg(folder);
        }
        "ShowItemProperties" => {
            cmd.arg("--select").arg(first).arg("--show-properties");
        }
        _ => {
            // ShowItems: a file path opens its parent folder with the file selected.
            cmd.arg(first);
        }
    }
    spawn_detached(cmd);
}

fn delegate_to_default(method: &str, paths: &[PathBuf]) {
    let first = &paths[0];
    let folder = if first.is_dir() {
        first.clone()
    } else {
        first
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| first.clone())
    };

    // With Dolphin as the default, ask it to select the item when possible.
    if method == "ShowItems" && !first.is_dir() && default_is_dolphin() {
        let mut cmd = Command::new("dolphin");
        cmd.arg("--select").arg(first);
        if cmd.spawn().is_ok() {
            return;
        }
    }

    if let Some(info) = gio::AppInfo::default_for_type("inode/directory", true) {
        let uri = gio::File::for_path(&folder).uri();
        if info
            .launch_uris(&[uri.as_str()], None::<&gio::AppLaunchContext>)
            .is_ok()
        {
            return;
        }
    }
    let mut cmd = Command::new("xdg-open");
    cmd.arg(&folder);
    spawn_detached(cmd);
}

fn default_is_dolphin() -> bool {
    gio::AppInfo::default_for_type("inode/directory", true)
        .and_then(|info| info.id())
        .map(|id| id.to_lowercase().contains("dolphin"))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glib::prelude::ToVariant;

    #[test]
    fn parses_show_items_arguments() {
        let params = (
            vec![
                "file:///tmp/a%20b.txt".to_string(),
                "file:///home/user/Downloads".to_string(),
            ],
            "startup-id".to_string(),
        )
            .to_variant();
        let uris = parse_uris(&params);
        assert_eq!(uris.len(), 2);
        let paths: Vec<PathBuf> = uris.iter().filter_map(|u| uri_to_path(u)).collect();
        assert_eq!(paths[0], PathBuf::from("/tmp/a b.txt"));
        assert_eq!(paths[1], PathBuf::from("/home/user/Downloads"));
    }

    #[test]
    fn only_local_uris_and_absolute_paths_are_accepted() {
        assert_eq!(uri_to_path("/tmp/file"), Some(PathBuf::from("/tmp/file")));
        assert_eq!(uri_to_path("file:///tmp/file"), Some(PathBuf::from("/tmp/file")));
        assert_eq!(uri_to_path("https://example.com"), None);
        assert_eq!(uri_to_path("relative/path"), None);
        let empty = (Vec::<String>::new(), String::new()).to_variant();
        assert!(parse_uris(&empty).is_empty());
    }
}
