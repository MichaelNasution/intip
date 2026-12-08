# Plan: Replika UI & Kehalusan Animasi Nusa untuk Intip (Rust native)

> Historical brief. For current user and contributor information, see the [documentation index](../README.md).

> Dokumen ini adalah brief untuk **Craft Anything**. Kerjakan **setelah** refactor dasar C# → Rust selesai dan `cargo build` lulus. Fokus plan ini hanya: **bentuk notch, layout UI, dan animasi**. Port fitur (lirik, sholat, shelf, dll.) menyusul di plan berikutnya.

## 1. Tujuan

Membuat Intip terasa **identik dengan Nusa** saat dilihat berdampingan: ukuran & bentuk notch, kurva buka/tutup, transisi konten, pindah halaman, dan nol patah-patah di 60/120/144 Hz — dengan CPU ~0% saat diam.

## 2. Temuan dari bedah `nusa.exe` v1.3.1.0 (dasar keputusan)

| Area | Yang dipakai Nusa (terbukti dari import/string di binary) |
|---|---|
| Window | Win32 `CreateWindowExW` (class `NotchWindow`), mutex `Local\NusaNotch.SingleInstance`, `SetProcessDpiAwarenessContext` (per-monitor v2) |
| Composition | **`Windows.UI.Composition`**: `CreateDispatcherQueueController` → `Compositor::new` → `ICompositorDesktopInterop::CreateDesktopWindowTarget` → `CreateContainerVisual`, `SetRoot`, `CreateSpriteVisual`, `CreateHostBackdropBrush` (glass), `CreateRoundedRectangleGeometry` + `CreateGeometricClip` (bentuk notch), `InsertAtTop`. Juga `DCompositionCreateDevice` |
| Gambar | D3D11 + Direct2D + DirectWrite (font **Segoe UI**) + WIC |
| Frame pacing | `QueryPerformanceCounter`, `CreateWaitableTimerExW`/`SetWaitableTimer`, `PeekMessageW` |
| Input/shell | `SetWindowRgn`, `TrackMouseEvent`, `GetCursorPos`, `SetWindowsHookExW`, `SetWinEventHook`, `MonitorFromPoint`, `EnumDisplayMonitors` |
| Media | `GlobalSystemMediaTransportControlsSessionManager` |
| OS minimum | Windows 10 1809 (`10.0.17763`) |
| Setting animasi | `fast_animation` (dt × 1.35), `motion_blur` ("Content sharpens as the notch opens. Best on newer PCs"), `glass` + `glass_tint` (40%), `notch_style` Classic/Floating |
| Angka mekanik | Sudah ada di `app/mechanics.json` & `app/MECHANICS.md` (rumus spring + konstanta) — **belum diverifikasi runtime** |

**Konsekuensi:** WPF dan egui bukan pilihan. "Library animasi"-nya Nusa adalah **Windows.UI.Composition + spring buatan sendiri**. GSAP/Motion/Anime.js/Lenis tidak relevan (khusus web/DOM).

## 3. Lima prinsip kehalusan (wajib dipatuhi)

1. **Bentuk notch = geometry di compositor (GPU)**, bukan bitmap yang digambar ulang. Per frame hanya 3–5 angka yang berubah (Size, Offset, CornerRadius).
2. **Window tidak pernah di-resize saat animasi.** Ukuran window tetap (state terbesar + margin); area klik diatur dengan `SetWindowRgn`.
3. **Konten digambar sekali ke surface**, lalu dianimasikan lewat properti visual (Opacity, Offset, Scale). Tidak ada redraw per frame.
4. **Spring memakai delta-time QPC asli**, di-tick selaras refresh monitor. Saat diam: 0 tick, thread tidur, CPU ~0%.
5. **Animasi dekoratif berulang** (equalizer) dijalankan compositor (`ScalarKeyFrameAnimation`), bukan timer CPU.

