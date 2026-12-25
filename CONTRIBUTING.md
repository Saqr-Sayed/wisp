# Contributing

Thanks for your interest in Wisp. This is a small, focused project — please
open an issue or start a discussion before sending a pull request for a new
feature, so we agree on the direction first. Bugs and small fixes are welcome
directly.

## Project layout

- `wisp-core/` — shared tracking logic + SQLite database
- `wisp-daemon/` — Linux D-Bus service (GNOME)
- `wisp-rune/` — native Rune desktop frontend (Wisp Nocturne identity)
- `packaging/` — desktop entry, icons, systemd unit and GNOME extension

## Setup

```sh
rustup toolchain install 1.99.1   # pinned in rust-toolchain.toml
cargo build -p wisp-rune -p wisp-daemon
cargo run -p wisp-rune
```

No Node.js or GTK/WebKit development packages are needed.

## Testing

```sh
cargo test -p wisp-core
cargo test -p wisp-rune
```

Headless snapshots for visual checks:

```sh
cargo run -p wisp-rune -- --snap /tmp/wisp-overview.png --scene overview --size 1400x900
```

## Pull requests

- Keep changes small and focused; one feature per PR.
- Run `cargo fmt` and `cargo clippy` on your changes.
- Update `docs/RELEASE.md` and the README if the build/install changes.

## Releases

Releases are tagged `v1`, `v2`, … (package versions keep semver). Build the
Rune and daemon release binaries and package them as described in
`docs/RELEASE.md`.
