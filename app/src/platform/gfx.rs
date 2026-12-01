use std::path::Path;
use windows::core::{Interface, Result, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::{CompositionDrawingSurface, CompositionGraphicsDevice};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_OVER,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
    D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext,
    ID2D1Factory1, ID2D1LinearGradientBrush, ID2D1SolidColorBrush, ID2D1StrokeStyle1,
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_CAP_STYLE_ROUND,
    D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED, D2D1_COLOR_SPACE_SRGB,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_MAP_OPTIONS_READ,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES1, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Composition::ICompositionDrawingSurfaceInterop;

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

pub fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

#[derive(Debug, Clone, Copy)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy)]
pub enum FontWeight {
    Normal,
    SemiBold,
    Bold,
}

/// Shared D3D11 + Direct2D 1.1 + DirectWrite GPU device.
/// Draws onto cached Windows.UI.Composition surfaces (zero redraw per frame!)
/// and offscreen bitmaps (for motion blur & deterministic `--screenshot` PNG export).
pub struct GfxDevice {
    #[allow(dead_code)]
    pub d3d_device: ID3D11Device,
    #[allow(dead_code)]
    pub d3d_ctx: ID3D11DeviceContext,
    pub d2d_factory: ID2D1Factory1,
    pub d2d_device: ID2D1Device,
    pub offscreen_ctx: ID2D1DeviceContext,
    pub dwrite: IDWriteFactory,
    pub round_stroke: ID2D1StrokeStyle1,
}

impl GfxDevice {
    pub fn new() -> Result<Self> {
        let (d3d_device, d3d_ctx) = create_d3d11_device()?;
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let d2d_factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let d2d_device = unsafe { d2d_factory.CreateDevice(&dxgi_device)? };
        let offscreen_ctx =
            unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)? };
        unsafe {
            offscreen_ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let stroke_props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            ..Default::default()
        };
        let round_stroke = unsafe { d2d_factory.CreateStrokeStyle(&stroke_props, None)? };

        Ok(Self {
            d3d_device,
            d3d_ctx,
            d2d_factory,
            d2d_device,
            offscreen_ctx,
            dwrite,
            round_stroke,
        })
    }

    pub fn create_surface(
        &self,
        comp_gfx: &CompositionGraphicsDevice,
        w_dip: f32,
        h_dip: f32,
        dpi_scale: f32,
    ) -> Result<CompositionDrawingSurface> {
        let sz = Size {
            Width: (w_dip * dpi_scale).round().max(8.0),
            Height: (h_dip * dpi_scale).round().max(8.0),
        };
        comp_gfx.CreateDrawingSurface(
            sz,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )
    }

    /// Draws once into a cached Windows.UI.Composition surface in DIP coordinates.
    pub fn draw_to_surface<F, R>(&self, surface: &CompositionDrawingSurface, dpi_scale: f32, f: F) -> Result<R>
    where
        F: FnOnce(&D2dCanvas<'_>) -> R,
    {
        let interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut offset = POINT::default();
        let ctx: ID2D1DeviceContext = unsafe { interop.BeginDraw(None, &mut offset)? };
        unsafe {
            let dpi = 96.0 * dpi_scale;
            ctx.SetDpi(dpi, dpi);
            ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let tx = Matrix3x2::translation(offset.x as f32 / dpi_scale, offset.y as f32 / dpi_scale);
            ctx.SetTransform(&tx);
            ctx.Clear(Some(&rgba(0, 0, 0, 0.0)));
        }
        let canvas = D2dCanvas {
            ctx: &ctx,
            factory: &self.d2d_factory,
            dwrite: &self.dwrite,
            round_stroke: &self.round_stroke,
        };
        let res = f(&canvas);
        unsafe {
            interop.EndDraw()?;
        }
        Ok(res)
    }

    /// Draws content once to an offscreen bitmap and blurs it via CLSID_D2D1GaussianBlur
    /// into `blur_surface` so motion blur sharpens smoothly on GPU with zero per-frame redraws!
    pub fn draw_blurred_to_surface<F>(
        &self,
        blur_surface: &CompositionDrawingSurface,
        w_dip: f32,
        h_dip: f32,
        dpi_scale: f32,
        std_dev_dip: f32,
        f: F,
    ) -> Result<()>
    where
        F: FnOnce(&D2dCanvas<'_>),
    {
        let px_w = (w_dip * dpi_scale).round().max(8.0) as u32;
        let px_h = (h_dip * dpi_scale).round().max(8.0) as u32;
        let dpi = 96.0 * dpi_scale;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let bmp: ID2D1Bitmap1 = unsafe {
            self.offscreen_ctx
                .CreateBitmap(D2D_SIZE_U { width: px_w, height: px_h }, None, 0, &props)?
        };
        unsafe {
            self.offscreen_ctx.SetTarget(&bmp);
            self.offscreen_ctx.SetDpi(dpi, dpi);
            self.offscreen_ctx.BeginDraw();
            self.offscreen_ctx.SetTransform(&Matrix3x2::identity());
            self.offscreen_ctx.Clear(Some(&rgba(0, 0, 0, 0.0)));
        }
        let canvas = D2dCanvas {
            ctx: &self.offscreen_ctx,
            factory: &self.d2d_factory,
            dwrite: &self.dwrite,
            round_stroke: &self.round_stroke,
        };
        f(&canvas);
        unsafe {
            self.offscreen_ctx.EndDraw(None, None)?;
            self.offscreen_ctx.SetTarget(None);
        }

        // Draw blurred bitmap into composition blur_surface
        let interop: ICompositionDrawingSurfaceInterop = blur_surface.cast()?;
        let mut offset = POINT::default();
        let ctx: ID2D1DeviceContext = unsafe { interop.BeginDraw(None, &mut offset)? };
        unsafe {
            ctx.SetDpi(dpi, dpi);
            let tx = Matrix3x2::translation(offset.x as f32 / dpi_scale, offset.y as f32 / dpi_scale);
            ctx.SetTransform(&tx);
            ctx.Clear(Some(&rgba(0, 0, 0, 0.0)));
            if let Ok(effect) = ctx.CreateEffect(&CLSID_D2D1GaussianBlur) {
                effect.SetInput(0, &bmp, true);
                let sd = std_dev_dip.to_ne_bytes();
                let _ = effect.SetValue(
                    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                    windows::Win32::Graphics::Direct2D::D2D1_PROPERTY_TYPE_FLOAT,
                    &sd,
                );
                if let Ok(out_img) = effect.GetOutput() {
                    ctx.DrawImage(
                        &out_img,
                        None,
                        None,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        D2D1_COMPOSITE_MODE_SOURCE_OVER,
                    );
                }
            }
            interop.EndDraw()?;
        }
        Ok(())
    }

    /// Renders any notch state deterministically to an offscreen D2D bitmap and writes PNG.
    /// Uses the EXACT same Direct2D + DirectWrite drawing code as live mode!
    pub fn render_offscreen_png<F>(&self, path: &Path, w_dip: f32, h_dip: f32, dpi_scale: f32, f: F) -> Result<()>
    where
        F: FnOnce(&D2dCanvas<'_>),
    {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let px_w = (w_dip * dpi_scale).round().max(16.0) as u32;
        let px_h = (h_dip * dpi_scale).round().max(16.0) as u32;
        let dpi = 96.0 * dpi_scale;

        let target_props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let target_bmp = unsafe {
            self.offscreen_ctx
                .CreateBitmap(D2D_SIZE_U { width: px_w, height: px_h }, None, 0, &target_props)?
        };
        let read_props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let read_bmp = unsafe {
            self.offscreen_ctx
                .CreateBitmap(D2D_SIZE_U { width: px_w, height: px_h }, None, 0, &read_props)?
        };

        unsafe {
            self.offscreen_ctx.SetTarget(&target_bmp);
            self.offscreen_ctx.SetDpi(dpi, dpi);
            self.offscreen_ctx.BeginDraw();
            self.offscreen_ctx.SetTransform(&Matrix3x2::identity());
            self.offscreen_ctx.Clear(Some(&rgba(14, 18, 28, 1.0)));
        }
        let canvas = D2dCanvas {
            ctx: &self.offscreen_ctx,
            factory: &self.d2d_factory,
            dwrite: &self.dwrite,
            round_stroke: &self.round_stroke,
        };
        f(&canvas);
        unsafe {
            self.offscreen_ctx.EndDraw(None, None)?;
            self.offscreen_ctx.SetTarget(None);
            read_bmp.CopyFromBitmap(None, &target_bmp, None)?;
            let mapped = read_bmp.Map(D2D1_MAP_OPTIONS_READ)?;
            let pitch = mapped.pitch as usize;
            let mut rgba_bytes = vec![0u8; (px_w as usize) * (px_h as usize) * 4];
            for y in 0..(px_h as usize) {
                let srow = std::slice::from_raw_parts(mapped.bits.add(y * pitch), (px_w as usize) * 4);
                let drow = &mut rgba_bytes[y * (px_w as usize) * 4..(y + 1) * (px_w as usize) * 4];
                for x in 0..(px_w as usize) {
                    let i = x * 4;
                    drow[i] = srow[i + 2];
                    drow[i + 1] = srow[i + 1];
                    drow[i + 2] = srow[i];
                    drow[i + 3] = srow[i + 3];
                }
            }
            read_bmp.Unmap()?;
            let png = encode_png_rgba(px_w, px_h, &rgba_bytes);
            let _ = std::fs::write(path, png);
        }
        Ok(())
    }
}

/// Immediate-mode Direct2D + DirectWrite drawing helper operating on any ID2D1DeviceContext.
pub struct D2dCanvas<'a> {
    pub ctx: &'a ID2D1DeviceContext,
    pub factory: &'a ID2D1Factory1,
    pub dwrite: &'a IDWriteFactory,
    pub round_stroke: &'a ID2D1StrokeStyle1,
}

impl<'a> D2dCanvas<'a> {
    fn brush(&self, color: D2D1_COLOR_F) -> Result<ID2D1SolidColorBrush> {
        unsafe { self.ctx.CreateSolidColorBrush(&color, None) }
    }

    pub fn fill_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT { rect: rect_f(x, y, w, h), radiusX: radius, radiusY: radius };
            unsafe { self.ctx.FillRoundedRectangle(&rr, &b); }
        }
    }

    pub fn draw_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, stroke: f32, color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT { rect: rect_f(x, y, w, h), radiusX: radius, radiusY: radius };
            unsafe { self.ctx.DrawRoundedRectangle(&rr, &b, stroke, None); }
        }
    }

    pub fn fill_gradient_rounded_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        c0: D2D1_COLOR_F,
        c1: D2D1_COLOR_F,
        vertical: bool,
    ) {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: c0 },
            D2D1_GRADIENT_STOP { position: 1.0, color: c1 },
        ];
        unsafe {
            if let Ok(coll) = self.ctx.CreateGradientStopCollection(
                &stops,
                D2D1_COLOR_SPACE_SRGB,
                D2D1_COLOR_SPACE_SRGB,
                D2D1_BUFFER_PRECISION_8BPC_UNORM,
                D2D1_EXTEND_MODE_CLAMP,
                D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
            ) {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: pt(x, y),
                    endPoint: if vertical { pt(x, y + h) } else { pt(x + w, y + h) },
                };
                if let Ok(brush) = self.ctx.CreateLinearGradientBrush(&props, None, &coll) {
                    let rr = D2D1_ROUNDED_RECT { rect: rect_f(x, y, w, h), radiusX: radius, radiusY: radius };
                    let b: ID2D1LinearGradientBrush = brush;
                    self.ctx.FillRoundedRectangle(&rr, &b);
                }
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            let e = D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r, radiusY: r };
            unsafe { self.ctx.FillEllipse(&e, &b); }
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, stroke: f32, color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            unsafe { self.ctx.DrawLine(pt(x1, y1), pt(x2, y2), &b, stroke, self.round_stroke); }
        }
    }

    pub fn draw_arc_ring(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        stroke: f32,
        progress: f32,
        fg: D2D1_COLOR_F,
        track: D2D1_COLOR_F,
    ) {
        let e = D2D1_ELLIPSE { point: pt(cx, cy), radiusX: radius, radiusY: radius };
        if let Ok(tb) = self.brush(track) {
            unsafe { self.ctx.DrawEllipse(&e, &tb, stroke, None); }
        }
        let p = progress.clamp(0.0, 1.0);
        if p <= 0.005 {
            return;
        }
        if let Ok(fb) = self.brush(fg) {
            if p >= 0.995 {
                unsafe { self.ctx.DrawEllipse(&e, &fb, stroke, None); }
                return;
            }
            unsafe {
                if let Ok(geo) = self.factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        let start = pt(cx, cy - radius);
                        let angle = (p * 360.0 - 90.0).to_radians();
                        let end = pt(cx + radius * angle.cos(), cy + radius * angle.sin());
                        sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: end,
                            size: D2D_SIZE_F { width: radius, height: radius },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                            arcSize: if p > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        let _ = sink.Close();
                        self.ctx.DrawGeometry(&geo, &fb, stroke, self.round_stroke);
                    }
                }
            }
        }
    }

    pub fn fill_triangle(&self, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            unsafe {
                if let Ok(geo) = self.factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(p0.0, p0.1), D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(pt(p1.0, p1.1));
                        sink.AddLine(pt(p2.0, p2.1));
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        self.ctx.FillGeometry(&geo, &b, None);
                    }
                }
            }
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: FontWeight,
        align: TextAlign,
        wrap: bool,
        color: D2D1_COLOR_F,
    ) {
        self.draw_text_font(crate::ui::theme::ThemeTokens::FONT_UI, text, x, y, w, h, size, weight, align, wrap, color);
    }

    pub fn draw_text_font(
        &self,
        font_family: &str,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: FontWeight,
        align: TextAlign,
        wrap: bool,
        color: D2D1_COLOR_F,
    ) {
        let family: Vec<u16> = font_family.encode_utf16().chain(std::iter::once(0)).collect();
        let locale: Vec<u16> = "en-US\0".encode_utf16().collect();
        let dw_weight = match weight {
            FontWeight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
            FontWeight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            FontWeight::Bold => DWRITE_FONT_WEIGHT_BOLD,
        };
        unsafe {
            let fmt: Result<IDWriteTextFormat> = self.dwrite.CreateTextFormat(
                PCWSTR(family.as_ptr()),
                None,
                dw_weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                PCWSTR(locale.as_ptr()),
            );
            if let Ok(fmt) = fmt {
                let _ = fmt.SetTextAlignment(match align {
                    TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                    TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                    TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
                });
                let _ = fmt.SetParagraphAlignment(if wrap {
                    DWRITE_PARAGRAPH_ALIGNMENT_NEAR
                } else {
                    DWRITE_PARAGRAPH_ALIGNMENT_CENTER
                });
                let _ = fmt.SetWordWrapping(if wrap {
                    DWRITE_WORD_WRAPPING_WRAP
                } else {
                    DWRITE_WORD_WRAPPING_NO_WRAP
                });
                if let Ok(b) = self.brush(color) {
                    let wide: Vec<u16> = text.encode_utf16().collect();
                    let r = rect_f(x, y, w, h);
                    self.ctx.DrawText(
                        &wide,
                        &fmt,
                        &r,
                        &b,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
        }
    }
}

fn create_d3d11_device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    let levels = [D3D_FEATURE_LEVEL_11_0];
    let mut dev = None;
    let mut ctx = None;
    let res = unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            flags,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            Some(&mut ctx),
        )
    };
    if res.is_ok() {
        return Ok((dev.unwrap(), ctx.unwrap()));
    }
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_WARP,
            None,
            flags,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            Some(&mut ctx),
        )?;
    }
    Ok((dev.unwrap(), ctx.unwrap()))
}

fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row_bytes = (width as usize) * 4;
    let mut raw = Vec::with_capacity((row_bytes + 1) * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * row_bytes..(y + 1) * row_bytes]);
    }
    let mut zlib = Vec::with_capacity(raw.len() + (raw.len() / 65535 + 1) * 5 + 6);
    zlib.push(0x78);
    zlib.push(0x01);
    let mut offset = 0usize;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65535);
        zlib.push(if offset + len >= raw.len() { 0x01 } else { 0x00 });
        zlib.extend_from_slice(&(len as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in &raw {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    write_png_chunk(&mut out, b"IHDR", &ihdr);
    write_png_chunk(&mut out, b"IDAT", &zlib);
    write_png_chunk(&mut out, b"IEND", &[]);
    out
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in chunk_type.iter().chain(data.iter()) {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if (crc & 1) != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    out.extend_from_slice(&(!crc).to_be_bytes());
}
