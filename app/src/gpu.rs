#![allow(dead_code)]

use std::path::Path;
use windows::core::{Interface, Result, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1LinearGradientBrush, ID2D1SolidColorBrush, ID2D1StrokeStyle1, D2D1_ARC_SEGMENT,
    D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_BUFFER_PRECISION_8BPC_UNORM,
    D2D1_CAP_STYLE_ROUND, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED, D2D1_COLOR_SPACE_SRGB,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES1,
    D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

pub fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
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

/// Complete native GPU renderer: Direct3D 11 + DXGI SwapChainForComposition + Direct2D 1.1 + DirectComposition + DirectWrite.
/// Zero HTML, zero WebView — draws UI directly onto GPU surfaces just like Nusa.
pub struct GpuSurface {
    pub d3d_device: ID3D11Device,
    pub d3d_context: ID3D11DeviceContext,
    pub d2d_factory: ID2D1Factory1,
    #[allow(dead_code)]
    pub d2d_device: ID2D1Device,
    pub d2d_ctx: ID2D1DeviceContext,
    pub dwrite: IDWriteFactory,
    pub dcomp_device: IDCompositionDevice,
    #[allow(dead_code)]
    pub dcomp_target: IDCompositionTarget,
    #[allow(dead_code)]
    pub dcomp_visual: IDCompositionVisual,
    pub swap_chain: IDXGISwapChain1,
    pub target_bitmap: Option<ID2D1Bitmap1>,
    pub round_stroke: ID2D1StrokeStyle1,
    pub width_px: u32,
    pub height_px: u32,
    pub dpi_scale: f32,
}

impl GpuSurface {
    pub fn new(hwnd: HWND, width_px: u32, height_px: u32, dpi_scale: f32) -> Result<Self> {
        let w = width_px.max(16);
        let h = height_px.max(16);

        let (d3d_device, d3d_context) = create_d3d11_device()?;
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let dxgi_adapter = unsafe { dxgi_device.GetAdapter()? };
        let dxgi_factory: IDXGIFactory2 = unsafe { dxgi_adapter.GetParent()? };

        let d2d_factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let d2d_device = unsafe { d2d_factory.CreateDevice(&dxgi_device)? };
        let d2d_ctx = unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)? };

        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };

        let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };
        let swap_chain =
            unsafe { dxgi_factory.CreateSwapChainForComposition(&d3d_device, &sc_desc, None)? };

        let dcomp_device: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi_device)? };
        let dcomp_target = unsafe { dcomp_device.CreateTargetForHwnd(hwnd, true)? };
        let dcomp_visual = unsafe { dcomp_device.CreateVisual()? };
        unsafe {
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp_device.Commit()?;
        }

        let stroke_props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            ..Default::default()
        };
        let round_stroke = unsafe { d2d_factory.CreateStrokeStyle(&stroke_props, None)? };

        let mut surf = Self {
            d3d_device,
            d3d_context,
            d2d_factory,
            d2d_device,
            d2d_ctx,
            dwrite,
            dcomp_device,
            dcomp_target,
            dcomp_visual,
            swap_chain,
            target_bitmap: None,
            round_stroke,
            width_px: w,
            height_px: h,
            dpi_scale: dpi_scale.max(1.0),
        };
        surf.bind_backbuffer()?;
        Ok(surf)
    }

    fn bind_backbuffer(&mut self) -> Result<()> {
        unsafe {
            self.d2d_ctx.SetTarget(None);
            self.target_bitmap = None;
            let surface: IDXGISurface = self.swap_chain.GetBuffer(0)?;
            let dpi = 96.0 * self.dpi_scale;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bmp = self.d2d_ctx.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
            self.d2d_ctx.SetTarget(&bmp);
            self.d2d_ctx.SetDpi(dpi, dpi);
            self.target_bitmap = Some(bmp);
        }
        Ok(())
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi_scale: f32) -> Result<()> {
        let w = width_px.max(16);
        let h = height_px.max(16);
        if w == self.width_px && h == self.height_px && (dpi_scale - self.dpi_scale).abs() < 0.01 {
            return Ok(());
        }
        self.width_px = w;
        self.height_px = h;
        self.dpi_scale = dpi_scale.max(1.0);
        unsafe {
            self.d2d_ctx.SetTarget(None);
            self.target_bitmap = None;
            self.swap_chain
                .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))?;
        }
        self.bind_backbuffer()?;
        unsafe {
            self.dcomp_device.Commit()?;
        }
        Ok(())
    }

    pub fn begin_draw(&self, clear_color: D2D1_COLOR_F) {
        unsafe {
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.SetTransform(&Matrix3x2::identity());
            self.d2d_ctx.Clear(Some(&clear_color));
        }
    }

    pub fn end_draw_and_present(&self) -> Result<()> {
        unsafe {
            self.d2d_ctx.EndDraw(None, None)?;
            let _ = self.swap_chain.Present(1, DXGI_PRESENT(0));
            self.dcomp_device.Commit()?;
        }
        Ok(())
    }

    pub fn solid_brush(&self, color: D2D1_COLOR_F) -> Result<ID2D1SolidColorBrush> {
        unsafe { self.d2d_ctx.CreateSolidColorBrush(&color, None) }
    }

    pub fn fill_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: D2D1_COLOR_F) {
        if let Ok(brush) = self.solid_brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: rect_f(x, y, w, h),
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.d2d_ctx.FillRoundedRectangle(&rr, &brush);
            }
        }
    }

    pub fn draw_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, stroke: f32, color: D2D1_COLOR_F) {
        if let Ok(brush) = self.solid_brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: rect_f(x, y, w, h),
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.d2d_ctx.DrawRoundedRectangle(&rr, &brush, stroke, None);
            }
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
            if let Ok(coll) = self.d2d_ctx.CreateGradientStopCollection(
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
                if let Ok(brush) = self.d2d_ctx.CreateLinearGradientBrush(&props, None, &coll) {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: rect_f(x, y, w, h),
                        radiusX: radius,
                        radiusY: radius,
                    };
                    let b: ID2D1LinearGradientBrush = brush;
                    self.d2d_ctx.FillRoundedRectangle(&rr, &b);
                }
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F) {
        if let Ok(brush) = self.solid_brush(color) {
            let e = D2D1_ELLIPSE {
                point: pt(cx, cy),
                radiusX: r,
                radiusY: r,
            };
            unsafe {
                self.d2d_ctx.FillEllipse(&e, &brush);
            }
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, stroke: f32, color: D2D1_COLOR_F) {
        if let Ok(brush) = self.solid_brush(color) {
            unsafe {
                self.d2d_ctx.DrawLine(
                    pt(x1, y1),
                    pt(x2, y2),
                    &brush,
                    stroke,
                    &self.round_stroke,
                );
            }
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
        let e = D2D1_ELLIPSE {
            point: pt(cx, cy),
            radiusX: radius,
            radiusY: radius,
        };
        if let Ok(tb) = self.solid_brush(track) {
            unsafe {
                self.d2d_ctx.DrawEllipse(&e, &tb, stroke, None);
            }
        }
        let p = progress.clamp(0.0, 1.0);
        if p <= 0.005 {
            return;
        }
        if let Ok(fb) = self.solid_brush(fg) {
            if p >= 0.995 {
                unsafe {
                    self.d2d_ctx.DrawEllipse(&e, &fb, stroke, None);
                }
                return;
            }
            unsafe {
                if let Ok(geo) = self.d2d_factory.CreatePathGeometry() {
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
                        self.d2d_ctx.DrawGeometry(&geo, &fb, stroke, &self.round_stroke);
                    }
                }
            }
        }
    }

    pub fn fill_triangle(&self, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), color: D2D1_COLOR_F) {
        if let Ok(brush) = self.solid_brush(color) {
            unsafe {
                if let Ok(geo) = self.d2d_factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(p0.0, p0.1), D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddLine(pt(p1.0, p1.1));
                        sink.AddLine(pt(p2.0, p2.1));
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        self.d2d_ctx.FillGeometry(&geo, &brush, None);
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
        self.draw_text_font("Segoe UI", text, x, y, w, h, size, weight, align, wrap, color);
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
                if let Ok(brush) = self.solid_brush(color) {
                    let wide: Vec<u16> = text.encode_utf16().collect();
                    let r = rect_f(x, y, w, h);
                    self.d2d_ctx.DrawText(
                        &wide,
                        &fmt,
                        &r,
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
        }
    }

    /// Reads back the live GPU swapchain backbuffer via D3D11 staging texture and writes a crisp PNG.
    pub fn save_backbuffer_png(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        unsafe {
            let backbuffer: ID3D11Texture2D = self.swap_chain.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            backbuffer.GetDesc(&mut desc);
            let w = desc.Width;
            let h = desc.Height;

            let staging_desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: desc.Format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut staging: Option<ID3D11Texture2D> = None;
            self.d3d_device.CreateTexture2D(&staging_desc, None, Some(&mut staging))?;
            let staging = staging.unwrap();
            self.d3d_context.CopyResource(&staging, &backbuffer);

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.d3d_context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let row_pitch = mapped.RowPitch as usize;
            let mut rgba_bytes = vec![0u8; (w as usize) * (h as usize) * 4];
            let src = mapped.pData as *const u8;
            for y in 0..(h as usize) {
                let srow = std::slice::from_raw_parts(src.add(y * row_pitch), (w as usize) * 4);
                let drow = &mut rgba_bytes[y * (w as usize) * 4..(y + 1) * (w as usize) * 4];
                // Convert BGRA (DXGI) -> RGBA (PNG)
                for px in 0..(w as usize) {
                    let i = px * 4;
                    drow[i] = srow[i + 2];
                    drow[i + 1] = srow[i + 1];
                    drow[i + 2] = srow[i];
                    drow[i + 3] = srow[i + 3];
                }
            }
            self.d3d_context.Unmap(&staging, 0);

            let png = encode_png_rgba(w, h, &rgba_bytes);
            let _ = std::fs::write(path, png);
        }
        Ok(())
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

/// Minimal zero-dependency RFC 2083 PNG encoder (uncompressed zlib stored blocks + CRC32 + Adler32).
fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row_bytes = (width as usize) * 4;
    let mut raw = Vec::with_capacity((row_bytes + 1) * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0); // filter type 0 (None)
        raw.extend_from_slice(&rgba[y * row_bytes..(y + 1) * row_bytes]);
    }

    // Wrap raw scanlines in valid zlib stream (stored DEFLATE blocks)
    let mut zlib = Vec::with_capacity(raw.len() + (raw.len() / 65535 + 1) * 5 + 6);
    zlib.push(0x78); // CMF: deflate, 32K window
    zlib.push(0x01); // FLG: no dict, check bits valid
    let mut offset = 0usize;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65535);
        let is_last = offset + len >= raw.len();
        zlib.push(if is_last { 0x01 } else { 0x00 });
        zlib.extend_from_slice(&(len as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    // Adler-32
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
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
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
