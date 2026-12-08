#![allow(dead_code)]

use crate::platform::gfx::{create_concave_notch_geometry, GfxDevice};
use crate::platform::window::fixed_window_dip;
use windows::core::{h, implement, Interface, Result};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::TimeSpan;
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::System::DispatcherQueueController;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    AnimationIterationBehavior, CompositionColorBrush, CompositionDrawingSurface,
    CompositionGeometricClip, CompositionGraphicsDevice, CompositionPath,
    CompositionPathGeometry, CompositionRoundedRectangleGeometry, CompositionStretch,
    CompositionSurfaceBrush, Compositor, ContainerVisual, DropShadow, SpriteVisual,
};
use windows::UI::ViewManagement::UISettings;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::{ID2D1Factory, ID2D1Geometry};
use windows::Win32::System::WinRT::Composition::{ICompositorDesktopInterop, ICompositorInterop};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGeometrySource2DInterop, IGeometrySource2DInterop_Impl,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, RoInitialize, DQTAT_COM_STA,
    DQTYPE_THREAD_CURRENT, RO_INIT_SINGLETHREADED,
};

pub const COMPACT_SURF_W: f32 = 480.0;
pub const COMPACT_SURF_H: f32 = 72.0;
pub const PAGE_SURF_W: f32 = 648.0;
pub const PAGE_SURF_H: f32 = 280.0;

pub fn surface_px_size(w_dip: f32, h_dip: f32, eff_scale: f32) -> (f32, f32) {
    ((w_dip * eff_scale).round().max(8.0), (h_dip * eff_scale).round().max(8.0))
}

pub fn surface_origin_px(win_w_dip: f32, surf_w_dip: f32, dpi_scale: f32, size_scale: f32) -> f32 {
    let win_w_px = (win_w_dip * dpi_scale).round();
    let (surf_w_px, _) = surface_px_size(surf_w_dip, 8.0, dpi_scale * size_scale);
    ((win_w_px - surf_w_px) * 0.5).round()
}

pub fn color_argb(a: u8, r: u8, g: u8, b: u8) -> Color {
    Color { A: a, R: r, G: g, B: b }
}

#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct D2dGeometrySource(ID2D1Geometry);

impl IGeometrySource2D_Impl for D2dGeometrySource_Impl {}

impl IGeometrySource2DInterop_Impl for D2dGeometrySource_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }

    fn TryGetGeometryUsingFactory(&self, _factory: Option<&ID2D1Factory>) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
}

/// GPU visual tree: sibling DropShadow behind clipped notch_container with 5-bar waveform.
pub struct NotchCompositor {
    pub dispatcher: DispatcherQueueController,
    pub compositor: Compositor,
    pub target: DesktopWindowTarget,
    pub graphics_device: CompositionGraphicsDevice,
    pub root: ContainerVisual,
    pub shadow_visual: SpriteVisual,
    pub shadow: DropShadow,
    pub notch_container: ContainerVisual,
    pub round_clip_geo: CompositionRoundedRectangleGeometry,
    pub round_clip: CompositionGeometricClip,
    pub path_clip_geo: CompositionPathGeometry,
    pub path_clip: CompositionGeometricClip,
    pub using_path_clip: bool,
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
    pub eq_bars: [SpriteVisual; 5],
    pub eq_running: bool,
    pub glass_supported: bool,
    pub dpi_scale: f32,
    pub size_scale: f32,
    last_geom_key: Option<(i32, i32, i32, i32, i32, i32, bool)>,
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

        let (win_w_dip, win_h_dip) = fixed_window_dip(size_scale);
        let win_sz = Vector2 {
            X: (win_w_dip * dpi_scale).round(),
            Y: (win_h_dip * dpi_scale).round(),
        };
        let eff_scale = dpi_scale * size_scale;

        let root = compositor.CreateContainerVisual()?;
        root.SetSize(win_sz)?;
        target.SetRoot(&root)?;

