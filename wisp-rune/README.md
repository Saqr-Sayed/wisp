# wisp-rune

Native [Rune](https://github.com/anomalyco/rune) frontend for Wisp. It talks to the
daemon over D-Bus (`com.saqr.wisp.Daemon`) and falls back to the local SQLite
database, sharing the aggregation logic with the GTK port (`src/logic/`).

The "Wisp Nocturne" identity leads with a near-black plum canvas, luminous rose
and apricot/mint/periwinkle accents, a side rail, and a radial time breakdown.
Cairo is embedded for Arabic/Latin text; the default language is Arabic (RTL),
with dark/light/system themes and English in Settings.

Desktop integration: a system tray icon (Show Wisp / Quit, closes to tray when a
tray host is present; GNOME needs an AppIndicator extension), over-limit desktop
notifications throttled to once per 10 minutes per limit, and a Launch at login
toggle in Settings.

## Build and run

Rune requires Rust 1.99.1 (pinned in the workspace `rust-toolchain.toml`).

```bash
cargo run -p wisp-rune
cargo test -p wisp-rune
```

Linux runtime libraries for the window: `libxkbcommon0`, `libwayland-client0`
(plus a Vulkan driver or the CPU fallback).

## Headless snapshots

```bash
cargo run -p wisp-rune -- --snap /tmp/wisp-overview.png --scene overview --size 1400x900
```

Scenes: `overview`, `overview-week`, `overview-month`, `analysis`,
`analysis-content`, `timeline`, `settings`, `english`, `dark`, `light`.
