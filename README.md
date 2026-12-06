# Intip

A fast, 100% free and open-source living notch for **Windows 10 and Windows 11**, written in native Rust using `Windows.UI.Composition`, Direct2D, DirectWrite, and WinRT — with **zero external crates** beyond `windows = "0.58"` / `windows-core = "0.58"` and **zero premium locks or license keys**.

![Intip Preview](docs/preview.png)

## Features (All Unlocked & Free)

Every notch page, customization style, widget, and assistant mode is free out of the box and can be reordered or toggled in **Settings -> Pages**:

- **Music & Live Lyrics**: WinRT SMTC playback controls (`Prev`, `Play/Pause`, `Next`), interactive seek scrubber, album-art ambient glow, equalizer bars, inline system volume slider/mute, and real-time LRCLIB synced lyrics with smooth spring line transitions and adaptive compact pill sizing.
- **Ask Intip (`Ask | Summarize | Translate`)**:
  - **Ask**: instant offline math, unit conversions, and live FX currency evaluations, plus multi-turn AI chat via your own free Gemini API key (encrypted locally with Windows DPAPI).
  - **Summarize**: 100% free instant extractive bullet summarization (plus optional Gemini enhancement) with one-click Clipboard Paste.
  - **Translate**: 27-language side-by-side translator with auto-detect, undo/redo, and MyMemory / Gemini support.
- **Widgets (9 Included, Dual Slots)**: `Weather` (MET Norway temperature + next-6h forecast), `Focus today` (7-day sparkline), `Next prayer`, `World clock` (19 cities), `Moon` phase, `Countdown`, `Battery`, `Water`, and `This week`.
- **Today & iCal Calendar**: daily greeting, schedule summary, live Windows notifications (`UserNotificationListener`), Week/Month calendar views, and `.ics` calendar sync (including recurring events).
- **Prayer Times**: offline solar calculation across 15 methods and 84 cities (plus auto-location via WinRT `Geolocator`), custom minute shifts, exact/10-min-early alerts, and optional media pause.
- **Pomodoro Focus Timer**: configurable Focus / Short / Long intervals, 4-round session cycle strip, chime alerts (`PlaySoundW`), and daily focus tracking.
- **Water Tracker**: animated water bottle fill, configurable sip/bottle sizes, active hours window, and snoozeable popup cards.
- **To-Do List, Calendar & Microsoft Notes Split View**: quick task entry (`Title`, optional `HH:MM-HH:MM` time, `Daily` recurrence), pagination, 4–6 week calendar drawer, and a 4D spring-morphed Split To-Do + Notes workspace (`396×172` ↔ `644×252` DIP) integrated with **Microsoft OneNote** (COM `OneNote.Application`) and **Microsoft Sticky Notes** (`plum.sqlite` via `winsqlite3.dll`), featuring colored note cards, pin/copy/promote-to-task actions, inline editing (`Tab`, `Ctrl+S`, `Ctrl+V`, `Esc`), and one-click deep linking to the native Microsoft Notes app.
- **File Shelf & Clipboard**: native OLE drag-and-drop intake & drag-out to Explorer/apps, plus persistent pinned/recent clipboard history.
- **Global Shortcuts & HUDs**:
  - `Ctrl + Alt + Space`: open Ask Intip overlay
  - `Ctrl + Alt + T`: Smart OCR screen snip (native WinRT `OcrEngine`)
  - Non-intrusive Volume, Brightness, Caps Lock, Input Language HUDs and interactive toast popups.
- **Styles & Display Control**: `Classic` (concave top ears) & `Floating` styles, 4 themes (`Obsidian`, `Frosted Glass` via `HostBackdropBrush`, `Midnight`, `Warm Slate`), scales (`Auto`, `100%`, `115%`, `130%`, `150%`), minimal pill mode, living status ring & companion mascot, fullscreen auto-hide, multi-monitor picker with unplug fallback, mixed-DPI alignment, and automatic Windows reduced-motion support.

## Requirements

- **Windows 10 or Windows 11** (64-bit) — automatically selects `Segoe Fluent Icons` on Windows 11 with clean `Segoe MDL2 Assets` fallback on Windows 10.
- To build from source: [Rust toolchain](https://rustup.rs/) (`stable` MSVC or GNU x86_64 target, edition 2021).

## Running & Building from Source

```powershell
git clone https://github.com/MichaelNasution/intip.git
cd intip\app

# Run tests
cargo test

# Run locally
cargo run --release

# Open Settings directly
cargo run --release -- --settings
```

The standalone executable is produced at `app\target\release\intip.exe` (zero runtime dependencies).

### Useful CLI Flags

- `--settings`: opens the Settings window on launch.
- `--screenshot <out.png> --state <state> [--style classic|floating]`: renders deterministic offscreen PNG snapshots (`closed`, `minimal`, `media`, `lyrics`, `expanded`, `shelf`, `todo`, `todo-calendar`, `todo-notes`, `todo-notes-edit`, `pomodoro`, `water`, `widgets`, `today`, `prayer`, `ask`, `ask-summarize`, `ask-translate`, `popup-water`, `popup-ocr`, `settings-general`, `settings-widgets`, `settings-todo`, `settings-prayer`, `settings-ask`, `settings-about`).
- `--perf-log <perf.csv>`: records spring animation timing metrics during live sessions.
- `--record-demo <out.mp4> [--ffmpeg <path>]`: renders a 60 fps Direct2D showcase video of the live notch state machine and Settings UI.

## Project Structure

```text
intip/
├── app/
│   ├── Cargo.toml            # Zero external crates beyond windows = "0.58"
│   └── src/
│       ├── main.rs           # Win32 window loop, timers, hotkeys, message handlers
│       ├── model.rs          # AppState, geometry/spring constants, stdlib JSON persistence
│       ├── anim/             # Critically damped 480 Hz substep springs
│       ├── notch/            # State machine & concave-ear geometry
│       ├── platform/         # Direct2D/D3D11/DirectWrite, Composition, FrameClock, OLE DnD
│       ├── services/         # Media SMTC, LRCLIB, Microsoft Notes, OCR, Gemini/Translate/Summarize, Prayer, Weather, iCal, FX
│       ├── settings_ui.rs    # Borderless 15-tab Settings window
│       ├── demo_video.rs     # 60 fps GPU Direct2D showcase recorder
│       └── ui/               # Theme tokens, vector icons, mascot, and 10 notch pages
├── docs/                     # Design system, animation & interaction specs
├── .github/workflows/        # ci.yml (Windows test+build) & release.yml (GitHub Release on tags)
├── CHANGELOG.md              # Full categorized changelog across versions
├── RELEASE_NOTES.md          # Release notes published on GitHub Releases
├── CONTRIBUTING.md           # Contribution guide
└── LICENSE                   # MIT License
```

## Contributing

Contributions are welcome via Pull Requests! See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Released under the [MIT License](LICENSE).
