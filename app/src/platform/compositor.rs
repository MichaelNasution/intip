use crate::platform::gfx::{rgba, GfxDevice};
use crate::platform::window::fixed_win_size_dip;
use windows::core::{h, Interface, Result};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::TimeSpan;
use windows::System::DispatcherQueueController;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    AnimationIterationBehavior, CompositionColorBrush, CompositionDrawingSurface,
    CompositionGeometricClip, CompositionGraphicsDevice, CompositionNineGridBrush,
    CompositionRoundedRectangleGeometry, CompositionStretch, CompositionSurfaceBrush, Compositor,
    ContainerVisual, DropShadow, SpriteVisual,
};
use windows::UI::ViewManagement::UISettings;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::{ICompositorDesktopInterop, ICompositorInterop};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, RoInitialize, DQTAT_COM_STA,
    DQTYPE_THREAD_CURRENT, RO_INIT_SINGLETHREADED,
};

pub fn color_argb(a: u8, r: u8, g: u8, b: u8) -> Color {
    Color { A: a, R: r, G: g, B: b }
}

/// Full Windows.UI.Composition visual tree mirroring Nusa's GPU architecture:
/// root (explicit physical window Size)
///  ├── shadow_visual (sibling SpriteVisual + rounded-mask DropShadow, behind notch_container)
///  └── notch_container (GeometricClip(RoundedRectangleGeometry))
///       └── [fill | backdrop (HostBackdropBrush) + tint, compactContent, pageA, pageB, blurOverlay, eqBars[3]]
/// Note: HostBackdropBrush is NEVER wrapped in a LayerVisual; DropShadow lives on a sibling visual behind it.
/// Surfaces are rasterized at `dpi_scale * size_scale` so 115%/130%/150% stay razor-sharp with zero clipping.
pub struct NotchCompositor {
    #[allow(dead_code)]
    pub dispatcher: DispatcherQueueController,
    pub compositor: Compositor,
    #[allow(dead_code)]
    pub target: DesktopWindowTarget,
    pub graphics_device: CompositionGraphicsDevice,
    pub root: ContainerVisual,
    pub shadow_visual: SpriteVisual,
    pub shadow: DropShadow,
    #[allow(dead_code)]
    pub shadow_mask_surface: CompositionDrawingSurface,
    pub notch_container: ContainerVisual,
    pub clip_geo: CompositionRoundedRectangleGeometry,
    #[allow(dead_code)]
    pub clip: CompositionGeometricClip,
    pub fill_visual: SpriteVisual,
    pub fill_brush: CompositionColorBrush,
    pub backdrop_visual: SpriteVisual,
    pub tint_visual: SpriteVisual,
    pub tint_brush: CompositionColorBrush,
    pub compact_visual: SpriteVisual,
    pub compact_surface: CompositionDrawingSurface,
    pub page_a_visual: SpriteVisual,
    pub page_a_surface: CompositionDrawingSurface,
    pub page_b_visual: SpriteVisual,
    pub page_b_surface: CompositionDrawingSurface,
    pub blur_visual: SpriteVisual,
    pub blur_surface: CompositionDrawingSurface,
    pub eq_bars: [SpriteVisual; 3],
    pub eq_running: bool,
    pub glass_supported: bool,
    pub dpi_scale: f32,
    pub size_scale: f32,
}

impl NotchCompositor {
    pub fn new(hwnd: HWND, gfx: &GfxDevice, dpi_scale: f32, size_scale: f32) -> Result<Self> {
        unsafe {
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
        }
        let opts = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        };
        let dispatcher = unsafe { CreateDispatcherQueueController(opts)? };
        let compositor = Compositor::new()?;
        let desktop_interop: ICompositorDesktopInterop = compositor.cast()?;
        let target = unsafe { desktop_interop.CreateDesktopWindowTarget(hwnd, true)? };

        let comp_interop: ICompositorInterop = compositor.cast()?;
        let graphics_device = unsafe { comp_interop.CreateGraphicsDevice(&gfx.d2d_device)? };

        let eff = dpi_scale * size_scale;
        let (win_w_dip, win_h_dip) = fixed_win_size_dip(size_scale);
        let win_sz = Vector2 {
            X: (win_w_dip * dpi_scale).round(),
            Y: (win_h_dip * dpi_scale).round(),
        };

