# NotchFlow Mechanics & Layout Specification

Derived from static inspection of the installed target application (`nusa.exe` v1.3.1.0, Microsoft Store package `citoxstd.Nusa`) and `Nusa Installer.exe` (Microsoft Store bootstrapper `StoreInstaller`). Every feature — including Pro-tier features — is unlocked free with zero paywalls.

## 1. Core Architectural Principle ("Quiet by Design")
- **Separate Settings Window** (`--settings`, string offset `0x13d3f4` in `nusa.exe`): All configuration, customization, page visibility/ordering, durations, goals, calendar URLs, and prayer locations live in a dedicated Settings window, NOT crammed into the notch.
- **Minimalist Single-Page Notch**: The expanded notch displays **one page at a time**, navigated via subtle bottom **Page Dots** (with optional page icons on dot hover, string `0x13a748`: `"Page icons / Show page icons when you hover the page dots"`).
- **Selective Page Visibility ("IN YOUR NOTCH" vs "HIDDEN")** (string `0x146030`): Not all features are displayed at once. Users choose which pages appear in the notch and in what order (`0x13a558`: `"Pages / Your notch shows these pages in order. Drag to rearrange."`).

## 2. Default Active vs Optional Hidden Pages
- **Active by default (clean core)**: `Music`, `Pomodoro`, `Water`, `To-Do`, `Shelf`
- **Optional (hidden by default, toggleable in Settings -> Pages, 100% free)**: `Today`, `Widgets`, `Calendar`, `Prayer`, `Tools`
- **Instant global overlays**:
  - `Ctrl + Alt + Space` (`0x13ae90`): Quick Ask / Math / Currency / Unit / Translate bar
  - `Ctrl + Alt + T` (`0x13bd90`): Smart Screen OCR snip (`Select any area and Nusa copies its text`)

## 3. Extracted Rules, Constants & Options (from `nusa.exe` v1.3.1.0)
| Feature | Setting / Value | Source |
|---|---|---|
| Notch Styles | `Classic` (Joined to the top edge), `Floating` (Floats just below the top edge) | `nusa.exe` @ `0x145d18`, `0x145d6a` |
| Notch Size Scales | `Auto`, `100%`, `115%`, `130%`, `150%` | `nusa.exe` @ `0x13a100` |
| Minimal Notch | Smaller pill when nothing is playing | `nusa.exe` @ `0x13a117` |
| Open Trigger | `Hover` or `Click` | `nusa.exe` @ `0x13a720` |
| Animation Speed | `Normal`, `Fast` (+ optional motion blur) | `nusa.exe` @ `0x13a790` |
| Compact Status Ring | `No ring`, `Today's water`, `Tasks done today`, `Battery on laptops` | `nusa.exe` @ `0x145ce5` |
| Frosted Glass | Frosted glass behind open notch + Glass tint | `nusa.exe` @ `0x13a5f8` |
| Synced Lyrics | LRCLIB (`lrclib.net`), timing offset: `Off`, `0.3 s`, `0.6 s`, `1 s` | `nusa.exe` @ `0x13a820` |
| Widgets Page | 2 slots (`Left`, `Right`): `Weather`, `This week`, `Next prayer`, `Focus today`, `World clock`, `Moon`, `Countdown` | `nusa.exe` @ `0x13ad68`, `0x145d18` |
| Weather Source | MET Norway (`api.met.no/weatherapi/locationforecast/2.0/compact`) | `nusa.exe` @ `0x13c900` |
| Currency Source | ExchangeRate-API (`open.er-api.com/v6/latest/USD`) | `nusa.exe` @ `0x13d500` |
| Water Plan Goals | `1.5 L`, `2.0 L`, `2.5 L`, `3.0 L` (with bottle size & active hours) | `nusa.exe` @ `0x13b782` |
| Pomodoro Durations | Configurable `Focus`, `Short break`, `Long break` (defaults 25 / 5 / 15 min) | `nusa.exe` @ `0x13b3a8` |
| To-Do Snooze | `5 min`, `10 min`, `15 min` | `nusa.exe` @ `0x13b150` |
| Calendar Options | Week starts `Sunday` / `Monday`, Default view `Month` / `Week`, Google Calendar iCal `.ics` sync | `nusa.exe` @ `0x13b1f0` |
| Prayer Times | Offline solar math, `At prayer time`, `10 minutes before`, Sound, Pause media at prayer time | `nusa.exe` @ `0x13b820` |
| Shelf & Clipboard | Start with empty shelf option; Clipboard history up to `50` items (free), Remember after restart | `nusa.exe` @ `0x13bb10` |
| HUD & Popups | Indicators: Volume, Brightness, Caps Lock, Input language; Popups: Battery, Wi-Fi, Bluetooth | `nusa.exe` @ `0x13be20` |
| Fullscreen Auto-Hide | Hide in full screen (games, videos, slides) | `nusa.exe` @ `0x13a400` |

## 4. Estimated Visual Dimensions (Marked Estimated)
Exact pixel geometry was not extracted from compiled Rust layout math, so clean Nusa-proportioned values were chosen:
- Compact pill (normal): `256 x 34` DIP (estimated)
- Compact pill (minimal, idle): `184 x 28` DIP (estimated)
- Expanded notch shell: `500 x 214` DIP at 100% scale (estimated)
- Classic corner radius: `0, 0, 24, 24`; Floating corner radius: `22` (estimated)
- Hover collapse delay: `360 ms` (estimated)
