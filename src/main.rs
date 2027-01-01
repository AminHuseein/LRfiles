//! LRfiles — a Windows Explorer–style file manager for Linux
//! with complete Arabic language support.

// Some model/i18n helpers and action wrappers are kept for tests and future
// use even when the UI currently reaches them through other paths.
#![allow(dead_code)]

mod app;
mod app_actions;
mod config;
mod dialogs;
mod filemanager1;
mod fsops;
mod i18n;
mod model;
mod popup;
mod properties;
mod selftest;
mod tabs;
mod theme;
mod thispc;

use std::path::PathBuf;

use app::{App, Launch};
use config::ThemeMode;
use gio::prelude::FileExt;

const HELP: &str = "\
LRfiles — Windows Explorer–style file manager with full Arabic support

USAGE:
    lrfiles [OPTIONS] [PATH|URI]

ARGS:
    <PATH|URI>                     Folder to open, or a file whose folder should be
                                   opened with the file selected (file:// URIs work)

OPTIONS:
    --dir <PATH>                   Folder to open
    --select <PATH>                Open the containing folder and select PATH
    --show-properties              Open Properties for the selected item
    --lang <en|ar>                 Interface language (English or Arabic)
    --theme <light|dark|amoled|system>  Colour theme (system follows the desktop)
    --config <PATH>                Use a specific configuration file
    --selftest                     Run the built-in automated self-test and exit
    --shots <DIR>                  Where the self-test writes screenshots (implies --selftest)
    --version                      Print version information
    -h, --help                     Print this help
";

/// Print a startup timing mark when `LRFILES_TIMING=1` is set (diagnostics).
pub(crate) fn timing_mark(label: &str) {
    use std::sync::OnceLock;
    static ENABLED: OnceLock<bool> = OnceLock::new();
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var_os("LRFILES_TIMING").is_some()) {
        return;
    }
    let start = START.get_or_init(std::time::Instant::now);
    eprintln!(
        "[lrfiles-timing] {:>7.1} ms  {}",
        start.elapsed().as_secs_f64() * 1000.0,
        label
    );
}

fn default_launch() -> Launch {
    Launch {
        dir: None,
        select: None,
        show_properties: false,
        file_manager1: false,
        lang: None,
        theme: None,
        selftest: false,
        shots: None,
        config_path: config::Config::default_path(),
        save_config: true,
    }
}

/// Turn a command-line path or file:// URI into a local path.
fn arg_to_path(arg: &str) -> PathBuf {
    if arg.starts_with("file://") {
        if let Some(p) = gtk::gio::File::for_uri(arg).path() {
            return p;
        }
    }
    PathBuf::from(arg)
}

/// A folder opens directly; a file opens its containing folder and selects it.
fn set_launch_target(launch: &mut Launch, path: PathBuf) {
    if path.is_dir() {
        launch.dir = Some(path);
        launch.select = None;
    } else if path.exists() {
        let parent = path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("/"));
        launch.dir = Some(parent);
        launch.select = Some(path);
    } else {
        launch.dir = Some(path);
        launch.select = None;
    }
}