        let shadow_visual = compositor.CreateSpriteVisual()?;
        let shadow = compositor.CreateDropShadow()?;
        shadow.SetColor(color_argb(120, 0, 0, 0))?;
        shadow.SetBlurRadius(22.0 * dpi_scale)?;
        shadow.SetOffset(Vector3 { X: 0.0, Y: 5.0 * dpi_scale, Z: 0.0 })?;
        shadow_visual.SetShadow(&shadow)?;
        let shadow_brush = compositor.CreateColorBrushWithColor(color_argb(0, 0, 0, 0))?;
        shadow_visual.SetBrush(&shadow_brush)?;
        root.Children()?.InsertAtTop(&shadow_visual)?;

        let notch_container = compositor.CreateContainerVisual()?;
        notch_container.SetSize(win_sz)?;
        let round_clip_geo = compositor.CreateRoundedRectangleGeometry()?;
        let round_clip = compositor.CreateGeometricClipWithGeometry(&round_clip_geo)?;
        let path_clip_geo = compositor.CreatePathGeometry()?;
        let path_clip = compositor.CreateGeometricClipWithGeometry(&path_clip_geo)?;
        notch_container.SetClip(&path_clip)?;
        root.Children()?.InsertAtTop(&notch_container)?;

        let fill_visual = compositor.CreateSpriteVisual()?;
        fill_visual.SetSize(win_sz)?;
        let fill_brush = compositor.CreateColorBrushWithColor(color_argb(255, 0, 0, 0))?;
        fill_visual.SetBrush(&fill_brush)?;
        notch_container.Children()?.InsertAtTop(&fill_visual)?;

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

        let tint_visual = compositor.CreateSpriteVisual()?;
        tint_visual.SetSize(win_sz)?;
        let tint_brush = compositor.CreateColorBrushWithColor(color_argb(102, 12, 15, 22))?;
        tint_visual.SetBrush(&tint_brush)?;
        tint_visual.SetIsVisible(false)?;
        notch_container.Children()?.InsertAtTop(&tint_visual)?;

        let (compact_w_px, compact_h_px) = surface_px_size(COMPACT_SURF_W, COMPACT_SURF_H, eff_scale);
        let (page_w_px, page_h_px) = surface_px_size(PAGE_SURF_W, PAGE_SURF_H, eff_scale);

        let compact_surface = gfx.create_surface(&graphics_device, COMPACT_SURF_W, COMPACT_SURF_H, eff_scale)?;
        let compact_visual = make_surface_visual(&compositor, &compact_surface, compact_w_px, compact_h_px)?;
        notch_container.Children()?.InsertAtTop(&compact_visual)?;

        let page_a_surface = gfx.create_surface(&graphics_device, PAGE_SURF_W, PAGE_SURF_H, eff_scale)?;
        let page_a_visual = make_surface_visual(&compositor, &page_a_surface, page_w_px, page_h_px)?;
        page_a_visual.SetOpacity(0.0)?;
        notch_container.Children()?.InsertAtTop(&page_a_visual)?;

        let page_b_surface = gfx.create_surface(&graphics_device, PAGE_SURF_W, PAGE_SURF_H, eff_scale)?;
        let page_b_visual = make_surface_visual(&compositor, &page_b_surface, page_w_px, page_h_px)?;
        page_b_visual.SetOpacity(0.0)?;
        notch_container.Children()?.InsertAtTop(&page_b_visual)?;

        let blur_surface = gfx.create_surface(&graphics_device, PAGE_SURF_W, PAGE_SURF_H, eff_scale)?;
        let blur_visual = make_surface_visual(&compositor, &blur_surface, page_w_px, page_h_px)?;
        blur_visual.SetOpacity(0.0)?;
        notch_container.Children()?.InsertAtTop(&blur_visual)?;