```mermaid
flowchart LR
    Input["Hover / klik / media event"] --> SM["State machine"]
    SM --> Spring["Spring normalized 0..1 (QPC dt)"]
    Clock["Waitable timer selaras vblank"] --> Spring
    Spring --> Geo["RoundedRectangleGeometry: Size, Offset, CornerRadius"]
    Spring --> Props["Opacity / Offset / Scale visual konten"]
    Geo --> DWM["DWM compositor (GPU)"]
    Props --> DWM
    Surfaces["Surface D2D (digambar hanya saat konten berubah)"] --> DWM
```

## 4. Prasyarat

- [ ] Refactor dasar Rust selesai, `cd app; cargo build --release` lulus.
- [ ] Update `craft.json`: `stack` → `"Rust + windows-rs (Windows.UI.Composition + Direct2D/DirectWrite)"`; check build harus `cargo build --release` di `app/`, **bukan** `dotnet build`.
- [ ] Fase 0 (referensi Nusa) tersedia — tanpa ini Fase 5 dan verifikasi kurva tidak bisa dikerjakan.

---

## Fase 0 — Ambil referensi Nusa asli

**Dikerjakan user:**
- Rekam layar dengan OBS, 60 fps (120 fps jika monitor mendukung), crop area tengah-atas ±800×300 px, wallpaper **abu-abu polos `#808080`** (memudahkan pengukuran), Windows scaling 100% jika memungkinkan.
- Klip yang dibutuhkan:
  1. Hover buka/tutup ×3 (Animation speed normal)
  2. Sama, dengan Animation speed = fast
  3. Mode buka dengan klik
  4. Pindah halaman (klik dot & scroll)
  5. Musik diputar: compact → expand → mode lirik
  6. Style Floating dan Glass aktif
  7. HUD/notification pill (ubah volume, Caps Lock)
- Screenshot PNG tiap state: minimal, closed, compact media, expanded tiap halaman, lirik, jendela Settings.
- Simpan di `reference/nusa/` (`*.mp4`, `*.png`) + `reference/nusa/README.md` berisi refresh rate monitor dan scaling Windows.

**Dikerjakan Craft Anything:**
- Ekstrak frame: `ffmpeg -i <klip>.mp4 -vf fps=<fps asli> frames/<klip>/%05d.png`.
- Buat alat ukur `tools/measure_notch` (Python atau bin Rust): per frame, cari bounding box piksel gelap notch (luminance < 40 di atas latar abu-abu) → CSV `frame,t_ms,width_px,height_px`. Simpan ke `reference/nusa/curves/<klip>.csv`.
- Buat `reference/nusa/TOKENS.md`: warna (bg notch, teks primer/sekunder, aksen, dot aktif/nonaktif, tombol), ukuran font, padding, ukuran ikon, ukuran & jarak page dot, radius kartu dalam, **timing**: jeda hover → mulai bergerak, jeda setelah kursor keluar → mulai menutup, kapan konten mulai muncul, durasi pindah halaman.
- Nilai yang tidak bisa diukur → tandai di `mechanics.json` dengan `"source": "estimate: <alasan>"`. Jangan menebak diam-diam.

---

## Fase 1 — Fondasi render (platform layer)

### [MODIFY] `app/Cargo.toml`
Tetap `windows = "0.58"` (sama dengan Nusa). Tambahkan features:
```toml
"Foundation", "Foundation_Numerics", "System", "UI", "UI_Composition", "UI_Composition_Desktop",
"Graphics", "Graphics_DirectX",
"Win32_System_WinRT", "Win32_System_WinRT_Composition",
"Win32_Graphics_Dwm", "Win32_UI_Accessibility",
```