        // Root visual with explicit physical pixel size
        let root = compositor.CreateContainerVisual()?;
        root.SetSize(win_sz)?;
        target.SetRoot(&root)?;

        // Sibling DropShadow visual behind notch_container (never wraps HostBackdropBrush in LayerVisual!)
        let shadow_mask_surface = gfx.create_surface(&graphics_device, 96.0, 96.0, 1.0)?;
        let _ = gfx.draw_to_surface(&shadow_mask_surface, 1.0, |c| {
            c.fill_rounded_rect(0.0, 0.0, 96.0, 96.0, 26.0, rgba(255, 255, 255, 1.0));
        });
        let mask_surf_brush = compositor.CreateSurfaceBrushWithSurface(&shadow_mask_surface)?;
        mask_surf_brush.SetStretch(CompositionStretch::Fill)?;
        let nine_grid: CompositionNineGridBrush = compositor.CreateNineGridBrush()?;
        nine_grid.SetSource(&mask_surf_brush)?;
        nine_grid.SetInsets(26.0)?;

        let shadow = compositor.CreateDropShadow()?;
        shadow.SetColor(color_argb(140, 0, 0, 0))?;
        shadow.SetBlurRadius(20.0 * dpi_scale)?;
        shadow.SetOffset(Vector3 { X: 0.0, Y: 5.0 * dpi_scale, Z: 0.0 })?;
        shadow.SetMask(&nine_grid)?;

        let shadow_visual = compositor.CreateSpriteVisual()?;
        shadow_visual.SetShadow(&shadow)?;
        root.Children()?.InsertAtBottom(&shadow_visual)?;

        // Notch container directly under root above shadow_visual
        let notch_container = compositor.CreateContainerVisual()?;
        notch_container.SetSize(win_sz)?;
        let clip_geo = compositor.CreateRoundedRectangleGeometry()?;
        let clip = compositor.CreateGeometricClipWithGeometry(&clip_geo)?;
        notch_container.SetClip(&clip)?;
        root.Children()?.InsertAtTop(&notch_container)?;

        // 1) Solid fill visual (used when Glass is off)
        let fill_visual = compositor.CreateSpriteVisual()?;
        fill_visual.SetSize(win_sz)?;
        let fill_brush = compositor.CreateColorBrushWithColor(color_argb(246, 9, 11, 16))?;
        fill_visual.SetBrush(&fill_brush)?;
        notch_container.Children()?.InsertAtTop(&fill_visual)?;

        // 2) HostBackdropBrush visual (real Windows 11 glass blur behind notch)
        let backdrop_visual = compositor.CreateSpriteVisual()?;
        backdrop_visual.SetSize(win_sz)?;
        let advanced_effects = UISettings::new()
            .and_then(|u| u.AdvancedEffectsEnabled())
            .unwrap_or(false);
        let glass_supported = if advanced_effects {
            if let Ok(hb) = compositor.CreateHostBackdropBrush() {
                let _ = backdrop_visual.SetBrush(&hb);
                true
            } else {
                false
            }
        } else {
            false
        };
        backdrop_visual.SetIsVisible(false)?;
        notch_container.Children()?.InsertAtTop(&backdrop_visual)?;

        // 3) Glass tint overlay (alpha = glass_tint %, default 40%)
        let tint_visual = compositor.CreateSpriteVisual()?;
        tint_visual.SetSize(win_sz)?;
        let tint_brush = compositor.CreateColorBrushWithColor(color_argb(102, 12, 15, 22))?;
        tint_visual.SetBrush(&tint_brush)?;
        tint_visual.SetIsVisible(false)?;
        notch_container.Children()?.InsertAtTop(&tint_visual)?;

        // 4) Cached surface visuals rasterized at effective scale (dpi_scale * size_scale)
        let compact_surface = gfx.create_surface(&graphics_device, 340.0, 44.0, eff)?;
        let compact_visual = make_surface_visual(&compositor, &compact_surface, 340.0 * eff, 44.0 * eff)?;
        notch_container.Children()?.InsertAtTop(&compact_visual)?;

        let page_a_surface = gfx.create_surface(&graphics_device, 520.0, 202.0, eff)?;
        let page_a_visual = make_surface_visual(&compositor, &page_a_surface, 520.0 * eff, 202.0 * eff)?;
        page_a_visual.SetOpacity(0.0)?;
        notch_container.Children()?.InsertAtTop(&page_a_visual)?;