fn parse_args() -> Launch {
    let mut launch = default_launch();
    let mut args = std::env::args().skip(1);
    let mut positional_seen = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            "--version" | "-V" => {
                println!("lrfiles {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--selftest" => launch.selftest = true,
            "--file-manager1" => launch.file_manager1 = true,
            "--show-properties" => launch.show_properties = true,
            "--dir" => match args.next() {
                Some(v) => launch.dir = Some(arg_to_path(&v)),
                None => {
                    eprintln!("error: --dir requires a path");
                    std::process::exit(2);
                }
            },
            "--select" => match args.next() {
                Some(v) => set_launch_target(&mut launch, arg_to_path(&v)),
                None => {
                    eprintln!("error: --select requires a path");
                    std::process::exit(2);
                }
            },
            "--shots" => {
                launch.selftest = true;
                match args.next() {
                    Some(v) => launch.shots = Some(PathBuf::from(v)),
                    None => {
                        eprintln!("error: --shots requires a directory");
                        std::process::exit(2);
                    }
                }
            }
            "--lang" => match args.next().as_deref() {
                Some("en") | Some("EN") | Some("english") => launch.lang = Some(i18n::Lang::En),
                Some("ar") | Some("AR") | Some("arabic") => launch.lang = Some(i18n::Lang::Ar),
                _ => {
                    eprintln!("error: --lang expects 'en' or 'ar'");
                    std::process::exit(2);
                }
            },
            "--theme" => match args.next().as_deref() {
                Some("light") => launch.theme = Some(ThemeMode::Light),
                Some("dark") => launch.theme = Some(ThemeMode::Dark),
                Some("amoled") | Some("AMOLED") => launch.theme = Some(ThemeMode::Amoled),
                Some("system") | Some("auto") => launch.theme = Some(ThemeMode::System),
                _ => {
                    eprintln!("error: --theme expects 'light', 'dark', 'amoled' or 'system'");
                    std::process::exit(2);
                }
            },
            "--config" => match args.next() {
                Some(v) => launch.config_path = PathBuf::from(v),
                None => {
                    eprintln!("error: --config requires a path");
                    std::process::exit(2);
                }
            },
            "--save-config" => launch.save_config = true,
            "--" => {
                if let Some(v) = args.next() {
                    if !positional_seen {
                        set_launch_target(&mut launch, arg_to_path(&v));
                    }
                }
                break;
            }
            other if !other.starts_with('-') => {
                if !positional_seen {
                    set_launch_target(&mut launch, arg_to_path(other));
                    positional_seen = true;
                }
            }
            other => {
                eprintln!("error: unknown option '{other}'");
                eprintln!("Try 'lrfiles --help' for more information.");
                std::process::exit(2);
            }
        }
    }
    launch
}

fn main() {
    timing_mark("main() start");
    let mut launch = parse_args();
    timing_mark("args parsed");

    // On-demand D-Bus service for org.freedesktop.FileManager1 ("Show in folder"
    // in Chromium/Brave and other apps). Does not initialise GTK.
    if launch.file_manager1 {
        std::process::exit(filemanager1::run_service());
    }

    if launch.selftest {
        // Isolate the self-test from the user's real configuration, home and trash.
        let base = selftest::prepare_launch(&mut launch);
        // Make sure temporary data (trash, recently used files, ...) stays inside
        // the throw-away directory. This must happen before GLib initialises.
        std::env::set_var("XDG_DATA_HOME", base.join("data"));
        std::env::set_var("XDG_CACHE_HOME", base.join("cache"));
        std::env::set_var("XDG_CONFIG_HOME", base.join("config"));
        std::env::set_var("GSETTINGS_BACKEND", "memory");
    }

    // Use the reverse-DNS application id as the program name so the window's
    // Wayland app_id and X11 WM_CLASS match the desktop entry (StartupWMClass
    // and icon lookup).
    gtk::glib::set_prgname(Some("org.lrfiles.LRfiles"));

    if let Err(err) = gtk::init() {
        eprintln!("error: could not initialise GTK: {err}");
        std::process::exit(1);
    }
    timing_mark("gtk::init done");

    if let Some(display) = gtk::gdk::Display::default() {
        let provider = gtk::CssProvider::new();
        // load_from_data works with GTK 4.10+ (load_from_string needs 4.12).
        provider.load_from_data(theme::CSS);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    timing_mark("CSS loaded");

    let app = App::new(launch.clone());
    timing_mark("App::new done");
    app_actions::register_actions(&app);
    timing_mark("actions registered");
    app.build_window();
    timing_mark("build_window returned");

    if launch.selftest {
        let code = selftest::run(&app);
        std::process::exit(code);
    }
    app.main_loop.run();
    timing_mark("main loop exited");
}