### [NEW] `app/src/platform/window.rs`
- Class `IntipNotchWindow`; `CreateWindowExW` dengan ex-style `WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP`, style `WS_POPUP`; tampilkan dengan `SW_SHOWNOACTIVATE`.
- Ukuran **tetap**: lebar = `644 + 2*SHADOW_PAD` DIP (644 = state Ask terlebar), tinggi = `202 + SHADOW_PAD` DIP, dikali skala DPI. Posisi: tengah-atas `rcMonitor` (bukan work area) monitor terpilih, y = 0.
- `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` di `main` sebelum window dibuat; `WM_DPICHANGED` → hitung ulang skala, resize window, buat ulang surface.
- Single instance: `CreateMutexW("Local\\IntipNotch.SingleInstance")`; jika `ERROR_ALREADY_EXISTS` → keluar.
- `WM_MOUSEMOVE` → `TrackMouseEvent(TME_LEAVE)` bila belum; `WM_MOUSELEAVE` → event HoverLeave. `WM_MOUSEACTIVATE` → `MA_NOACTIVATE` (tidak mencuri fokus).

### [NEW] `app/src/platform/compositor.rs`
```rust
// Urutan wajib: WinRT init → DispatcherQueue di UI thread → Compositor
RoInitialize(RO_INIT_SINGLETHREADED)?;
let opts = DispatcherQueueOptions {
    dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
    threadType: DQTYPE_THREAD_CURRENT,
    apartmentType: DQTAT_COM_STA,
};
let controller = unsafe { CreateDispatcherQueueController(opts)? }; // simpan seumur aplikasi
let compositor = Compositor::new()?;
let interop: ICompositorDesktopInterop = compositor.cast()?;
let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true)? }; // isTopmost
let root = compositor.CreateContainerVisual()?;
root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
target.SetRoot(&root)?;
```
Pohon visual:
```mermaid
flowchart TD
    root["root (ContainerVisual, seukuran window)"] --> layer["shadowLayer (LayerVisual + DropShadow, nilai dari TOKENS)"]
    layer --> notch["notch (ContainerVisual, Clip = GeometricClip(RoundedRectangleGeometry))"]
    notch --> fill["fill (SpriteVisual, ColorBrush bg) - glass off"]
    notch --> backdrop["backdrop (SpriteVisual, HostBackdropBrush) - glass on"]
    notch --> tint["tint (SpriteVisual, ColorBrush alpha = glass_tint) - glass on"]
    notch --> compact["compactContent (SurfaceBrush)"]
    notch --> pageA["pageA / pageB (SurfaceBrush, untuk transisi halaman)"]
    notch --> blur["blurOverlay (SurfaceBrush, versi blur konten)"]
```
- `fill/backdrop/tint` memakai `RelativeSizeAdjustment (1,1)`; yang membentuk notch hanyalah **clip geometry** — satu-satunya yang dianimasikan untuk ukuran.
- **Koordinat compositor di DesktopWindowTarget = piksel fisik.** Semua nilai DIP dikali skala DPI.
- `HostBackdropBrush` hanya blur jika "Transparency effects" Windows aktif; cek `UISettings::AdvancedEffectsEnabled`, fallback ke tint opaque.

### [NEW] `app/src/platform/gfx.rs`
- `D3D11CreateDevice(HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT)` → `IDXGIDevice` → `D2D1CreateFactory` → `ID2D1Device` → `ID2D1DeviceContext`.
- `ICompositorInterop::CreateGraphicsDevice(&d2d_device)` → `CompositionGraphicsDevice`.
- Surface: `CreateDrawingSurface(size_px, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)`; gambar via `ICompositionDrawingSurfaceInterop::BeginDraw` (dapat `ID2D1DeviceContext` + offset) → `EndDraw`. Set DPI context = `96 * scale` supaya koordinat gambar dalam DIP.
- Teks: DirectWrite, font **"Segoe UI"**, `SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE)` (ClearType tidak jalan di surface transparan). Cache `IDWriteTextFormat` per gaya dan `IDWriteTextLayout` per string.
- Device lost (`D2DERR_RECREATE_TARGET` / `DXGI_ERROR_DEVICE_REMOVED`): buat ulang D3D/D2D, `CompositionGraphicsDevice::SetRenderingDevice(new)`, tandai semua surface dirty.

