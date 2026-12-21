# mqttc

[简体中文](README.md) | English

A lightweight, cross-platform MQTT debugging client for Windows, Linux and macOS.

<p align="center">
  <img src="docs/assets/screenshot-iced.png" width="49%" alt="mqttc session page">
  <img src="docs/assets/screenshot-settings.png" width="49%" alt="mqttc settings page">
</p>

## Download

Get the latest build from [Releases](https://github.com/GordonWen/mqttc/releases/latest):

| Platform | File | Notes |
|---|---|---|
| Windows 10/11 x64 | `mqttc-v1.6.0-windows-x64.zip` | Unzip and run `mqttc.exe` |
| Linux x64 | `mqttc-v1.6.0-linux-x64.tar.gz` | Run `mqttc` after extracting; optional `./install.sh` registers the desktop icon |
| macOS 11+ | `mqttc-v1.6.0-macos-universal.zip` | Universal (Apple Silicon + Intel); unsigned |

`mqttc.json` and exported `logs/` live next to the executable. Nothing is written to the
registry or the user profile, so the whole folder can travel on a USB stick. Passwords are
stored as-is in the local `mqttc.json`, which is plain text and is copied along with the
folder, so keep it safe.

The macOS build is unsigned. On first launch, right-click `mqttc.app` → Open, or run:

```bash
xattr -dr com.apple.quarantine mqttc.app
```

Linux needs glibc 2.35+ and libxkbcommon, on Wayland or X11. The desktop icon ships
inside the archive: `mqttc/install.sh` copies the program to `~/.local` and registers a
menu entry with the full 16–512px hicolor icon set; `PREFIX=/usr/local sudo ./install.sh`
installs system-wide and `./install.sh --uninstall` removes it. Without the script the
extracted binary still runs, but the desktop shell has no icon or menu entry to match.

## Features

- Multi-connection management: add / edit / delete / switch, with an independent session
  per connection
- MQTT 3.1.1 and 5.0; QoS 0/1/2, Clean Session, Keep Alive, connect timeout, Last Will
- TLS: system roots, custom CA (trust that CA only), client certificate / private key,
  skip certificate verification
- Session tabs: Logs / Subscriptions / Auto-reply / Publish presets, all scoped to the
  current connection
- Subscriptions: `+` / `#` wildcards, per-QoS subscribe, QoS shown in the list; click a
  subscription to filter logs by topic, and clear the filter chip to show everything again
- Publish: convert between Text / JSON / Base64 / Hex, pretty-print JSON, QoS and retain
  flag; long text wraps, a scrollbar appears once it exceeds four lines, Ctrl+Enter
  publishes and Enter inserts a newline
- Timed publish: 1–3600 s interval
- Preset sending: send several publish presets with one click; move rows up, down, to the
  top or to the bottom, and the preset bar collapses automatically when names do not fit
- Auto-reply: match by subscribed topic / keyword / payload content; the first matching
  rule in order replies
- Chat-style logs: sent/received bubbles, system events, error hints; bubble width adapts to
  content; the list is virtualized to the viewport so only nearby rows are laid out while the
  full history stays reachable by scrolling; search, type filters, display-format switch,
  auto-scroll, freeze while scrolled up (with a "Jump to latest" banner when new rows arrive),
  export, clear; right-click a bubble to copy its topic or payload, and the detail page
  switches format and copies topic, payload or the whole message; large payload previews
  are truncated and can be expanded up to 16 KB
- The session header shows received / sent counts with a one-click reset; the log buffer can
  pause capture and adjust its history limit in settings; export the current filtered
  results or all records, with the connection name and a millisecond timestamp in the
  filename
- Auto-save logs to files: when enabled, every sent, received and system row is appended to
  `logs/` next to the executable — one file per connection per day
  (`mqttc-<label>-YYYYMMDD.log`, system rows in `mqttc-YYYYMMDD.log`), rolling over to
  `-1`, `-2`, … at 64 MB; independent of the history limit and Pause, built for 7×24 runs.
  The on-screen log buffer is bounded by the history limit; for high-rate send/receive,
  enable auto-save to files under Settings → Logs so the full record is written to disk
  as it arrives
- Overlapping subscriptions log one row: a message matching several subscriptions is shown,
  counted and auto-replied once
- Chinese and English UI; 4 skins: follow system / dark / light / custom
  (15 adjustable color slots)
- 4 UI text sizes that scale the whole window proportionally; frameless window with a
  custom title bar, resize grips and an always-on-top pushpin

## Building from source

A stable Rust toolchain and the platform toolchain are required (the repository tracks
stable; `rust-toolchain.toml` pins no specific version). Release builds only target iced:

```bash
cargo build --release -p mqttc-iced
# Output: target/release/mqttc-iced (mqttc-iced.exe on Windows)
```

Rename the output to `mqttc` (`mqttc.exe` on Windows), place it next to an optional
`mqttc.json`, and run it.

Windows scripts (everything lands in the untracked `dist\`):

```powershell
# Release assets: dist\release\mqttc-v<version>-windows-x64.zip and .sha256
powershell -ExecutionPolicy Bypass -File scripts\release-windows.ps1

# dist\mqttc-iced.exe for benchmark and size runs; add -Size for a release-size build
powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
```

Linux (Ubuntu 22.04+):

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libx11-dev libxcb1-dev libxrandr-dev libxi-dev libxcursor-dev \
  libfontconfig1-dev libfreetype6-dev
cargo build --release -p mqttc-iced
```

macOS (Xcode Command Line Tools):

```bash
cargo build --release -p mqttc-iced
```

Reproduce the CI packaging for Linux / macOS (the version comes from `Cargo.toml` unless
`VERSION=` is set):

```bash
bash scripts/package-unix.sh target/release/mqttc-iced linux-x64           # tar.gz
bash scripts/package-unix.sh target/release/mqttc-iced macos-universal --app  # mqttc.app
```

## Tests

```bash
cargo test -p mqttc-core        # codec, wildcards, filtering, config migration, auto-reply, form clamping
cargo test -p mqttc-iced        # 21 page build smoke tests
cargo test -p mqttc-core --test broker_roundtrip   # end-to-end with embedded rumqttd broker
```

Local integration tests use `tools/test-broker` (embedded rumqttd) and never depend on
public services.

## Release

- Windows builds are produced locally by `scripts/release-windows.ps1` and uploaded;
- Linux x64 and macOS universal builds are produced by
  [`.github/workflows/release.yml`](.github/workflows/release.yml) when a `v*` tag is
  pushed and attached to the same GitHub Release.

Maintainer steps are in [docs/RELEASING.en.md](docs/RELEASING.en.md).

## Layout

```text
core/                mqttc-core: config, MQTT, logs, filtering, i18n, forms and runtime (UI-agnostic)
apps/iced/           Released UI (Iced)
archive/egui/        Archived egui/eframe implementation (not built)
archive/gpui/        Archived GPUI implementation (not built)
tools/test-broker/   Local test broker with embedded rumqttd
tools/bench/         Benchmark scenarios, sampling scripts and fixtures
scripts/             Build, packaging and release scripts
assets/              Icons and attribution
docs/                BENCHMARK / ARCHITECTURE / PARITY / PROTOCOL / RELEASING / release-notes
```

## Why this UI

The release build uses iced with tiny-skia software rendering: no GPU dependency, and no
bundled CJK fonts. Measured on Windows x64 release builds from the v0.2.0 stage (median of
3 independent processes; see the [benchmark report](docs/BENCHMARK.en.md)):

| Scenario | Working set | Comparison |
|---|---|---|
| Startup, idle | 28.8 MB | 32.2 MB for the author's earlier Slint build |
| Connected + 200 log entries | 30.8 MB | Slint 38.4 MB / egui 107.9 MB (historical comparison) |
| Streaming receive at 10 msg/s | 30.8 MB | — |
| Timed publish at 1 Hz | 31.2 MB | — |

- Roughly a 6 MB exe and a 2.8 MB portable zip (take current sizes from the Release assets)
- Idle CPU near 0%; at most 0.03% while receiving 10 msg/s (normalized to 16 logical cores)
- 200 log lines per connection by default, adjustable up to 2000 in settings; each
  connection also has a separate 16 MB byte budget

All implementations share the same UI-agnostic `mqttc-core` (configuration, MQTT, logs,
filtering, i18n, runtime). Only iced is maintained for release; the egui / gpui
implementations used for the early comparison are archived under `archive/` and are not built:

| App | UI framework | Rendering | Working set | exe | Status |
|---|---|---|---|---|---|
| `mqttc-iced` | Iced 0.14 | tiny-skia software | 28.8–31.2 MB | ≈6 MB | **Released** |
| `mqttc-egui` | egui / eframe 0.37 | OpenGL | 96–111 MB | 8.22 MB | Archived (`archive/egui`) |
| `mqttc-gpui` | GPUI 0.2.2 | Direct3D 11 | 47–49 MB | 9.38 MB | Archived (`archive/gpui`) |

The memory and size figures above are the v0.2.0-stage side-by-side measurements, kept as a
historical comparison.

GPUI differences are documented in [docs/PARITY.en.md](docs/PARITY.en.md); architecture,
build and test details for each implementation are in
[docs/ARCHITECTURE.en.md](docs/ARCHITECTURE.en.md); protocol validation, acknowledgement
states and manual ACK are in [docs/PROTOCOL.en.md](docs/PROTOCOL.en.md); full comparison
data is in [docs/BENCHMARK.en.md](docs/BENCHMARK.en.md).

## License

MIT. Icon asset sources are listed in [assets/NOTICE.md](assets/NOTICE.md).
