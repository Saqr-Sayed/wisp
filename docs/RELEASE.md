# Wisp — Build & Release

## Linux

### Build

Prerequisites: Rust 1.99.1 via rustup (pinned in `rust-toolchain.toml`).
No Node.js, WebKit or GTK development packages are needed.

```sh
cargo build --release -p wisp-rune -p wisp-daemon
```

Outputs:
- `target/release/wisp-rune` — native Rune desktop frontend
- `target/release/wisp-daemon` — tracker D-Bus service

Runtime libraries for Rune: `libxkbcommon0` and `libwayland-client0` (plus a
Vulkan driver or the CPU fallback).

### Release assets

Every release is tagged `v1`, `v2`, … and should ship:

| Asset | Source |
|-------|--------|
| `wisp-<tag>-linux-x86_64` | `target/release/wisp-rune` (renamed) |
| `wisp-<tag>-linux-x86_64-daemon.tar.gz` | `tar czf … -C target/release wisp-daemon -C packaging wisp.service` |
| `wisp-<tag>-linux-x86_64-gnome-extension.zip` | zip of `packaging/wisp@saqr` |
| `wisp-<tag>-linux-x86_64-icons.tar.gz` | `tar czf … -C packaging icons com.saqr.wisp.desktop` |

### Install (user-level, no root)

1. Copy binaries:
   ```sh
   cp target/release/wisp-rune target/release/wisp-daemon ~/.local/bin/
   ```
2. Desktop entry and icons (from `packaging/`):
   ```sh
   mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor
   cp packaging/com.saqr.wisp.desktop ~/.local/share/applications/
   cp -r packaging/icons/hicolor/* ~/.local/share/icons/hicolor/
   ```
   The entry runs `wisp-rune` from `PATH` and uses the `com.saqr.wisp` icon.
3. Tracker service (systemd user unit, start the daemon at login):
   ```sh
   cp packaging/wisp.service ~/.config/systemd/user/
   systemctl --user daemon-reload && systemctl --user enable --now wisp.service
   ```
   The service runs `%h/.local/bin/wisp-daemon` on the bus name
   `com.saqr.wisp` (the daemon also owns `com.saqr.wisp.Daemon`).
4. GNOME Shell extension `wisp@saqr` must be installed for window tracking:
   `~/.local/share/gnome-shell/extensions/wisp@saqr/` (enable via
   `gnome-extensions enable wisp@saqr`).

Data: `~/.local/share/wisp/activity.db`.

### Rune frontend tests and snapshots

```sh
cargo test -p wisp-rune
cargo run -p wisp-rune -- --snap /tmp/wisp-overview.png --scene overview --size 1400x900
```

See `wisp-rune/README.md` for scenes, headless scripts and desktop integration.