### [NEW] `app/src/platform/frame_clock.rs`
- `CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS)` (sama seperti Nusa).
- Periode & fase dari `DwmGetCompositionTimingInfo(None)` → `qpcRefreshPeriod`, `qpcVBlank` (fallback `EnumDisplaySettingsW().dmDisplayFrequency`). Jadwalkan tick di **vblank berikutnya + 1 ms**.
- Loop utama:
```rust
loop {
    let handles: &[HANDLE] = if clock.running() { &[clock.handle()] } else { &[] };
    MsgWaitForMultipleObjectsEx(Some(handles), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
        if msg.message == WM_QUIT { return; }
        TranslateMessage(&msg); DispatchMessageW(&msg);
    }
    if clock.fired() {
        app.on_frame(clock.dt());            // dt = delta QPC, clamp [0, 0.05] s
        if app.is_settled() { clock.stop() } else { clock.arm_next() }
    }
}
```
- Setiap event yang mengubah target memanggil `clock.start()`.

**Lulus Fase 1:** window transparan, notch rounded-rect di tengah-atas, teks D2D tajam, tidak ada tombol taskbar, tidak mencuri fokus, klik di luar notch tembus ke aplikasi di bawahnya.

---

## Fase 2 — Spring & state machine (inti kehalusan)

### Temuan penting: spring kemungkinan **ternormalisasi 0..1**
Epsilon settle Nusa `|pos−target| < 0.002` dan `|vel| < 0.05` terlalu kecil untuk satuan DIP, tetapi masuk akal untuk progress 0..1. Pemilihan parameter "open jika target ≥ pos" juga cocok dengan progress buka. **Desain default:** satu spring `open` (0 = tertutup, 1 = terbuka), geometry = interpolasi state tertutup → terbuka.
**Verifikasi wajib:** (a) cek di disassembly fungsi `0x1400944de` apakah lebar dihitung sebagai `closed_w + (exp_w − closed_w) * t`; (b) di kurva Fase 0, jika kurva lebar & tinggi Nusa **proporsional** (sampai target bersamaan) → ternormalisasi terkonfirmasi.

### [NEW] `app/src/anim/spring.rs`
```rust
#[derive(Clone, Copy)]
pub struct SpringParams { pub k: f32, pub c: f32 }
pub const OPEN:  SpringParams = SpringParams { k: 260.0, c: 32.2 };
pub const CLOSE: SpringParams = SpringParams { k: 520.0, c: 45.6 };
pub const SNAP:  SpringParams = SpringParams { k: 700.0, c: 52.9 };
pub const FAST_MULT: f32 = 1.35;
const POS_EPS: f32 = 0.002;
const VEL_EPS: f32 = 0.05;
const MAX_SUBSTEP: f32 = 1.0 / 240.0; // hasil identik di 60/120/144/240 Hz

pub struct Spring { pub pos: f32, pub vel: f32, pub target: f32 }

impl Spring {
    /// Semi-implicit Euler persis seperti Nusa (0x14005dcc8). true = settled.
    pub fn step(&mut self, mut dt: f32, p: SpringParams, fast: bool) -> bool {
        if fast { dt *= FAST_MULT; }
        let n = (dt / MAX_SUBSTEP).ceil().max(1.0) as u32;
        let h = dt / n as f32;
        for _ in 0..n {
            let a = -p.k * (self.pos - self.target) - p.c * self.vel;
            self.vel += a * h;
            self.pos += self.vel * h;
        }
        if (self.pos - self.target).abs() < POS_EPS && self.vel.abs() < VEL_EPS {
            self.pos = self.target; self.vel = 0.0; return true;
        }
        false
    }
}
```
Pemilihan parameter: `OPEN` jika `target >= pos`, `CLOSE` jika `target < pos`; `SNAP` untuk pindah halaman (sampai pengukuran berkata lain).

