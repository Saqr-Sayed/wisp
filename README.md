# Wisp

![License](https://img.shields.io/github/license/Saqr-Sayed/wisp)

A private, self-hosted **activity & time tracker** for Linux (GNOME). Wisp
records what you actually do on the computer — the apps and windows you use,
the music and video you play, files you touch, and system events (boot, login,
sleep, wake, shutdown) — into a local SQLite database. No accounts, no cloud,
no telemetry. The data is yours and stays on your machine.

**Interface**: native [Rune](https://github.com/anomalyco/rune) desktop app with
the "Wisp Nocturne" identity, Arabic (RTL) + English, light/dark/system themes,
tray icon and desktop notifications.
**Storage**: single SQLite file — `~/.local/share/wisp/activity.db`.

## Features

- **App & window tracking** — every foreground window is recorded with
  timestamps; apps get a friendly name automatically (and you can override
  any of them).
- **Media tracking** — music/video players (mpv, VLC, Spotify, …) are
  recorded with the actual track/film title via MPRIS.
- **File events** — file create / delete / rename in your user folders
  (Desktop, Documents, Downloads, Pictures, Videos, Music), debounced and
  summarized (e.g. `5 files in Downloads`).
- **Session events** — boot, login, logout, sleep, wake, power off.
- **Analytics** — timeline view, daily/weekly overview with averages, per-app
  and per-category reports, series/episode trees for movies & TV, search.
- **Productivity control** — per-app/website limits with alerts, category
  assignment, archive & ignore lists.
- **Desktop integration** — tray icon (Show Wisp / Quit, closes to tray),
  over-limit notifications throttled per 10 minutes, launch at login toggle.
- **Data control** — every table editable from the settings page; raw DB in
  one file, easy to back up (`cp activity.db backup.db`).

## Architecture

| Component | Role |
|---|---|
| `wisp-core` | shared library: SQLite schema, classifier/enrichment, tracker loop, file watcher, system-event store. |
| `wisp-daemon` | D-Bus service (`com.saqr.wisp.Daemon`, legacy alias `com.saqr.wisp`) that polls the active window (via the GNOME Shell extension), reads MPRIS media, watches files and logind sessions. |
| `wisp-rune` | native Rune desktop frontend. Talks to the daemon over D-Bus and falls back to the local SQLite database when the daemon is unavailable. |
| GNOME Shell extension `wisp@saqr` | provides active-window info to the daemon. |

## Installation — Linux

### Build from source

Requirements: Rust 1.99.1 via rustup (pinned in `rust-toolchain.toml`), plus
the runtime libraries `libxkbcommon0` and `libwayland-client0` (and a Vulkan
driver or Rune's CPU fallback).

```bash
cargo build --release -p wisp-rune -p wisp-daemon
cargo test -p wisp-rune -p wisp-core
```

Install the binaries, desktop entry, icons, daemon service and extension:

```bash
mkdir -p ~/.local/bin ~/.config/systemd/user ~/.local/share/applications \
  ~/.local/share/icons/hicolor ~/.local/share/gnome-shell/extensions

cp target/release/wisp-rune target/release/wisp-daemon ~/.local/bin/
cp packaging/wisp.service ~/.config/systemd/user/
cp packaging/com.saqr.wisp.desktop ~/.local/share/applications/
cp -r packaging/icons/hicolor/* ~/.local/share/icons/hicolor/
cp -r packaging/wisp@saqr ~/.local/share/gnome-shell/extensions/

systemctl --user daemon-reload
systemctl --user enable --now wisp.service
gnome-extensions enable wisp@saqr   # then restart GNOME Shell (Alt+F2 → r on X11, or re-login)
```

### Run

Launch **Wisp** from your app grid or run `wisp-rune`. The tray icon requires
an AppIndicator extension on GNOME. Closing the window keeps Wisp in the tray
when a tray host is present; Settings → General has a **Launch at login**
toggle.

### Verifying the install

```bash
systemctl --user status wisp.service
journalctl --user -u wisp.service -f
sqlite3 ~/.local/share/wisp/activity.db \
  "SELECT detail, datetime(start_time,'unixepoch') FROM activity_logs WHERE event_type='system' ORDER BY id DESC LIMIT 10;"
```

## How tracking works

- **Polling loop** — every second, the current foreground window is read from
  the GNOME Shell extension and stored with start/end times. Idle gaps become
  `sleep` rows.
- **Media** — the media title is looked up from the player over MPRIS and
  attached to the app rows; content type (`watching` vs `listening`) comes
  from the mime type.
- **Files** — watched folders are monitored with a 3-second debounce, so a
  burst of save events collapses into one row.
- **Sessions** — logind provides lock/unlock/shutdown; boot/login are detected
  from system uptime.

## Privacy

- Everything runs locally; the app never phones home. No analytics SDK, no
  network calls (the D-Bus and UI channels are local).
- The database is plain SQLite — you can inspect or delete it at any time.

## License

[MIT](LICENSE) — © 2026 Sayed Saqr. Free to use, modify and redistribute.

## Documentation & support

- `wisp-rune/README.md` — Rune frontend build, snapshots and design notes.
- `docs/RELEASE.md` — build, release assets and user-level install details.
- `DESIGN.md`, `PRODUCT.md` — design and product notes.
- File an issue on GitHub for bugs or feature requests.
