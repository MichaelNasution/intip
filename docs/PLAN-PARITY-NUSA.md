# Plan: Refactor Full Parity Tech Stack & UI Nusa untuk Intip (Windows 11, Native Rust, Zero Extra Crates)

## Goal Description

Menyamakan **tech stack**, **arsitektur rendering**, **integrasi sistem Windows**, **kehalusan animasi**, dan **tampilan UI** aplikasi **Intip** agar 100% setara dengan **Nusa v1.3.1.0** sebagai fondasi baseline yang bersih, cepat, dan gratis (open source), sebelum kita mengembangkan fitur yang melampaui Nusa di tahap berikutnya.

Berdasarkan bedah binary `nusa.exe` v1.3.1.0 dan analisis langsung video referensi `reference/nusa/2026-12-01 23-16-03.mp4` (`reference/nusa/TOKENS.md`), Nusa memiliki karakteristik inti berikut:
- **Zero external crates selain `windows` 0.58:** tidak memakai `serde`, `serde_json`, ataupun `chrono`. Seluruh JSON/config parser, format waktu/tanggal (Win32 `GetLocalTime` + kalender Julian/solar), dan modul jaringan memakai Rust `std` + Win32/WinRT API.
- **Standalone `.exe` (Windows 11):** Direct3D 11 + Direct2D + DirectWrite (`Segoe UI`) + `Windows.UI.Composition` (`DesktopWindowTarget`, `HostBackdropBrush`, `CompositionPathGeometry` untuk sudut telinga cekung Classic, `RoundedRectangleGeometry` untuk Floating) + `DirectComposition` + `WIC`.
- **Integrasi Native Windows:** WinRT `GlobalSystemMediaTransportControlsSessionManager` (media + album art + posisi lagu + scrubber), WinRT `OcrEngine` + `SoftwareBitmap` (OCR lokal tanpa PowerShell), OLE `RegisterDragDrop` + `DoDragDrop` + `SHCreateDataObject` (drag masuk & keluar pada File Shelf), `winmm.dll` (`PlaySoundW`), `Windows.Devices.Geolocation.Geolocator`, `EnumDynamicTimeZoneInformation` (World Clock akurat DST), serta HTTP client ke `lrclib.net`, `api.met.no`, `api.frankfurter.app`, `open.er-api.com`, dan iCal `.ics`.

### Temuan Krusial dari Video Referensi Nusa (`reference/nusa/frames/crops/`)
Dari inspeksi pixel frame video `2026-12-01 23-16-03.mp4`, ditemukan detail visual penting yang belum ada di Intip saat ini:
1. **Classic Notch memiliki sudut cekung di atas ("concave top ears"):** tepi kiri-kanan atas melengkung keluar memakai `CompositionPathGeometry` (`ID2D1PathGeometry`), bukan sekadar `RoundedRectangleGeometry` yang digeser ke atas `y = -r`.
2. **Lebar Expanded Adaptif:** halaman standar (`Music` tanpa lirik, `Shelf`, `Todo`) berukuran `~396..400 DIP` (`456 px` pada skala `115%`), sedangkan **`Music + Lyrics`** melebar mulus menjadi **`520 DIP`** (`600 px` pada skala `115%`).
3. **Ambient Album Glow & Music Scrubber:** latar Classic murni `#000000`, dan saat musik dengan album art diputar di mode lirik, muncul glow lembut di bagian bawah notch yang mengikuti warna dominan album art; halaman Music menampilkan **scrubber posisi lagu (`00:03 ----o---- -03:35`)** + tombol `[Lyrics]` `|◀◀` `▶/⏸` `▶▶|` `[Volume]`.
4. **Hover Page Dots Bar:** saat kursor menyentuh titik halaman di bawah, dot berubah menjadi kapsul gelap ringkas berisi **tombol ikon saja** (`Music`, `Shelf`, `Todo`, pemisah `|`, `Settings` gear), bukan teks pill lebar.
5. **Settings Window:** window gelap `#1C1C1E` bergaya modern dengan sidebar ikon kotak-membulat berwarna (gaya System Settings) dan kartu preview visual `Classic` vs `Floating`.