### [NEW] `app/src/notch/geometry.rs` — port fungsi `0x14008c070`
| State | W × H (DIP) | Radius |
|---|---|---|
| Minimal (setting Minimal notch, idle) | 150 × 30 | 14 |
| Closed (idle) | 160 × 34 | 14 |
| Compact media / HUD | 310–320 × 36 (ukur dari referensi) | ukur |
| Expanded standard | 520 × 172 | 30 |
| Expanded lirik | 520 × 202 | 30 |
| Ask bar / Ask expanded | 420 × 46 / 560–644 lebar (fase berikutnya) | ukur |

- Geometry saat ini = `lerp(geom_tertutup_kontekstual, geom_terbuka, open)` untuk W, H, dan radius.
- Perubahan antar state terbuka (standard ↔ lirik) memakai spring ternormalisasi kedua (`morph`) dari geometry saat ini ke target — tanpa lompatan posisi.
- **Classic** (menempel tepi atas): geometry `Offset.y = −r`, `Size.y = h + r` → sudut atas tersembunyi di atas window, hanya sudut bawah yang membulat. **Floating**: offset y = margin atas, keempat sudut membulat.
- Per frame: `geo.SetSize`, `geo.SetOffset(x = (window_w − w)/2)`, `geo.SetCornerRadius(Vector2 { X: r, Y: r })` — semuanya dalam piksel fisik.