        let page_b_surface = gfx.create_surface(&graphics_device, 520.0, 202.0, eff)?;
        let page_b_visual = make_surface_visual(&compositor, &page_b_surface, 520.0 * eff, 202.0 * eff)?;
        page_b_visual.SetOpacity(0.0)?;
        notch_container.Children()?.InsertAtTop(&page_b_visual)?;

        let blur_surface = gfx.create_surface(&graphics_device, 520.0, 202.0, eff)?;
        let blur_visual = make_surface_visual(&compositor, &blur_surface, 520.0 * eff, 202.0 * eff)?;
        blur_visual.SetOpacity(0.0)?;
        notch_container.Children()?.InsertAtTop(&blur_visual)?;

        // 5) Compositor-driven 3-bar equalizer (ScalarKeyFrameAnimation on Scale.Y — 0% CPU!)
        let eq_colors = [
            color_argb(255, 226, 232, 240),
            color_argb(255, 148, 163, 184),
            color_argb(255, 226, 232, 240),
        ];
        let mut bars = Vec::with_capacity(3);
        for col in eq_colors {
            let b = compositor.CreateSpriteVisual()?;
            b.SetSize(Vector2 { X: 2.5 * eff, Y: 12.0 * eff })?;
            b.SetCenterPoint(Vector3 { X: 1.25 * eff, Y: 12.0 * eff, Z: 0.0 })?;
            b.SetScale(Vector3 { X: 1.0, Y: 0.3, Z: 1.0 })?;
            let br = compositor.CreateColorBrushWithColor(col)?;
            b.SetBrush(&br)?;
            notch_container.Children()?.InsertAtTop(&b)?;
            bars.push(b);
        }
        let eq_bars: [SpriteVisual; 3] = bars.try_into().unwrap();

