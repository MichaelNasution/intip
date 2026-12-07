# Intip v1.4.1 — Live IHSG Notch + Microsoft Notes Split View

**Intip v1.4.1** adds a live **IHSG (`^JKSE`)** market ticker option to the closed notch alongside the **100% Free** living notch and **Microsoft OneNote & Sticky Notes** Split To-Do workspace from v1.4.0.

---

## What's New in v1.4.1
- **Live IHSG (`^JKSE`) Closed Notch**: Choose **Clock**, **IHSG**, or **Both** under **Settings → General → Notch → Default view** (`160×34` / `210×34` / `264×34` spring-morphed pill with live price, signed `%` change, and 1-minute background updates).

---

## Included from v1.4.0

### Microsoft Notes Integration & Split To-Do List (`644×252` DIP Morph)
- **Split To-Do + Notes Workspace**: Tap the yellow **Notes** button beside Calendar in To-Do to smoothly spring-morph (`396×172` → `644×252` DIP) into side-by-side **Tasks** + **Microsoft Notes**, or switch 1-click between **Notes** and **Calendar**.
- **Native Microsoft Notes Connectors** (zero extra crates):
  - **Microsoft OneNote (`OneNote.Application` COM)**: Syncs pages from Quick Notes/sections, pushes edits directly (`CreateNewPage` / `UpdatePageContent`), supports deletion, and opens pages straight in OneNote via `onenote:` deep links.
  - **Microsoft Sticky Notes (`plum.sqlite`)**: Direct native SQLite integration via Windows built-in `winsqlite3.dll`, parsing/formatting `\id=...` markup, Sticky Notes color themes, soft-deletes, and `ms-stickynotes:` launch.
  - **Lossless Sync & Local Fallback**: Preserves pins, custom card colors, and offline drafts when merging synced Microsoft notes.
- **Fast Productivity Workflow**:
  - Master-detail note list + tinted inline editor with 5 Sticky Notes colors (`Yellow`, `Green`, `Blue`, `Pink`, `Purple`).
  - One-click **Pin**, **Copy**, **Promote Note → To-Do Task**, and **Delete** controls.
  - Keyboard shortcuts while editing: `Tab` switches Title/Body, `Enter` confirms/adds line, `Ctrl+V` pastes, `Ctrl+S` saves & syncs to Microsoft Notes, `Esc` saves & unfocuses.
  - Configure sync source (`Auto`, `OneNote`, `Sticky`, `Local`) and auto-sync in **Settings → To-do**.

### All 10 Notch Pages & Pro Features — 100% Free
- **Music & Lyrics**: WinRT SMTC playback controls, seek scrubber, album-art ambient glow, live animated equalizer, volume popover/mute, LRCLIB synced lyrics split view (`520×172`), and adaptive compact lyrics pill.
- **Ask Intip (`Ask | Summarize | Translate`)**: Instant offline math/units/live FX, offline 3-bullet extractive summarizer, 27-language translator with undo/redo, Windows DPAPI-encrypted optional Gemini key, and WinRT **Smart OCR** (`Ctrl+Alt+T`).
- **Widgets & Today**: 9 dual-slot widgets (`Weather` via MET Norway, `Focus today` 7-day sparkline, `Next prayer`, `World clock`, `Moon`, `Countdown`, `Battery`, `Water`, `This week`) plus live Windows notifications (`UserNotificationListener`).
- **Calendar, Prayer, Pomodoro, Water & Shelf**: iCal `.ics` recurring event sync, 15 Prayer calculation methods + 84 cities + WinRT auto-location, Pomodoro round tracker, Water bottle fill tracker & `310×60` interactive toast cards, and native OLE drag-and-drop File Shelf + pinned Clipboard history.
- **Customizable Styles & Display**: `Classic` (concave top ears) and `Floating` (`8 DIP` pill), 4 themes (including `HostBackdropBrush` Frosted Glass), living mascot, fullscreen auto-hide, multi-monitor & mixed-DPI scaling (`Auto` to `150%`).

---

## Verification & Binary Details
- **Unit & Integration Tests**: `cargo test --locked` — **68 passed, 0 failed** (including `winsqlite3.dll` SQLite CRUD, OneNote XML round-trip, Sticky Notes markup, sync merge, and UI hit layout checks).
- **Live 165 Hz Frame Pacing**: Verified `995` animated frames via `tools/perf_report.py` (`6.06 ms` mean `dt`, `6.82 ms` p99, `0` dropped frames).
- **Standalone Windows Binary (`Intip-win-x64.exe` / `dist/Intip.exe`)**:
  - Size: `1,346,048` bytes (zero runtime dependencies)
  - SHA-256: `D07709F639FF3861A5479ADECD40C2CBC9D2639F743C72C5570D040F2A3A6DF3`

## Quick Start & Shortcuts
- Download `Intip-win-x64.exe` (or run `cargo run --release` inside `app/`) on **Windows 10 / Windows 11**.
- Hover the top notch to expand, or click the bottom-bar settings icon (or tray icon) to open the 15-tab **Settings** window.
- **`Ctrl + Alt + Space`** — Open **Ask Intip** (`Ask | Summarize | Translate`)
- **`Ctrl + Alt + T`** — Trigger **Smart OCR** screen snip

Full changelog: [`CHANGELOG.md`](CHANGELOG.md).