## User Review Required

> [!IMPORTANT]
> **Seluruh Keputusan Telah Dikunci:**
> - **Crate Dependencies:** **Zero external crates selain `windows` `0.58`** (`serde`, `serde_json`, `chrono` dihapus seluruhnya).
> - **Distribusi:** **Standalone `.exe`** (Start with Windows via Registry `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, tanpa MSIX).
> - **Target OS:** Windows 11 (`DwmSetWindowAttribute` dark chrome + rounded corners, `Segoe Fluent Icons`, `HostBackdropBrush`).
> - **Tema:** Keempat tema (`Obsidian`, `FrostedGlass`, `Midnight`, `WarmSlate`) tetap dipertahankan, dengan default Classic `#000000` + ambient album glow menyamai Nusa.
> - **Refresh Rate:** Otomatis menyesuaikan monitor `60`, `120`, `144`, dan `165 Hz`.
> - **Referensi Fase 0:** Video `reference/nusa/2026-12-01 23-16-03.mp4` sudah tersedia dan token awalnya sudah diekstrak ke `reference/nusa/TOKENS.md`.

> [!WARNING]
> **Batasan Identitas & Anti-Slop:**
> - Kita mereplikasi presisi **tech stack, geometri telinga cekung, kurva animasi, layout, dan interaksi**, tanpa menyalin logo/maskot/merek "Nusa".
> - Standar `/antislop` + `/antislop-ui` tetap wajib: kontras WCAG AA (`>= 4.5:1`), empty/loading/error state jujur (`"Not Playing"`, `"Lyrics not available"`, tanpa data fiktif), nol kontrol mati, nol emoji dekoratif, dan arah desain (**ENERGY 1 / RHYTHM 2 / MOTION 2**).

## Open Questions

Tidak ada pertanyaan terbuka tersisa. Jika kamu menyetujui plan final ini, eksekusi langsung dimulai dari Tahap 1 sampai Tahap 6.

---

## Arsitektur Target (Zero External Crates selain `windows`)

```mermaid
flowchart TD
    Main["main.rs (Win32 Loop + MsgWaitForMultipleObjectsEx + Tray + Hotkeys)"] --> Platform["platform/"]
    Main --> Anim["anim/ (Spring 480Hz substep)"]
    Main --> Notch["notch/ (State Machine + Concave-Ear Geometry)"]
    Main --> Store["store/ (Stdlib JSON/State + DateTime Win32, zero serde/chrono)"]
    Main --> Services["services/"]
    Main --> UI["ui/"]

    Platform --> Win["window.rs (Fixed Window, DPI v2, SetWindowRgn, Win11 Chrome)"]
    Platform --> Comp["compositor.rs (Windows.UI.Composition + PathGeometry Ears + DropShadow Sibling + HostBackdropBrush)"]
    Platform --> Gfx["gfx.rs (Single Shared D3D11 + D2D1 + DWrite + WIC Device)"]
    Platform --> Clock["frame_clock.rs (QPC WaitableTimer, Auto 60/120/144/165 Hz)"]
    Platform --> Ole["ole_dnd.rs (RegisterDragDrop + DoDragDrop + SHCreateDataObject)"]

    Services --> Media["media.rs (WinRT SMTC + Album Art + Dominant Color + Position)"]
    Services --> Lyrics["lyrics.rs (LRCLIB API + LRC Parser + Lead Offset)"]
    Services --> Ocr["ocr.rs (Native Snip Overlay + BitBlt + WinRT OcrEngine)"]
    Services --> Live["fx.rs, ical.rs, weather.rs, prayer.rs, geo_tz.rs, audio.rs (PlaySoundW), startup.rs"]

    UI --> Theme["theme.rs (Token dari TOKENS.md, 5 Skala Font, 4 Skala Radius, WCAG AA)"]
    UI --> Icons["icons.rs (Segoe Fluent Icons + D2D Vector Path)"]
    UI --> Pages["pages/ (music, pomodoro, water, todo, shelf, today, widgets, calendar, prayer, tools)"]
    UI --> Settings["settings_ui.rs (Memakai platform/gfx.rs, tanpa duplikasi gpu.rs)"]
```

---

## Proposed Changes

### Tahap 1: Zero External Crates, Paritas Cargo Features, & Unifikasi GPU Layer

Menghapus `serde`, `serde_json`, `chrono` dan menyamakan fitur `windows = "0.58"` persis dengan `nusa.exe`, sekaligus menghapus duplikasi `gpu.rs`.

#### [MODIFY] [Cargo.toml](file:///d:/college/CODE/ArtCraft/CraftAnything/intip/app/Cargo.toml)
Hapus `serde`, `serde_json`, dan `chrono`. Hanya sisakan `windows = "0.58"` dengan fitur lengkap yang dipakai `nusa.exe`:
```toml
[dependencies.windows]
version = "0.58"
features = [
    "Foundation", "Foundation_Collections", "Foundation_Numerics",
    "System", "UI", "UI_Composition", "UI_Composition_Desktop", "UI_ViewManagement",
    "Graphics", "Graphics_DirectX", "Graphics_Imaging",
    "Media_Control", "Media_Ocr", "Storage_Streams",
    "Devices_Geolocation", "Globalization",
    "Win32_Foundation", "Win32_Security", "Win32_Storage_FileSystem",
    "Win32_System_Com", "Win32_System_Com_StructuredStorage", "Win32_System_Ole",
    "Win32_System_LibraryLoader", "Win32_System_DataExchange", "Win32_System_Memory",
    "Win32_System_Performance", "Win32_System_Power", "Win32_System_Threading",
    "Win32_System_SystemInformation", "Win32_System_Time", "Win32_System_Registry",
    "Win32_System_WinRT", "Win32_System_WinRT_Composition",
    "Win32_UI_WindowsAndMessaging", "Win32_UI_Input_KeyboardAndMouse",
    "Win32_UI_Shell", "Win32_UI_HiDpi", "Win32_UI_Accessibility",
    "Win32_Graphics_Gdi", "Win32_Graphics_Dwm", "Win32_Graphics_Dxgi",
    "Win32_Graphics_Dxgi_Common", "Win32_Graphics_Direct3D", "Win32_Graphics_Direct3D11",
    "Win32_Graphics_Direct2D", "Win32_Graphics_Direct2D_Common",
    "Win32_Graphics_DirectComposition", "Win32_Graphics_DirectWrite", "Win32_Graphics_Imaging",
    "Win32_Media_Audio", "Win32_Media_Audio_Endpoints", "Win32_Media_Multimedia",
    "Win32_Networking_WinHttp",
]
```

#### [NEW] `app/src/json_mini.rs` & `app/src/time_util.rs`
- `json_mini.rs` (~220 baris Rust `std`): parser/serializer JSON minimal yang aman (objek, array, string escape, number, bool) untuk `state.json` (kompatibel dengan data tersimpan yang sudah ada), LRCLIB API, OpenWeather/MET Norway API, Frankfurter/ER-API, dan MyMemory API tanpa `serde_json`.
- `time_util.rs` (~160 baris Rust `std` + Win32 `GetLocalTime` / `SystemTimeToTzSpecificLocalTime`): fungsi tanggal (`YYYY-MM-DD`, nama hari/bulan, hari ke-N tahun untuk solar prayer math, tambah hari, format `HH:mm` dan `ddd d MMM yyyy`) tanpa `chrono`.

#### [DELETE] [gpu.rs](file:///d:/college/CODE/ArtCraft/CraftAnything/intip/app/src/gpu.rs)
Hapus file GPU duplikat; pindahkan jendela Settings untuk memakai `GfxDevice` + `Windows.UI.Composition` di `platform/gfx.rs`.

#### [MODIFY] [gfx.rs](file:///d:/college/CODE/ArtCraft/CraftAnything/intip/app/src/platform/gfx.rs)
- Tambahkan `decode_image_bgra` via WIC `IWICImagingFactory` (`BitmapDecoder`) + `extract_dominant_color(bgra)` untuk menghasilkan album art `ID2D1Bitmap1` dan warna glow dominan Music page.
- Tambahkan helper `draw_fluent_icon` (`Segoe Fluent Icons`) dan `CompositionDrawingSurface` target untuk Settings window.

---

### Tahap 2: Concave Top-Ear Silhouette (`CompositionPathGeometry`), DropShadow Sibling, & Skala (`115/130/150%`)

Mewujudkan siluet notch Classic persis seperti `nusa.exe` di video referensi, mengembalikan drop shadow lembut, dan memperbaiki `size_scale`.

#### [MODIFY] [geometry.rs](file:///d:/college/CODE/ArtCraft/CraftAnything/intip/app/src/notch/geometry.rs)
- Perbarui dimensi target sesuai pengukuran video Nusa (`TOKENS.md`):
  - Closed: `160 x 34` DIP (`r = 14`, `ear = 16`)
  - Minimal: `150 x 30` DIP (`r = 14`, `ear = 15`)
  - Compact Media / Lyrics pill: `260..320 x 34` DIP
  - Expanded Standard (`Music` no-lyrics, `Shelf`, `Todo`, dll.): `400 x 180` DIP (`r = 26`, `ear = 17`)
  - Expanded Music + Lyrics: `520 x 202` DIP (`r = 30`, `ear = 17`)
- Tambahkan transisi morph horizontal yang mulus (`400 <-> 520` DIP) ketika tombol Lyrics ditekan.

#### [MODIFY] [compositor.rs](file:///d:/college/CODE/ArtCraft/CraftAnything/intip/app/src/platform/compositor.rs)
- **Siluet Classic dengan Telinga Cekung (`CompositionPathGeometry`):**
  Buat path Direct2D `ID2D1PathGeometry` dari `d2d_factory.CreatePathGeometry()` dan bungkus ke `CompositionPath` (`IGeometrySource2D` via `windows::Graphics::IGeometrySource2D` / `CreatePathGeometryWithPath`) untuk `CompositionGeometricClip`:
  - Di mode `Classic`, sudut atas melengkung keluar via Bezier kubik `(left - ear, 0) -> (left, ear)` dan `(right, ear) -> (right + ear, 0)` sehingga menyatu mulus ke tepi atas layar persis seperti frame Nusa.
  - Di mode `Floating`, gunakan `CompositionRoundedRectangleGeometry` dengan keempat sudut membulat.
- **DropShadow Sibling:** tambahkan `shadow_visual: SpriteVisual` dengan `DropShadow` di belakang `notch_container` (sibling di `root`, tidak membungkus `HostBackdropBrush` dalam `LayerVisual`).
- **Ambient Album Glow Visual:** tambahkan layer gradien halus di dalam `notch_container` (di atas fill `#000000`, di bawah teks/kontrol) yang aktif saat album art tersedia pada halaman Music.
- **Dukungan `size_scale` (`100/115/130/150%`):** skala penuh jendela, surface, dan koordinat mouse hit-test tanpa clipping.

#### [MODIFY] [window.rs](file:///d:/college/CODE/ArtCraft/CraftAnything/intip/app/src/platform/window.rs) & [main.rs](file:///d:/college/CODE/ArtCraft/CraftAnything/intip/app/src/main.rs)
- Hitung region `SetWindowRgn` mencakup telinga cekung Classic (`x - ear` pada strip atas) dan ukuran `size_scale`.
- Tambahkan drag slider/scrubber di `WM_MOUSEMOVE` (`SetCapture`/`ReleaseCapture`) untuk volume dan seek posisi lagu.
- Pecah handler action & system tray ke `app_actions.rs` dan `tray.rs`.

---

### Tahap 3: Paritas Media (WinRT SMTC), Album Art, Scrubber, & Lirik LRCLIB

#### [NEW] `app/src/services/media.rs`
- Worker thread WinRT `GlobalSystemMediaTransportControlsSessionManager::RequestAsync()` berlangganan event `CurrentSessionChanged`, `MediaPropertiesChanged`, `PlaybackInfoChanged`, dan `TimelinePropertiesChanged`.
- Ambil judul, artis, album, **thumbnail album art** (decode WIC -> `ID2D1Bitmap1` + warna dominan untuk glow), status Play/Pause real-time, serta `Position`/`Duration` untuk scrubber `00:03 ----o---- -03:35`.
- Kontrol playback & seek (`TryTogglePlayPauseAsync`, `TrySkipNextAsync`, `TrySkipPreviousAsync`, `TryChangePlaybackPositionAsync`).

#### [NEW] `app/src/services/lyrics.rs`
- Fetch asinkron ke `https://lrclib.net/api/search?track_name=...&artist_name=...`, parser format `[mm:ss.xx]`, cache per lagu, dan sinkronisasi otomatis dengan `position_sec + lyrics_lead_sec`.
- Empty/loading/error state jujur: `"Not Playing"`, `"Searching lyrics..."`, `"Lyrics not available"`.

---

### Tahap 4: Native WinRT Smart OCR + Overlay Snip & OLE Drag-Out Shelf

#### [NEW] `app/src/services/ocr.rs`
- Overlay snip native transparan fullscreen (klik-drag kotak seleksi, `Escape` batal) -> `BitBlt` area terpilih -> konversi ke `SoftwareBitmap` -> `OcrEngine::TryCreateFromUserProfileLanguages()` -> salin hasil ke clipboard. Hapus panggilan `powershell.exe`.

#### [NEW] `app/src/platform/ole_dnd.rs`
- `OleInitialize` + `RegisterDragDrop` (`IDropTarget`) untuk menerima file drag ke notch (otomatis pindah ke Shelf).
- `SHCreateItemFromParsingName` + `SHCreateDataObject` + `DoDragDrop` untuk drag file keluar dari Shelf ke Explorer/aplikasi lain.

---

### Tahap 5: Layanan Live, Audio Chime, & Standalone Windows 11 Integration

#### [NEW] `app/src/services/` (`fx.rs`, `ical.rs`, `geo_tz.rs`, `audio.rs`, `reminders.rs`, `startup.rs`)
- `fx.rs`: kurs live dari `api.frankfurter.app` dengan fallback `open.er-api.com` + cache lokal.
- `ical.rs`: parser `.ics` (RFC 5545 `VEVENT`) + input URL di Settings.
- `geo_tz.rs`: `Windows.Devices.Geolocation.Geolocator` + `EnumDynamicTimeZoneInformation` / `SystemTimeToTzSpecificLocalTime`.
- `audio.rs`: chime WAV di memori via `winmm.dll` `PlaySoundW` (`reminder_sounds`).
- `reminders.rs`: scheduler pengingat Water & Prayer (termasuk 10 menit sebelum & `prayer_pause_media` via SMTC).
- `startup.rs`: Registry `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` untuk opsi `Start with Windows` pada standalone `.exe`.

---

### Tahap 6: Paritas Visual UI Nusa, Modularisasi Halaman, & Kepatuhan Anti-Slop

#### [NEW] `app/src/ui/pages/` & [MODIFY] `app/src/settings_ui.rs`, `app/src/ui/theme.rs`
- Pecah `render.rs` menjadi satu file per halaman (`music.rs`, `shelf.rs`, `todo.rs`, `pomodoro.rs`, `water.rs`, `today.rs`, `widgets.rs`, `calendar.rs`, `prayer.rs`, `tools.rs`) dengan layout yang cocok terhadap screenshot video referensi:
  - **Compact pill:** status ring dengan ikon mode + jam `HH:mm` + waveform mini saat musik aktif (atau baris lirik aktif bila mode lirik pill menyala).
  - **Expanded Music:** header tanggal & jam (`Tue 1 Dec 2026  23:16`) + status ring; layout player + scrubber + 5 kontrol (`Lyrics`, `Prev`, `Play/Pause`, `Next`, `Volume`); split vertikal + ambient glow + lirik saat `Lyrics` aktif.
  - **Hover Page Dots Bar:** transisi kapsul gelap berisi ikon per halaman + separator + ikon Settings.
  - **Todo & Shelf:** header kiri nama halaman beraksen warna, statistik `Done/Total` + tombol `Add Task`/`Edit Task`, dan kartu drop zone File Shelf dengan toggle Clipboard.
  - **Settings Window:** window `#1C1C1E` berkonsep sidebar ikon kotak-membulat berwarna, kartu preview `Classic` vs `Floating` di tab Appearance, kartu preview `Ring next to the clock` & `Display`, tanpa label PRO (semua fitur gratis).
- **Kepatuhan `/antislop` + `/antislop-ui`:**
  - Kontras teks muted dinaikkan minimal ke `#8A97AA` (`>= 5.5:1` WCAG AA, lolos di seluruh 4 tema).
  - Ringkas ke 5 skala ukuran font (`10.0, 11.5, 13.0, 16.0, 24.0` DIP) dan 4 skala radius (`6, 10, 14, 30` DIP).
  - Hapus gradien biru-ungu default, emoji UI, dan seluruh karakter em dash (`—`).
  - Tambahkan navigasi keyboard (`Tab` / `Shift+Tab`, `Enter` / `Space`, indikator fokus) di Settings dan notch, serta debounce `300 ms` pada pencarian/terjemahan Tools.
  - Perbarui `craft.json` (`stack` -> `Rust + windows-rs (Windows.UI.Composition + Direct2D/DirectWrite)`), `Cargo.lock`, dan binary `dist/Intip.exe`.

---

## Verification Plan

### Automated Tests
1. `cd app; cargo test`
   - Memverifikasi `Cargo.lock` hanya berisi crate `windows` (dan sub-crate resmi `windows-*`), tanpa `serde`/`chrono`/crate pihak ketiga lain.
   - Unit test `json_mini`, `time_util`, `spring` (`60/120/144/165/240 Hz`), `frame_clock`, `geometry` (termasuk `size_scale` `115/130/150%` & path concave ears), parser `lyrics` LRC, parser `ical`, dan cek kontras WCAG AA `>= 4.5:1`.
2. `cd app; cargo build --release` (0 errors, 0 warnings).
3. `intip.exe --perf-log perf.csv` + `python tools/perf_report.py perf.csv --strict` (`p99 dt <= 1.25x` periode, `0` spike `> 2x`, `0` frame saat idle).
4. `python tools/compare_curve.py` membandingkan kurva video Nusa (`reference/nusa/`) vs `perf.csv` (`RMS error <= 0.03`, selisih settle `<= 1 frame`).
5. `intip.exe --screenshot` di semua state (`minimal`, `closed`, `media`, `expanded`, `lyrics`) untuk mode `Classic` & `Floating`, skala `100%` & `150%`, serta bandingkan visual langsung dengan frame di `reference/nusa/frames/crops/`.

### Manual Verification (Delivery Gate R-35)
- Jalankan `dist/Intip.exe` berdampingan dengan `nusa.exe` di Windows 11 (`60/120/144/165 Hz`): verifikasi bentuk telinga cekung Classic, glow album art, Music scrubber + lirik LRCLIB real-time, hover kapsul ikon dot, drag-in & drag-out Shelf, snip OCR WinRT tanpa PowerShell, chime `PlaySoundW`, Start with Windows via Registry, dan navigasi keyboard Settings.

## Re-plan If
- `CompositionPathGeometry` (`CreatePathGeometryWithPath` / `IGeometrySource2D`) di `windows` `0.58` membutuhkan wrapper COM khusus di `x86_64-pc-windows-gnu` (sebagai alternatif, kita verifikasi trait implement `IGeometrySource2D` via `#[implement(IGeometrySource2DInterop)]` atau `CompositionMaskBrush` dari permukaan path D2D).
- Linker `x86_64-pc-windows-gnu` gagal mengaitkan salah satu WinRT import baru (`Media_Ocr` / `Devices_Geolocation`) sehingga perlu pindah ke target MSVC.