        Ok(Self {
            dispatcher,
            compositor,
            target,
            graphics_device,
            root,
            shadow_visual,
            shadow,
            shadow_mask_surface,
            notch_container,
            clip_geo,
            clip,
            fill_visual,
            fill_brush,
            backdrop_visual,
            tint_visual,
            tint_brush,
            compact_visual,
            compact_surface,
            page_a_visual,
            page_a_surface,
            page_b_visual,
            page_b_surface,
            blur_visual,
            blur_surface,
            eq_bars,
            eq_running: false,
            glass_supported,
            dpi_scale,
            size_scale,
        })
    }

    pub fn effective_scale(&self) -> f32 {
        self.dpi_scale * self.size_scale
    }

    /// Updates ONLY compositor geometry + sibling DropShadow bounds (zero redraw!).
    /// `w_dip`, `h_dip`, `radius_dip` are already multiplied by `size_scale`.
    pub fn set_notch_geometry(
        &self,
        win_w_dip: f32,
        w_dip: f32,
        h_dip: f32,
        radius_dip: f32,
        classic: bool,
    ) {
        let dpi = self.dpi_scale;
        let sc = self.size_scale;
        let x_dip = (win_w_dip - w_dip) * 0.5;
        let (geo_y_dip, geo_h_dip) = if classic {
            // Classic attached to top edge: hide top rounded corners above y = 0
            (-radius_dip, h_dip + radius_dip)
        } else {
            // Floating pill: margin below top edge, all 4 corners rounded
            (8.0 * sc, h_dip)
        };

        let _ = self.clip_geo.SetOffset(Vector2 { X: x_dip * dpi, Y: geo_y_dip * dpi });
        let _ = self.clip_geo.SetSize(Vector2 { X: w_dip * dpi, Y: geo_h_dip * dpi });
        let _ = self.clip_geo.SetCornerRadius(Vector2 { X: radius_dip * dpi, Y: radius_dip * dpi });

        // Sibling shadow visual tracks the exact rounded notch shape behind notch_container
        let _ = self.shadow_visual.SetOffset(Vector3 { X: x_dip * dpi, Y: geo_y_dip * dpi, Z: 0.0 });
        let _ = self.shadow_visual.SetSize(Vector2 { X: w_dip * dpi, Y: geo_h_dip * dpi });

        // Align compact surface (340 * size_scale wide) to notch top-center
        let content_y_dip = if classic { 0.0 } else { 8.0 * sc };
        let compact_x_dip = (win_w_dip - 340.0 * sc) * 0.5;
        let _ = self.compact_visual.SetOffset(Vector3 {
            X: compact_x_dip * dpi,
            Y: content_y_dip * dpi,
            Z: 0.0,
        });

        // Position 3-bar compositor equalizer inside left side of notch header
        let eq_x = x_dip + 16.0 * sc;
        let eq_y = content_y_dip + 11.0 * sc;
        for (i, bar) in self.eq_bars.iter().enumerate() {
            let _ = bar.SetOffset(Vector3 {
                X: (eq_x + i as f32 * 4.5 * sc) * dpi,
                Y: eq_y * dpi,
                Z: 0.0,
            });
        }
    }

    /// Updates visual properties (Opacity, Scale, Offset) during open/close & page slide without redrawing!
    pub fn set_transition_props(
        &self,
        win_w_dip: f32,
        classic: bool,
        open_t: f32,
        slide_t: f32,
        slide_dir: f32,
        motion_blur: bool,
        page_b_active: bool,
    ) {
        let dpi = self.dpi_scale;
        let sc = self.size_scale;
        let eff = dpi * sc;
        let top_y = if classic { 0.0 } else { 8.0 * sc };
        let page_w_dip = 520.0 * sc;
        let page_x = (win_w_dip - page_w_dip) * 0.5;

        let compact_op = 1.0 - smoothstep(0.0, 0.35, open_t);
        let page_op = smoothstep(0.35, 0.85, open_t);
        let scale = lerp(0.96, 1.0, open_t);
        let offset_y = lerp(-8.0 * sc, 0.0, open_t);

        let _ = self.compact_visual.SetOpacity(compact_op);

        // CenterPoint at top-center of scaled surface for natural expansion downward from top edge
        let cp = Vector3 { X: 260.0 * eff, Y: 0.0, Z: 0.0 };
        let sc_v = Vector3 { X: scale, Y: scale, Z: 1.0 };
        let _ = self.page_a_visual.SetCenterPoint(cp);
        let _ = self.page_b_visual.SetCenterPoint(cp);
        let _ = self.blur_visual.SetCenterPoint(cp);
        let _ = self.page_a_visual.SetScale(sc_v);
        let _ = self.page_b_visual.SetScale(sc_v);
        let _ = self.blur_visual.SetScale(sc_v);

        let blur_op = if motion_blur && open_t > 0.01 && open_t < 0.99 {
            page_op * (1.0 - smoothstep(0.40, 1.0, open_t))
        } else {
            0.0
        };
        let sharp_mult = if motion_blur && open_t < 0.99 {
            smoothstep(0.40, 1.0, open_t)
        } else {
            1.0
        };

        if page_b_active && slide_t < 0.999 {
            let ax = page_x - slide_dir * slide_t * page_w_dip * 0.30;
            let bx = page_x + slide_dir * (1.0 - slide_t) * page_w_dip * 0.30;
            let _ = self.page_a_visual.SetOffset(Vector3 { X: ax * dpi, Y: (top_y + offset_y) * dpi, Z: 0.0 });
            let _ = self.page_b_visual.SetOffset(Vector3 { X: bx * dpi, Y: (top_y + offset_y) * dpi, Z: 0.0 });
            let _ = self.page_a_visual.SetOpacity(page_op * sharp_mult * (1.0 - slide_t));
            let _ = self.page_b_visual.SetOpacity(page_op * sharp_mult * slide_t);
        } else {
            let _ = self.page_a_visual.SetOffset(Vector3 { X: page_x * dpi, Y: (top_y + offset_y) * dpi, Z: 0.0 });
            let _ = self.page_a_visual.SetOpacity(page_op * sharp_mult);
            let _ = self.page_b_visual.SetOpacity(0.0);
        }

        let _ = self.blur_visual.SetOffset(Vector3 { X: page_x * dpi, Y: (top_y + offset_y) * dpi, Z: 0.0 });
        let _ = self.blur_visual.SetOpacity(blur_op);
    }

    pub fn apply_backdrop_style(&self, glass_on: bool, glass_tint_pct: u8, theme: &str) {
        let use_glass = glass_on && self.glass_supported;
        let _ = self.backdrop_visual.SetIsVisible(use_glass);
        let _ = self.tint_visual.SetIsVisible(use_glass);
        let _ = self.fill_visual.SetIsVisible(!use_glass);

        let (r, g, b) = match theme {
            "Midnight" => (10, 15, 30),
            "WarmSlate" => (22, 22, 27),
            "FrostedGlass" => (15, 20, 30),
            _ => (9, 11, 16), // Obsidian
        };
        let tint_alpha = ((glass_tint_pct.clamp(15, 95) as f32 / 100.0) * 255.0).round() as u8;
        let _ = self.fill_brush.SetColor(color_argb(246, r, g, b));
        let _ = self.tint_brush.SetColor(color_argb(tint_alpha, r, g, b));
    }

    /// Starts/stops compositor-driven ScalarKeyFrameAnimation on equalizer bars (0% CPU).
    pub fn set_equalizer_playing(&mut self, playing: bool, visible: bool) {
        for bar in &self.eq_bars {
            let _ = bar.SetIsVisible(visible);
        }
        if playing && !self.eq_running {
            let durations_ms = [700_i64, 900, 1100];
            let peaks = [0.95_f32, 1.0, 0.85];
            for (i, bar) in self.eq_bars.iter().enumerate() {
                if let Ok(anim) = self.compositor.CreateScalarKeyFrameAnimation() {
                    let _ = anim.InsertKeyFrame(0.0, 0.30);
                    let _ = anim.InsertKeyFrame(0.5, peaks[i]);
                    let _ = anim.InsertKeyFrame(1.0, 0.30);
                    let _ = anim.SetDuration(TimeSpan { Duration: durations_ms[i] * 10_000 });
                    let _ = anim.SetIterationBehavior(AnimationIterationBehavior::Forever);
                    let _ = bar.StartAnimation(h!("Scale.Y"), &anim);
                }
            }
            self.eq_running = true;
        } else if !playing && self.eq_running {
            for bar in &self.eq_bars {
                let _ = bar.StopAnimation(h!("Scale.Y"));
                let _ = bar.SetScale(Vector3 { X: 1.0, Y: 0.30, Z: 1.0 });
            }
            self.eq_running = false;
        }
    }

    /// Smooth 150ms compositor fade for fullscreen hide/show (0% CPU).
    pub fn animate_root_opacity(&self, target: f32) {
        if let Ok(anim) = self.compositor.CreateScalarKeyFrameAnimation() {
            let _ = anim.InsertKeyFrame(1.0, target);
            let _ = anim.SetDuration(TimeSpan { Duration: 150 * 10_000 });
            let _ = self.root.StartAnimation(h!("Opacity"), &anim);
        } else {
            let _ = self.root.SetOpacity(target);
        }
    }

    pub fn swap_pages(&mut self) {
        std::mem::swap(&mut self.page_a_visual, &mut self.page_b_visual);
        std::mem::swap(&mut self.page_a_surface, &mut self.page_b_surface);
    }

    /// Reallocates surfaces and updates visual sizes when DPI or `size_scale` (100/115/130/150%) changes.
    pub fn update_scale(&mut self, gfx: &GfxDevice, new_dpi: f32, new_size_scale: f32) -> Result<()> {
        self.dpi_scale = new_dpi;
        self.size_scale = new_size_scale;
        let eff = new_dpi * new_size_scale;
        let (win_w_dip, win_h_dip) = fixed_win_size_dip(new_size_scale);
        let win_sz = Vector2 {
            X: (win_w_dip * new_dpi).round(),
            Y: (win_h_dip * new_dpi).round(),
        };
        self.root.SetSize(win_sz)?;
        self.notch_container.SetSize(win_sz)?;
        self.fill_visual.SetSize(win_sz)?;
        self.backdrop_visual.SetSize(win_sz)?;
        self.tint_visual.SetSize(win_sz)?;
        self.shadow.SetBlurRadius(20.0 * new_dpi)?;
        self.shadow.SetOffset(Vector3 { X: 0.0, Y: 5.0 * new_dpi, Z: 0.0 })?;

        self.compact_surface = gfx.create_surface(&self.graphics_device, 340.0, 44.0, eff)?;
        rebind_surface(&self.compositor, &self.compact_visual, &self.compact_surface, 340.0 * eff, 44.0 * eff)?;
        self.page_a_surface = gfx.create_surface(&self.graphics_device, 520.0, 202.0, eff)?;
        rebind_surface(&self.compositor, &self.page_a_visual, &self.page_a_surface, 520.0 * eff, 202.0 * eff)?;
        self.page_b_surface = gfx.create_surface(&self.graphics_device, 520.0, 202.0, eff)?;
        rebind_surface(&self.compositor, &self.page_b_visual, &self.page_b_surface, 520.0 * eff, 202.0 * eff)?;
        self.blur_surface = gfx.create_surface(&self.graphics_device, 520.0, 202.0, eff)?;
        rebind_surface(&self.compositor, &self.blur_visual, &self.blur_surface, 520.0 * eff, 202.0 * eff)?;

        for bar in &self.eq_bars {
            bar.SetSize(Vector2 { X: 2.5 * eff, Y: 12.0 * eff })?;
            bar.SetCenterPoint(Vector3 { X: 1.25 * eff, Y: 12.0 * eff, Z: 0.0 })?;
        }
        Ok(())
    }
}