        let eq_brush = compositor.CreateColorBrushWithColor(color_argb(240, 244, 247, 252))?;
        let mut eq_bars = Vec::with_capacity(5);
        for _ in 0..5 {
            let bar = compositor.CreateSpriteVisual()?;
            bar.SetBrush(&eq_brush)?;
            bar.SetSize(Vector2 { X: 2.1 * eff_scale, Y: 13.0 * eff_scale })?;
            bar.SetCenterPoint(Vector3 { X: 1.05 * eff_scale, Y: 6.5 * eff_scale, Z: 0.0 })?;
            bar.SetScale(Vector3 { X: 1.0, Y: 0.28, Z: 1.0 })?;
            bar.SetIsVisible(false)?;
            notch_container.Children()?.InsertAtTop(&bar)?;
            eq_bars.push(bar);
        }

        Ok(Self {
            dispatcher,
            compositor,
            target,
            graphics_device,
            root,
            shadow_visual,
            shadow,
            notch_container,
            round_clip_geo,
            round_clip,
            path_clip_geo,
            path_clip,
            using_path_clip: true,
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
            eq_bars: eq_bars.try_into().unwrap(),
            eq_running: false,
            glass_supported,
            dpi_scale,
            size_scale,
            last_geom_key: None,
        })
    }

    pub fn trim_resources(&self, gfx: &GfxDevice) {
        gfx.trim_gpu_memory();
    }

    pub fn set_notch_geometry(
        &mut self,
        gfx: &GfxDevice,
        win_w_dip: f32,
        w_dip: f32,
        h_dip: f32,
        r_dip: f32,
        ear_dip: f32,
        classic: bool,
    ) {
        let s = self.dpi_scale;
        let x_dip = (win_w_dip - w_dip) * 0.5;
        let top_dip = if classic { 0.0 } else { 8.0 };

        let left_px = x_dip * s;
        let top_px = (top_dip * s).round();
        let w_px = w_dip * s;
        let h_px = h_dip * s;
        let r_px = (r_dip * s).max(1.0);
        let ear_px = (ear_dip * s).max(2.0);

        let key = (
            (left_px * 20.0).round() as i32,
            (top_px * 20.0).round() as i32,
            (w_px * 20.0).round() as i32,
            (h_px * 20.0).round() as i32,
            (r_px * 20.0).round() as i32,
            (ear_px * 20.0).round() as i32,
            classic,
        );
        if self.last_geom_key == Some(key) {
            return;
        }
        self.last_geom_key = Some(key);

        if classic {
            if !self.using_path_clip {
                let _ = self.notch_container.SetClip(&self.path_clip);
                self.using_path_clip = true;
            }
            if let Ok(path_geo) = create_concave_notch_geometry(&gfx.d2d_factory, left_px, 0.0, w_px, h_px, r_px, ear_px) {
                let geom: ID2D1Geometry = path_geo.into();
                let src: IGeometrySource2D = D2dGeometrySource(geom).into();
                if let Ok(comp_path) = CompositionPath::Create(&src) {
                    let _ = self.path_clip_geo.SetPath(&comp_path);
                }
            }
        } else {
            if self.using_path_clip {
                let _ = self.notch_container.SetClip(&self.round_clip);
                self.using_path_clip = false;
            }
            let _ = self.round_clip_geo.SetOffset(Vector2 { X: left_px, Y: top_px });
            let _ = self.round_clip_geo.SetSize(Vector2 { X: w_px, Y: h_px });
            let _ = self.round_clip_geo.SetCornerRadius(Vector2 { X: r_px, Y: r_px });
        }

        let pad = (4.0 * s).round();
        let _ = self.shadow_visual.SetOffset(Vector3 {
            X: left_px + pad,
            Y: top_px + pad,
            Z: 0.0,
        });
        let _ = self.shadow_visual.SetSize(Vector2 {
            X: (w_px - pad * 2.0).max(8.0),
            Y: (h_px - pad * 2.0).max(8.0),
        });
    }

    pub fn set_transition_props(
        &self,
        win_w_dip: f32,
        classic: bool,
        page_w_dip: f32,
        live_scale_ratio: f32,
        open_t: f32,
        slide_t: f32,
        slide_dir: f32,
        motion_blur: bool,
        page_b_slide: bool,
        scrub_offset: Option<f32>,
        scrub_canceling: bool,
        morph_fade_t: Option<f32>,
    ) {
        let s = self.dpi_scale;
        let sc_mult = self.size_scale;
        let eff = s * sc_mult;
        let top_y_px = (if classic { 0.0 } else { 8.0 } * s).round();

        let (compact_w_px, _) = surface_px_size(COMPACT_SURF_W, COMPACT_SURF_H, eff);
        let compact_x_px = surface_origin_px(win_w_dip, COMPACT_SURF_W, s, sc_mult);
        let ratio = live_scale_ratio.clamp(0.5, 1.5);
        let base_scale = if (ratio - 1.0).abs() < 0.001 { 1.0 } else { ratio };
        let _ = self.compact_visual.SetCenterPoint(Vector3 {
            X: (compact_w_px * 0.5).round(),
            Y: 0.0,
            Z: 0.0,
        });
        let _ = self.compact_visual.SetScale(Vector3 {
            X: base_scale,
            Y: base_scale,
            Z: 1.0,
        });
        let _ = self.compact_visual.SetOffset(Vector3 {
            X: compact_x_px,
            Y: top_y_px,
            Z: 0.0,
        });

        let compact_op = 1.0 - smoothstep(0.0, 0.26, open_t);
        let page_op = smoothstep(0.18, 0.76, open_t);
        let scale = base_scale;

        let _ = self.compact_visual.SetOpacity(compact_op);

        let (page_w_px, _) = surface_px_size(PAGE_SURF_W, PAGE_SURF_H, eff);
        let page_x_px = surface_origin_px(win_w_dip, PAGE_SURF_W, s, sc_mult);
        let cp = Vector3 { X: (page_w_px * 0.5).round(), Y: 0.0, Z: 0.0 };
        let sc = Vector3 { X: scale, Y: scale, Z: 1.0 };
        let _ = self.page_a_visual.SetCenterPoint(cp);
        let _ = self.page_b_visual.SetCenterPoint(cp);
        let _ = self.blur_visual.SetCenterPoint(cp);
        let _ = self.page_a_visual.SetScale(sc);
        let _ = self.page_b_visual.SetScale(sc);
        let _ = self.blur_visual.SetScale(sc);

        let blur_op = if motion_blur && open_t > 0.01 && open_t < 0.68 {
            page_op * (1.0 - smoothstep(0.22, 0.68, open_t))
        } else {
            0.0
        };
        let sharp_mult = if motion_blur && open_t < 0.68 {
            smoothstep(0.22, 0.68, open_t)
        } else {
            1.0
        };

        let slide_span_px = page_w_dip * 0.36 * s;
        let page_y_px = top_y_px;
        if let Some(off) = scrub_offset {
            if page_b_slide {
                let dir = if off >= 0.0 { 1.0 } else { -1.0 };
                let t = off.abs().clamp(0.0, 1.0);
                let ax = page_x_px - dir * t * slide_span_px;
                let bx = page_x_px + dir * (1.0 - t) * slide_span_px;
                let _ = self.page_a_visual.SetOffset(Vector3 { X: ax, Y: page_y_px, Z: 0.0 });
                let _ = self.page_b_visual.SetOffset(Vector3 { X: bx, Y: page_y_px, Z: 0.0 });
                let _ = self.page_a_visual.SetOpacity(page_op * sharp_mult * (1.0 - t * 0.85));
                let _ = self.page_b_visual.SetOpacity(page_op * sharp_mult * t);
            } else {
                // Edge rubber-band feedback when no neighbor exists in scrub direction
                let ax = page_x_px - off * page_w_dip * 0.16 * s;
                let _ = self.page_a_visual.SetOffset(Vector3 { X: ax, Y: page_y_px, Z: 0.0 });
                let _ = self.page_a_visual.SetOpacity(page_op * sharp_mult);
                let _ = self.page_b_visual.SetOpacity(0.0);
            }
        } else if let Some(mt) = morph_fade_t {
            let t = mt.clamp(0.0, 1.0);
            let out_op = 1.0 - smoothstep(0.0, 0.45, t);
            let in_op = smoothstep(0.22, 0.92, t);
            let _ = self.page_a_visual.SetOffset(Vector3 { X: page_x_px, Y: page_y_px, Z: 0.0 });
            let _ = self.page_b_visual.SetOffset(Vector3 { X: page_x_px, Y: page_y_px, Z: 0.0 });
            let _ = self.page_a_visual.SetOpacity(page_op * sharp_mult * out_op);
            let _ = self.page_b_visual.SetOpacity(page_op * sharp_mult * in_op);
        } else if (page_b_slide && !scrub_canceling) || (scrub_canceling && slide_t > 0.001) {
            if scrub_canceling && !page_b_slide {
                let ax = page_x_px - slide_dir * slide_t * page_w_dip * 0.16 * s;
                let _ = self.page_a_visual.SetOffset(Vector3 { X: ax, Y: page_y_px, Z: 0.0 });
                let _ = self.page_a_visual.SetOpacity(page_op * sharp_mult);
                let _ = self.page_b_visual.SetOpacity(0.0);
            } else {
                let ax = page_x_px - slide_dir * slide_t * slide_span_px;
                let bx = page_x_px + slide_dir * (1.0 - slide_t) * slide_span_px;
                let _ = self.page_a_visual.SetOffset(Vector3 { X: ax, Y: page_y_px, Z: 0.0 });
                let _ = self.page_b_visual.SetOffset(Vector3 { X: bx, Y: page_y_px, Z: 0.0 });
                let _ = self.page_a_visual.SetOpacity(page_op * sharp_mult * (1.0 - slide_t * if scrub_canceling { 0.85 } else { 1.0 }));
                let _ = self.page_b_visual.SetOpacity(page_op * sharp_mult * slide_t);
            }
        } else {
            let _ = self.page_a_visual.SetOffset(Vector3 { X: page_x_px, Y: page_y_px, Z: 0.0 });
            let _ = self.page_a_visual.SetOpacity(page_op * sharp_mult);
            let _ = self.page_b_visual.SetOpacity(0.0);
        }

        let _ = self.blur_visual.SetOffset(Vector3 { X: page_x_px, Y: page_y_px, Z: 0.0 });
        let _ = self.blur_visual.SetOpacity(blur_op);
    }

    pub fn apply_backdrop_style(&self, glass_on: bool, glass_tint_pct: u8, theme: &str) {
        let use_glass = (glass_on || theme == "FrostedGlass") && self.glass_supported;
        let _ = self.backdrop_visual.SetIsVisible(use_glass);
        let _ = self.tint_visual.SetIsVisible(use_glass);
        let _ = self.fill_visual.SetIsVisible(!use_glass);

        let (r, g, b) = match theme {
            "Midnight" => (10, 15, 30),
            "WarmSlate" => (22, 22, 27),
            "FrostedGlass" => (15, 20, 30),
            _ => (0, 0, 0),
        };
        let tint_alpha = ((glass_tint_pct.clamp(15, 95) as f32 / 100.0) * 255.0).round() as u8;
        let _ = self.fill_brush.SetColor(color_argb(255, r, g, b));
        let _ = self.tint_brush.SetColor(color_argb(tint_alpha, r, g, b));
        let _ = self.shadow.SetColor(color_argb(if use_glass { 72 } else { 125 }, 0, 0, 0));
    }

    pub fn set_equalizer_playing(&mut self, playing: bool, visible: bool) {
        for bar in &self.eq_bars {
            let _ = bar.SetIsVisible(visible);
        }
        if playing && !self.eq_running {
            let durations_ms = [520_i64, 680, 820, 640, 560];
            let peaks = [0.52_f32, 0.88, 1.0, 0.84, 0.48];
            let lows = [0.24_f32, 0.34, 0.40, 0.30, 0.24];
            for (i, bar) in self.eq_bars.iter().enumerate() {
                if let Ok(anim) = self.compositor.CreateScalarKeyFrameAnimation() {
                    let _ = anim.InsertKeyFrame(0.0, lows[i]);
                    let _ = anim.InsertKeyFrame(0.5, peaks[i]);
                    let _ = anim.InsertKeyFrame(1.0, lows[i]);
                    let _ = anim.SetDuration(TimeSpan { Duration: durations_ms[i] * 10_000 });
                    let _ = anim.SetIterationBehavior(AnimationIterationBehavior::Forever);
                    let _ = bar.StartAnimation(h!("Scale.Y"), &anim);
                }
            }
            self.eq_running = true;
        } else if !playing && self.eq_running {
            let rest = [0.26_f32, 0.40, 0.52, 0.36, 0.26];
            for (i, bar) in self.eq_bars.iter().enumerate() {
                let _ = bar.StopAnimation(h!("Scale.Y"));
                let _ = bar.SetScale(Vector3 { X: 1.0, Y: rest[i], Z: 1.0 });
            }
            self.eq_running = false;
        }
    }

    pub fn position_equalizer(
        &self,
        win_w_dip: f32,
        cur_w_dip: f32,
        cur_h_dip: f32,
        classic: bool,
        is_expanded: bool,
        raised_header: bool,
    ) {
        let s = self.dpi_scale;
        let sc = self.size_scale;
        let notch_left = (win_w_dip - cur_w_dip) * 0.5;
        let top_y = if classic { 0.0 } else { 8.0 };
        let x0 = if is_expanded {
            notch_left + cur_w_dip - 47.0 * sc
        } else {
            notch_left + cur_w_dip - 32.0 * sc
        };
        let y0 = if is_expanded {
            top_y + (if raised_header { 20.5 } else { 8.5 }) * sc
        } else {
            top_y + (cur_h_dip - 13.0 * sc) * 0.5
        };
        for (i, bar) in self.eq_bars.iter().enumerate() {
            let _ = bar.SetOffset(Vector3 {
                X: (x0 + (i as f32) * 3.6 * sc) * s,
                Y: (y0 * s).round(),
                Z: 0.0,
            });
        }
    }

    pub fn animate_root_opacity(&self, to_opacity: f32) {
        if let Ok(anim) = self.compositor.CreateScalarKeyFrameAnimation() {
            let _ = anim.InsertKeyFrame(1.0, to_opacity);
            let _ = anim.SetDuration(TimeSpan { Duration: 150 * 10_000 });
            let _ = self.root.StartAnimation(h!("Opacity"), &anim);
        } else {
            let _ = self.root.SetOpacity(to_opacity);
        }
    }

    pub fn set_root_opacity_immediate(&self, opacity: f32) {
        let _ = self.root.StopAnimation(h!("Opacity"));
        let _ = self.root.SetOpacity(opacity);
    }

    pub fn effective_scale(&self) -> f32 {
        self.dpi_scale * self.size_scale
    }

    pub fn swap_pages(&mut self) {
        std::mem::swap(&mut self.page_a_visual, &mut self.page_b_visual);
        std::mem::swap(&mut self.page_a_surface, &mut self.page_b_surface);
    }

    pub fn update_dpi_and_scale(&mut self, gfx: &GfxDevice, new_dpi: f32, new_scale: f32) -> Result<()> {
        self.dpi_scale = new_dpi;
        self.size_scale = new_scale;
        let (win_w_dip, win_h_dip) = fixed_window_dip(new_scale);
        let win_sz = Vector2 {
            X: (win_w_dip * new_dpi).round(),
            Y: (win_h_dip * new_dpi).round(),
        };
        let eff = new_dpi * new_scale;
        self.shadow.SetBlurRadius(22.0 * new_dpi)?;
        self.shadow.SetOffset(Vector3 { X: 0.0, Y: 5.0 * new_dpi, Z: 0.0 })?;
        self.root.SetSize(win_sz)?;
        self.notch_container.SetSize(win_sz)?;
        self.fill_visual.SetSize(win_sz)?;
        self.backdrop_visual.SetSize(win_sz)?;
        self.tint_visual.SetSize(win_sz)?;
        let (compact_w_px, compact_h_px) = surface_px_size(COMPACT_SURF_W, COMPACT_SURF_H, eff);
        let (page_w_px, page_h_px) = surface_px_size(PAGE_SURF_W, PAGE_SURF_H, eff);
        self.compact_surface = gfx.create_surface(&self.graphics_device, COMPACT_SURF_W, COMPACT_SURF_H, eff)?;
        rebind_surface(
            &self.compositor,
            &self.compact_visual,
            &self.compact_surface,
            compact_w_px,
            compact_h_px,
        )?;
        self.page_a_surface = gfx.create_surface(&self.graphics_device, PAGE_SURF_W, PAGE_SURF_H, eff)?;
        rebind_surface(
            &self.compositor,
            &self.page_a_visual,
            &self.page_a_surface,
            page_w_px,
            page_h_px,
        )?;
        self.page_b_surface = gfx.create_surface(&self.graphics_device, PAGE_SURF_W, PAGE_SURF_H, eff)?;
        rebind_surface(
            &self.compositor,
            &self.page_b_visual,
            &self.page_b_surface,
            page_w_px,
            page_h_px,
        )?;
        self.blur_surface = gfx.create_surface(&self.graphics_device, PAGE_SURF_W, PAGE_SURF_H, eff)?;
        rebind_surface(
            &self.compositor,
            &self.blur_visual,
            &self.blur_surface,
            page_w_px,
            page_h_px,
        )?;
        self.last_geom_key = None;
        for bar in &self.eq_bars {
            bar.SetSize(Vector2 { X: 2.1 * eff, Y: 13.0 * eff })?;
            bar.SetCenterPoint(Vector3 { X: 1.05 * eff, Y: 6.5 * eff, Z: 0.0 })?;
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
    let v = compositor.CreateSpriteVisual()?;
    v.SetSize(Vector2 { X: w_px, Y: h_px })?;
    rebind_surface(compositor, &v, surface, w_px, h_px)?;
    Ok(v)
}

fn rebind_surface(
    compositor: &Compositor,
    visual: &SpriteVisual,
    surface: &CompositionDrawingSurface,
    w_px: f32,
    h_px: f32,
) -> Result<()> {
    let brush: CompositionSurfaceBrush = compositor.CreateSurfaceBrushWithSurface(surface)?;
    brush.SetStretch(CompositionStretch::None)?;
    visual.SetSize(Vector2 { X: w_px, Y: h_px })?;
    visual.SetBrush(&brush)?;
    Ok(())
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::gfx::rgba;

    #[test]
    fn compositor_surface_draw_smoke() {
        unsafe {
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
        }
        let opts = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        };
        let _dq = unsafe { CreateDispatcherQueueController(opts) };
        let gfx = GfxDevice::new().expect("GfxDevice");
        let path_geo = create_concave_notch_geometry(&gfx.d2d_factory, 20.0, 0.0, 400.0, 180.0, 26.0, 17.0)
            .expect("create_concave_notch_geometry");
        let src: IGeometrySource2D = D2dGeometrySource(path_geo.into()).into();

        let is_ci = std::env::var_os("CI").is_some();
        let comp_res: Result<()> = (|| {
            let comp = Compositor::new()?;
            let interop: ICompositorInterop = comp.cast()?;
            let c_gfx = unsafe { interop.CreateGraphicsDevice(&gfx.d2d_device)? };
            let surf = gfx.create_surface(&c_gfx, 320.0, 64.0, 1.0)?;
            gfx.draw_to_surface(&surf, 1.0, |canvas| {
                canvas.fill_rounded_rect(0.0, 0.0, 320.0, 64.0, 14.0, rgba(0, 0, 0, 1.0));
                let px = vec![200u8; 16 * 16 * 4];
                canvas.draw_bgra_rounded(16, 16, &px, 8.0, 8.0, 48.0, 48.0, 8.0);
            })?;
            gfx.draw_to_surface(&surf, 1.0, |canvas| {
                let px = vec![200u8; 16 * 16 * 4];
                canvas.draw_bgra_rounded(16, 16, &px, 8.0, 8.0, 48.0, 48.0, 8.0);
            })?;
            let _comp_path = CompositionPath::Create(&src)?;
            Ok(())
        })();

        if let Err(e) = comp_res {
            if is_ci {
                eprintln!("Skipping Windows.UI.Composition smoke on headless CI: {e}");
            } else {
                panic!("Windows.UI.Composition smoke failed: {e:?}");
            }
        }
    }

    #[test]
    fn surface_geometry_is_pixel_aligned_across_scales() {
        for &size_scale in &[1.0f32, 1.15, 1.30, 1.50] {
            let (win_w, _) = fixed_window_dip(size_scale);
            assert_eq!(win_w.fract(), 0.0);
            assert_eq!((win_w as i32) % 2, 0, "window width should be even at scale {size_scale}");
            for &dpi in &[1.0f32, 1.25, 1.5] {
                let eff = dpi * size_scale;
                let (pw, ph) = surface_px_size(PAGE_SURF_W, PAGE_SURF_H, eff);
                assert_eq!(pw.fract(), 0.0);
                assert_eq!(ph.fract(), 0.0);
                let page_x = surface_origin_px(win_w, PAGE_SURF_W, dpi, size_scale);
                let compact_x = surface_origin_px(win_w, COMPACT_SURF_W, dpi, size_scale);
                assert_eq!(page_x.fract(), 0.0);
                assert_eq!(compact_x.fract(), 0.0);
            }
        }
    }

    #[test]
    fn compositor_repeated_surface_draws_are_atlas_invariant() {
        use crate::platform::gfx::{FontWeight, TextAlign};
        use crate::ui::icons;

        unsafe {
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
        }
        let opts = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        };
        let _dq = unsafe { CreateDispatcherQueueController(opts) };
        let gfx = GfxDevice::new().expect("GfxDevice");
        let is_ci = std::env::var_os("CI").is_some();

        let comp_res: Result<()> = (|| {
            let comp = Compositor::new()?;
            let interop: ICompositorInterop = comp.cast()?;
            let c_gfx = unsafe { interop.CreateGraphicsDevice(&gfx.d2d_device)? };
            let eff = 1.15f32;
            let surf = gfx.create_surface(&c_gfx, PAGE_SURF_W, PAGE_SURF_H, eff)?;
            let blur_surf = gfx.create_surface(&c_gfx, PAGE_SURF_W, PAGE_SURF_H, eff)?;

            for i in 0..3 {
                gfx.draw_to_surface(&surf, eff, |canvas| {
                    canvas.fill_rounded_rect(126.0, 0.0, 396.0, 172.0, 28.0, rgba(16, 18, 24, 1.0));
                    canvas.draw_fluent_icon(icons::SETTINGS, 150.0, 12.0, 24.0, 24.0, 13.0, rgba(255, 255, 255, 1.0));
                    canvas.draw_text(
                        &format!("Pomodoro {i}"),
                        180.0,
                        10.0,
                        140.0,
                        24.0,
                        13.0,
                        FontWeight::SemiBold,
                        TextAlign::Left,
                        false,
                        rgba(255, 255, 255, 1.0),
                    );
                })?;
            }
            gfx.draw_blurred_to_surface(&blur_surf, PAGE_SURF_W, 172.0, eff, 6.0, |canvas| {
                canvas.fill_rounded_rect(126.0, 0.0, 396.0, 172.0, 28.0, rgba(20, 24, 30, 1.0));
                canvas.draw_text(
                    "Mon 7 Dec 2026 11:45",
                    220.0,
                    12.0,
                    160.0,
                    24.0,
                    13.0,
                    FontWeight::Normal,
                    TextAlign::Center,
                    false,
                    rgba(255, 255, 255, 1.0),
                );
            })?;

            assert_eq!(gfx.cached_staging_counts(), (1, 1));
            gfx.trim_gpu_memory();
            assert_eq!(gfx.cached_staging_counts(), (0, 0));
            Ok(())
        })();

        if let Err(e) = comp_res {
            if is_ci {
                eprintln!("Skipping atlas invariance test on headless CI: {e}");
            } else {
                panic!("Atlas invariance test failed: {e:?}");
            }
        }
    }
}
