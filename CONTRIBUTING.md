# Contributing to LRfiles

Thanks for considering a contribution! Bug reports, translations, testing on
other Linux distributions, documentation fixes and pull requests are all
welcome.

## Reporting bugs

Please include:

- Your distribution and version (e.g. CachyOS, Debian 13, Fedora 42, openSUSE Tumbleweed) and desktop environment (KDE Plasma, GNOME, XFCE, …).
- The GTK version (`pkg-config --modversion gtk4`) and the LRfiles version (`lrfiles --version`).
- Steps to reproduce the issue, what you expected and what happened instead.
- Screenshots when the problem is visual (especially Arabic/RTL layout issues).

You can also run the built-in self-test and attach `selftest-report.txt`:

```bash
./target/release/lrfiles --selftest --shots /tmp/lr-shots
```

The self-test uses a temporary fixture and isolated XDG directories; it never
touches your real files or configuration.

## Development setup

Requirements: Rust (stable), `pkg-config` and GTK **4.10+** development files
(see the table in [README.md](README.md#requirements) for per-distribution
package names).

```bash
git clone <your-fork-url> LRfiles
cd LRfiles
cargo build            # debug build: ./target/debug/lrfiles
cargo test             # unit tests
cargo build --release  # optimized build: ./target/release/lrfiles
```

To try the app from the source tree without installing it:

```bash
./target/release/lrfiles --dir ~ --lang en --theme system
```

To install/update the local build (binary, launcher entry and icon):

```bash
./install.sh            # per-user install under ~/.local
./install.sh --system   # system-wide install under /usr/local (sudo)
```

Useful command-line options: `--dir`, `--lang en|ar`, `--theme light|dark|system`,
`--config`, `--selftest`, `--shots`, and `--version`. Set `LRFILES_TIMING=1`
to print startup phase timings to stderr.

## GUI self-test

The self-test drives the real GTK application and takes screenshots:

```bash
cargo build --release
./target/release/lrfiles --selftest --shots /tmp/lr-shots
```

It exits with status `0` only when every check passes. On Wayland desktops with
focus-stealing prevention, keep the test window active (or run it under X11 /
Xvfb) so focus-dependent checks (popovers and text-field shortcuts) are
deterministic. On a headless machine you can use Xvfb:

```bash
xvfb-run -a -s "-screen 0 1280x800x24" \
  env GSK_RENDERER=cairo ./target/release/lrfiles --selftest --shots /tmp/lr-shots
```

## Guidelines

- **Rust 2021**, GTK4 through `gtk4-rs` with the `v4_10` feature. Do not use
  APIs that require GTK newer than 4.10.
- **Localisation:** every user-visible string lives in `src/i18n.rs` and must
  have both English and Arabic translations. The unit tests fail if a message
  is missing in either language. Keep Arabic RTL layout mirroring in mind for
  new widgets and popovers.
- **UI code:** follow the existing Windows 11–style CSS classes in
  `src/theme.rs` for both light and dark themes, and use `src/popup.rs` for
  menus so hover/click submenus, RTL and dark styling stay consistent.
- **Config compatibility:** new settings in `src/config.rs` should have
  defaults and keep older `config.json` files loadable.
- **Tests:** add unit tests for model/logic changes and extend `src/selftest.rs`
  for UI behaviour changes. Keep `cargo test` and the release self-test green.
- **Performance:** keep startup fast — avoid synchronous external commands or
  blocking I/O before the window is presented; defer or cache where possible.

## Pull requests

1. Fork the repository and create a topic branch.
2. Make your change with tests/documentation where appropriate.
3. Run `cargo test` and the release self-test.
4. Open a pull request describing the change and how you tested it.

By contributing, you agree that your contributions are licensed under the
[MIT License](LICENSE).