fn make_surface_visual(
    compositor: &Compositor,
    surface: &CompositionDrawingSurface,
    w_px: f32,
    h_px: f32,
) -> Result<SpriteVisual> {
    let vis = compositor.CreateSpriteVisual()?;
    rebind_surface(compositor, &vis, surface, w_px, h_px)?;
    Ok(vis)
}

fn rebind_surface(
    compositor: &Compositor,
    vis: &SpriteVisual,
    surface: &CompositionDrawingSurface,
    w_px: f32,
    h_px: f32,
) -> Result<()> {
    let brush: CompositionSurfaceBrush = compositor.CreateSurfaceBrushWithSurface(surface)?;
    brush.SetStretch(CompositionStretch::Fill)?;
    vis.SetBrush(&brush)?;
    vis.SetSize(Vector2 { X: w_px, Y: h_px })?;
    Ok(())
}

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, WNDCLASSEXW,
        WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_POPUP,
    };

    #[test]
    fn compositor_surface_draw_and_scale_smoke() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            );
            let hinst = GetModuleHandleW(None).unwrap();
            let cls: Vec<u16> = "IntipCompDiagCls\0".encode_utf16().collect();
            unsafe extern "system" fn dummy_proc(
                h: HWND,
                m: u32,
                w: windows::Win32::Foundation::WPARAM,
                l: windows::Win32::Foundation::LPARAM,
            ) -> windows::Win32::Foundation::LRESULT {
                DefWindowProcW(h, m, w, l)
            }
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(dummy_proc),
                hInstance: hinst.into(),
                lpszClassName: windows::core::PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                windows::core::PCWSTR(cls.as_ptr()),
                windows::core::PCWSTR(cls.as_ptr()),
                WS_POPUP,
                0,
                0,
                692,
                242,
                None,
                None,
                hinst,
                None,
            )
            .unwrap();

            let gfx = GfxDevice::new().expect("GfxDevice::new failed");
            let mut comp = NotchCompositor::new(hwnd, &gfx, 1.0, 1.0).expect("NotchCompositor::new failed");

            let r1 = gfx.draw_to_surface(&comp.compact_surface, comp.effective_scale(), |c| {
                c.fill_rounded_rect(10.0, 10.0, 50.0, 20.0, 4.0, rgba(255, 255, 255, 1.0));
            });
            assert!(r1.is_ok(), "compact draw_to_surface failed: {:?}", r1);

            // Verify 150% size_scale cleanly resizes root, shadow, and surfaces without clipping
            comp.update_scale(&gfx, 1.0, 1.5).expect("update_scale 150% failed");
            let sz = comp.page_a_visual.Size().unwrap();
            assert!((sz.X - 780.0).abs() < 1.0 && (sz.Y - 303.0).abs() < 1.0);
            let r2 = gfx.draw_to_surface(&comp.page_a_surface, comp.effective_scale(), |c| {
                c.fill_rounded_rect(10.0, 10.0, 50.0, 20.0, 4.0, rgba(255, 255, 255, 1.0));
            });
            assert!(r2.is_ok(), "scaled page_a draw_to_surface failed: {:?}", r2);

            drop(comp);
            drop(gfx);
            let _ = DestroyWindow(hwnd);
        }
    }
}
