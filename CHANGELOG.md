# Changelog

All notable changes to **Intip** are documented in this file.

## [1.4.1] - 2026-12-07

### Added
- **Live IHSG (`^JKSE`) Closed Notch Option** ([`app/src/services/market.rs`](app/src/services/market.rs), [`app/src/settings_ui.rs`](app/src/settings_ui.rs), [`app/src/render.rs`](app/src/render.rs)):
  - Added **Default view** (`Clock` | `IHSG` | `Both`) under **Settings → General → Notch** (`idle_notch_view`).
  - Polls Yahoo Finance v8 (`^JKSE`) in the background via WinHTTP on startup, setting switch, and 1-minute ticks, morphing the closed pill width smoothly (`160×34` ↔ `210×34` ↔ `264×34`).

## [1.4.0] - 2026-12-06

### Highlights
- **100% Free Feature Parity**: Every notch page, widget, style, shortcut, and AI productivity mode is completely free with zero premium paywalls or license locks.
- **Microsoft Notes Integration & Split To-Do View**: Integrated Microsoft OneNote (`OneNote.Application` COM) and Microsoft Sticky Notes (`plum.sqlite` via built-in `winsqlite3.dll`) inside a smooth 4D spring-morphed Split To-Do + Notes workspace (`396×172` ↔ `644×252` DIP).
- **4D Critically Damped Motion & GPU UI Engine**: Native `Windows.UI.Composition` + Direct2D/DirectWrite pipeline with 480 Hz substep spring physics and display-refresh pacing verified up to 165 Hz (`0` dropped frames).

### Added

#### Microsoft Notes & Split To-Do Workspace
- **Dual Microsoft Notes Connectors** ([`app/src/services/notes.rs`](app/src/services/notes.rs)):
  - **Microsoft OneNote (`OneNote.Application` COM)**: Reads pages from Quick Notes/sections, creates/updates page XML cleanly via UTF-8 Base64/CDATA payloads, deletes pages, and launches deep-link URIs (`onenote:`) directly into the native OneNote app.
  - **Microsoft Sticky Notes (`plum.sqlite`)**: Reads, creates, updates, and soft-deletes notes directly via dynamic FFI to Windows built-in `winsqlite3.dll`, with automatic `\id=<guid>` markup parsing/formatting and theme color mapping (`ms-stickynotes:`).
  - **Auto-Detection & Lossless Sync**: Resolves Sticky Notes / OneNote / Local automatically, merges remote updates via `merge_synced_notes` without losing local pins, colors, or offline drafts, and runs all sync/push calls off the UI thread.
- **Split To-Do List + Notes UI** ([`app/src/ui/pages/todo.rs`](app/src/ui/pages/todo.rs), [`app/src/notch/geometry.rs`](app/src/notch/geometry.rs)):
  - Quick-morph **Notes** circular trigger beside the Calendar button on compact To-Do (`396×172`) plus 1-click `< Tasks` and `Calendar` switching in the expanded `644×252` header (`ExpandedKind::TodoNotes`).
  - **Left Pane (`Tasks`)**: Interactive daily checklist, completion badge, inline `+ Add Task`, and pagination.
  - **Right Pane (`Microsoft Notes`)**: Master-detail layout with 5 Sticky Notes color accents (`Yellow`, `Green`, `Blue`, `Pink`, `Purple`), pin indicator, provider status pill, `+ New`, manual `Sync`, `MS App` launch, **Pin**, **Copy**, **Promote Note → To-Do Task**, and **Delete** controls.
  - **Keyboard-First Editing**: Automatic auto-collapse protection (`CollapseOwnership::notes_editing`), inline `|` focus carets, `Tab` (switch title/body), `Enter`, `Ctrl+V` paste, `Ctrl+S` save & sync, and `Esc` save & unfocus.
- **Settings Controls** ([`app/src/settings_ui.rs`](app/src/settings_ui.rs)): Added the **Microsoft Notes** configuration section under **To-do** (`Sync source`: `Auto` / `OneNote` / `Sticky` / `Local` + `Auto-sync Microsoft Notes` toggle).

#### All 10 Free Notch Pages & Assistant Tools
- **Ask Intip (`Ask | Summarize | Translate`)** ([`app/src/ui/pages/tools.rs`](app/src/ui/pages/tools.rs), [`app/src/services/ai.rs`](app/src/services/ai.rs), [`app/src/services/security.rs`](app/src/services/security.rs)):
  - Unified `560×276` DIP overlay (`Ctrl+Alt+Space`) with instant offline math, unit conversions, and live FX currency evaluation (`fx.rs`).
  - Built-in instant offline 3-bullet extractive summarizer + optional Gemini synthesis and Clipboard `Paste`.
  - 27-language side-by-side translator with auto-detect, language picker search, swap, and `Ctrl+Z` / `Ctrl+Shift+Z` undo/redo.
  - Gemini API keys stored locally with Windows DPAPI encryption in `ai.key` (never saved in plaintext inside `state.json`).