### [NEW] `app/src/notch/state.rs`
```text
Shell     = Hidden | Collapsed(CompactKind) | Expanded(ExpandedKind)
CompactKind  = Minimal | Idle | Media | Hud(kind)
ExpandedKind = Standard | Lyrics
Event     = HoverEnter | HoverLeave | Click | MediaChanged | HudShow | HudTimeout
          | FullscreenEnter | FullscreenExit | SettingsChanged | Pin
```
- `open_click = 0` → HoverEnter membuka setelah *hover delay* (dari TOKENS; sementara 0 ms, tandai estimate).
- HoverLeave → menutup setelah *close delay* (dari TOKENS; sementara 250 ms, tandai estimate — angka 360/180 ms di versi C# tidak terverifikasi).
- Pin menahan notch tetap terbuka.

### Unit test (di `spring.rs` / `geometry.rs`)
- Buka 0→1 tidak overshoot > 1.001 (critically damped).
- Simulasi di 60/120/144/240 Hz: selisih posisi pada waktu yang sama < 0.005; waktu settle berbeda ≤ 1 frame.
- Mode fast settle ≈ waktu normal / 1.35 (toleransi 5%).
- Retarget di tengah animasi: posisi kontinu (tidak ada lompatan).
- Tabel geometry per state sama dengan `mechanics.json`.

---

## Fase 3 — Konten & transisi

- **Compact content** (jam `HH:mm`, status ring, ikon kecil): satu surface; digambar ulang hanya saat menit berganti (`SetTimer` diselaraskan ke menit berikutnya) atau state berubah.
- **Equalizer**: 3 `SpriteVisual` kecil, `CenterPoint` di bawah, `ScalarKeyFrameAnimation` pada `"Scale.Y"` dengan `IterationBehavior::Forever` dan durasi berbeda (±0.7/0.9/1.1 s). Start hanya saat musik diputar; saat pause stop dan set scale 0.3. **Nol CPU.**
- **Halaman expanded**: tiap halaman punya surface sendiri (520×202 DIP), digambar ulang hanya saat datanya berubah atau hover pada tombolnya berubah.
- **Kopling transisi buka** (properti visual, tanpa redraw; angka awal, setel ulang dari TOKENS):
  - `compact.Opacity = 1 − smoothstep(0.0, 0.35, open)`
  - `page.Opacity = smoothstep(0.35, 0.85, open)`
  - `page.Scale = lerp(0.96, 1.0, open)`, `CenterPoint` di tengah-atas
  - `page.Offset.y = lerp(−8 DIP, 0, open)`
- **Motion blur** (setting `motion_blur`, default sesuai tabel setting Nusa; jika tidak ada → off):
  - Saat animasi buka dimulai: gambar halaman (tajam) **dan sekali saja** versi blur ke surface `blurOverlay` (gambar ke `ID2D1Bitmap1` offscreen → `DrawImage` lewat efek `CLSID_D2D1GaussianBlur`, StandardDeviation ≈ 6 DIP, estimate).
  - Per frame: `blurOverlay.Opacity = pageOpacity * (1 − smoothstep(0.4, 1.0, open))`, `page.Opacity = pageOpacity * smoothstep(0.4, 1.0, open)` → konten "menajam" saat notch terbuka, tanpa redraw per frame.
- **Pindah halaman** (klik dot / scroll / swipe): halaman baru di surface B; spring `SNAP` pada `slide` 0→1:
  - A: `Offset.x = −dir · slide · W · 0.3`, `Opacity = 1 − slide`
  - B: `Offset.x = dir · (1 − slide) · W · 0.3`, `Opacity = slide`
  - Saat settle tukar A/B. Dot aktif melebar (mis. 6 → 16 DIP, ukur) mengikuti spring yang sama.
- **Sembunyi saat fullscreen**: `root.Opacity` dianimasikan compositor (`ScalarKeyFrameAnimation` 150 ms), lalu region klik dikosongkan; dibalik saat keluar fullscreen.

---

## Fase 4 — Interaksi & click-through

- **Region klik** (`CreateRoundRectRgn`, piksel fisik):
  - Saat diam: bentuk notch saat ini (+1 px).
  - Saat animasi mulai: union bounding box geometry awal & target.
  - Saat settle: bentuk final. (Hanya 2 panggilan `SetWindowRgn` per animasi.)
- Classic tertutup: tambahkan strip tak terlihat 2–4 px di tepi atas, sedikit lebih lebar dari pill, agar hover mudah (cocokkan dengan perilaku Nusa dari rekaman).
- **Deteksi fullscreen**: `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, …, WINEVENT_OUTOFCONTEXT)`; pada event, cek `SHQueryUserNotificationState` (`QUNS_BUSY`, `QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_PRESENTATION_MODE`) dan rect jendela foreground == rect monitor (abaikan `Progman`, `WorkerW`, `Shell_TrayWnd`). Ganti polling per detik.
- Jaga topmost: saat foreground berubah, `SetWindowPos(HWND_TOPMOST, …, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE)`.

---

## Fase 5 — Token visual

### [NEW] `app/src/ui/theme.rs`
- Semua warna, ukuran font, padding, radius kartu, ukuran ikon, dot — **diambil dari `reference/nusa/TOKENS.md`**, bukan tebakan.
- Ikon: glyph font sistem **Segoe Fluent Icons** (fallback Segoe MDL2 Assets) atau path D2D buatan sendiri. Ganti ikon emoji di `model.rs` (♫ 💧 ✓ dll.).
- Default tampilan mengikuti Nusa: solid gelap + opsi Glass dengan tint 40%.

### Cakupan plan ini
Shell + semua state compact + halaman **Music** expanded (data demo boleh) + page dots & pindah halaman + Settings untuk Notch style, Glass/tint, Animation speed, Motion blur. Halaman lain cukup kartu placeholder dengan judul; port fungsinya di plan berikutnya.

---

## Fase 6 — Verifikasi

### Otomatis
- `cd app; cargo build --release` → tanpa error.
- `cd app; cargo test` → semua test spring & geometry lulus.
- `intip.exe --screenshot <png> --state <minimal|closed|media|expanded|lyrics> [--style classic|floating]`: render offscreen D2D → PNG via WIC dengan kode gambar yang sama (backdrop blur dikecualikan). Dipakai check app-screenshot Craft Anything; buat `checks/round-N/compare-<state>.png` berdampingan dengan screenshot Nusa.
- `intip.exe --perf-log perf.csv`: log per frame `t_ms, dt_ms, open, w, h, r`. Alat `tools/perf_report` melaporkan jumlah frame, rata-rata dt, p99 dt, jumlah dt > 1.5× periode refresh, waktu settle.
  - Lulus: p99 dt ≤ 1.25× periode; 0 frame > 2× periode setelah frame pertama; idle 10 detik = 0 frame tercatat.
- `tools/compare_curve`: normalisasi kurva lebar Nusa (Fase 0) dan Intip (perf log) ke 0..1, selaraskan di frame gerak pertama → **RMS error ≤ 0.03** dan selisih waktu settle ≤ 1 frame. Tulis hasilnya ke check mechanics (menutup status "Mechanics behavior has not been measured").
- CPU idle: `Get-Process intip | Select CPU` diambil dua kali berselang 60 detik → selisih < 0.2 detik.

### Manual (user)
- Nusa vs Intip berdampingan di monitor yang sama: hover buka/tutup 10×, mode fast, pindah halaman, compact saat musik diputar; di 60 Hz dan 120/144 Hz bila ada.
- Mengetik di aplikasi lain sambil hover notch → fokus tidak dicuri.
- Klik di samping notch tembus ke aplikasi di bawahnya.
- Video fullscreen → notch menghilang halus, muncul lagi saat keluar.
- Scaling 100% / 125% / 150% → teks tajam, ukuran proporsional. Multi-monitor → pindah monitor benar.

---

## 7. Risiko & catatan

> [!WARNING]
> Craft Anything saat ini menjalankan check `dotnet build`. Wajib diganti ke `cargo build --release`, kalau tidak check akan selalu gagal/menyesatkan.

- Toolchain yang terpasang adalah `stable-x86_64-pc-windows-gnu`. Jika linking `CreateDispatcherQueueController` (CoreMessaging) atau API WinRT gagal di GNU → pertimbangkan toolchain MSVC (lihat Re-plan).
- Koordinat compositor = piksel fisik; lupa dikali skala → notch kecil/besar di DPI ≠ 100%.
- Jangan menyalin aset Nusa (ikon, maskot, teks, nama). Yang direplikasi hanya perilaku, ukuran, dan kurva.

## 8. Re-plan jika (berhenti dan laporkan ke user, jangan improvisasi)

- Hasil refactor ternyata bukan `windows-rs` native (mis. egui/eframe, winit+wgpu, atau WebView).
- `CreateDesktopWindowTarget`/`CreateDispatcherQueueController` tidak bisa dipanggil atau tidak bisa di-link di toolchain GNU.
- Kurva Nusa dari Fase 0 menunjukkan lebar & tinggi **tidak** proporsional (spring bukan ternormalisasi) atau ada overshoot (bukan critically damped).
- Referensi menunjukkan mode Classic punya sudut cekung ("telinga") di atas → butuh `CompositionPathGeometry`, trik offset tidak cukup.
- p99 frame time tetap > 1.25× periode setelah prinsip di Bagian 3 dipatuhi.
- Rekaman/screenshot Nusa tidak tersedia → Fase 5 dan `compare_curve` tidak bisa dikerjakan.

## 9. Keputusan User (Approved)

- **Referensi Fase 0:** Disetujui (`yes`) — user akan menyediakan rekaman OBS & screenshot Nusa di `reference/nusa/`.
- **Tema Intip:** **Semuanya dipertahankan** (`Obsidian`, `FrostedGlass`, `Midnight`, `WarmSlate`) sebagai opsi tambahan, dengan tampilan bawaan tetap mengikuti Nusa.
- **Target OS:** **Windows 11** (`DwmSetWindowAttribute` dark chrome + rounded corners, `HostBackdropBrush`, `Segoe UI`).
- **Refresh rate monitor:** **Otomatis menyesuaikan monitor 60, 120, 144, dan 165 Hz** (termasuk deteksi monitor aktif via `MONITORINFOEXW` + `EnumDisplaySettingsW`, `DwmGetCompositionTimingInfo`, `WM_DISPLAYCHANGE`, perpindahan monitor, dan sub-stepping spring independen refresh rate).