- **Smart Screen OCR** ([`app/src/services/ocr.rs`](app/src/services/ocr.rs)): Native WinRT `OcrEngine` area snip (`Ctrl+Alt+T`) copying recognized text straight to clipboard with interactive `PopupCard` follow-up actions.
- **Music & Live Synced Lyrics** ([`app/src/ui/pages/music.rs`](app/src/ui/pages/music.rs), [`app/src/services/lyrics.rs`](app/src/services/lyrics.rs)): WinRT SMTC playback controls, seek scrubber, dominant album-art ambient glow, inline volume slider/mute, LRCLIB synced lyrics split view (`396×172` ↔ `520×172`), vertical `lyric_scroll_spring` line transitions, and adaptive lyrics compact pill width.
- **Widgets & Today** ([`app/src/ui/pages/widgets.rs`](app/src/ui/pages/widgets.rs), [`app/src/ui/pages/today.rs`](app/src/ui/pages/today.rs)): Dual customizable left/right widget slots featuring 9 free widgets (`This week`, `Next prayer`, `Water`, `Focus today` 7-day sparkline, `World clock` across 19 cities, `Moon` phase, `Countdown`, `Battery`, and `Weather` from MET Norway).
- **Prayer Times, Calendar, Pomodoro, Water & Shelf** ([`app/src/services/prayer.rs`](app/src/services/prayer.rs), [`app/src/services/ical.rs`](app/src/services/ical.rs), [`app/src/platform/ole_dnd.rs`](app/src/platform/ole_dnd.rs)):
  - Worldwide solar prayer times across 15 calculation methods and 84 cities, auto-location via WinRT `Geolocator`, per-prayer minute shifts, exact/10-minute-early notifications, and optional media auto-pause.
  - Week/Month Calendar and `.ics` sync with RRULE (`DAILY`, `WEEKLY`, `MONTHLY`, `YEARLY`) and `EXDATE` expansion.
  - Pomodoro timer with Focus/Short/Long rounds and `PlaySoundW` reminder chimes.
  - Water bottle hydration tracker with animated fill, refill reminders, and snoozeable `310×60` interactive `PopupCard`s.
  - Native Windows OLE drag-and-drop File Shelf plus persistent pinned Clipboard history.

#### UI Motion, Architecture & Tooling
- **4D Spring & Gesture Engine** ([`app/src/anim/spring.rs`](app/src/anim/spring.rs), [`app/src/notch/state.rs`](app/src/notch/state.rs)): Critically damped 480 Hz substepped width/height/radius/ear springs (`OPEN`, `CLOSE`, `SNAP`), horizontal page slide transitions, trackpad scrub with rubber-band edge resistance, hover page-icon dock expansion (`NAV_EXTRA_H`), and Windows reduced-motion snap handling.
- **Visual Styles & Multi-Monitor Precision** ([`app/src/platform/compositor.rs`](app/src/platform/compositor.rs), [`app/src/platform/window.rs`](app/src/platform/window.rs)): `Classic` (concave top ears) and `Floating` (`8 DIP` detached pill), `Obsidian` / `Frosted Glass` (`HostBackdropBrush`) / `Midnight` / `Warm Slate` themes, animated 5-bar equalizer, living companion mascot (`Classic`, `Cat`, `Ghost`), fullscreen auto-hide, multi-monitor picker with primary fallback, and mixed-DPI scaling (`Auto`, `100%`, `115%`, `130%`, `150%`).
- **Diagnostics, Deterministic Snapshots & CI/Release**:
  - CLI modes `--settings`, `--screenshot <out.png> --state <state> [--style classic|floating]`, `--perf-log <csv>`, and 60 fps Direct2D showcase recorder `--record-demo <mp4> [--ffmpeg <path>]` ([`app/src/demo_video.rs`](app/src/demo_video.rs)).
  - GitHub Actions workflows for Windows testing/builds ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) and tagged releases ([`.github/workflows/release.yml`](.github/workflows/release.yml)).

### Changed
- Bumped crate and Settings UI version from `1.3.1` to `1.4.0` and updated [`README.md`](README.md).
- Upgraded `NotchStateMachine`, Direct2D resource lifecycle (`OffscreenFrameRenderer`, layer mask cleanup in `with_notch_clip`), and Windows 10/11 icon resolution (`Segoe Fluent Icons` with `Segoe MDL2 Assets` fallback).
- Standardized standalone zero-dependency Rust architecture (`windows = "0.58"` / `windows-core = "0.58"` only) with updated standalone binary [`dist/Intip.exe`](dist/Intip.exe).

### Verified
- `cargo test` & `cargo test --locked`: **68 passed; 0 failed; 0 ignored**.
- `cargo build --release --locked`: clean release build with zero warnings.
- Live 165 Hz DirectComposition frame pacing (`tools/perf_report.py`): `995` animated frames, `6.06 ms` mean `dt`, `6.82 ms` p99 (`<= 7.58 ms`), `0` frames > 1.5x or 2.0x period.

---

## [1.0.0] - Initial Sprint Baseline
- Initial open-source Win32 + `Windows.UI.Composition` + Direct2D living notch foundation for Windows 10/11.
