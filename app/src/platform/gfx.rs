#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;
use windows::core::{Interface, Result, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::{CompositionDrawingSurface, CompositionGraphicsDevice};
use windows::Win32::Foundation::{BOOL, HWND, POINT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F,
    D2D1_COMPOSITE_MODE_SOURCE_COPY, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1CreateFactory, ID2D1Bitmap, ID2D1Bitmap1, ID2D1BitmapBrush1,
    ID2D1Device, ID2D1DeviceContext, ID2D1Factory1, ID2D1LinearGradientBrush, ID2D1PathGeometry,
    ID2D1RadialGradientBrush, ID2D1SolidColorBrush, ID2D1StrokeStyle1,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_CAP_STYLE_ROUND,
    D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED, D2D1_COLOR_SPACE_SRGB, D2D1_DASH_STYLE_DASH,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
    D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_MAP_OPTIONS_READ,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES1,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_PRESENT,
    DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::System::WinRT::Composition::ICompositionDrawingSurfaceInterop;

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

pub fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

pub fn pt(x: f32, y: f32) -> D2D_POINT_2F {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct TextFormatKey {
    family_hash: u64,
    size_tenths: u16,
    weight_u8: u8,
    align_u8: u8,
    wrap: bool,
}

struct AlbumArtGpuCache {
    hash: u64,
    w: u32,
    h: u32,
    bitmap: ID2D1Bitmap1,
    brush: ID2D1BitmapBrush1,
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn fast_bgra_hash(w: u32, h: u32, bgra: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325 ^ ((w as u64) << 32) ^ (h as u64);
    let len = bgra.len();
    hash ^= len as u64;
    if len <= 256 {
        for &b in bgra {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    } else {
        let step = (len / 64).max(1);
        for chunk in bgra.chunks(step) {
            hash ^= chunk[0] as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}

fn static_locale_en_us() -> &'static [u16] {
    static LOCALE: OnceLock<Vec<u16>> = OnceLock::new();
    LOCALE.get_or_init(|| "en-US\0".encode_utf16().collect())
}

fn static_family_wide(font_family: &str) -> Vec<u16> {
    font_family.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Shared D3D11 + Direct2D 1.1 + DirectWrite + WIC GPU device with persistent resource caches.
pub struct GfxDevice {
    pub d3d_device: ID3D11Device,
    pub d3d_ctx: ID3D11DeviceContext,
    pub d2d_factory: ID2D1Factory1,
    pub d2d_device: ID2D1Device,
    pub offscreen_ctx: ID2D1DeviceContext,
    pub dwrite: IDWriteFactory,
    pub wic: IWICImagingFactory,
    pub round_stroke: ID2D1StrokeStyle1,
    pub dashed_stroke: ID2D1StrokeStyle1,
    pub icon_font: &'static str,
    text_formats: RefCell<HashMap<TextFormatKey, IDWriteTextFormat>>,
    offscreen_brush: RefCell<Option<ID2D1SolidColorBrush>>,
    album_cache: RefCell<Option<AlbumArtGpuCache>>,
    staging_bitmaps: RefCell<HashMap<(u32, u32), ID2D1Bitmap1>>,
    blur_bitmaps: RefCell<HashMap<(u32, u32), ID2D1Bitmap1>>,
}

fn detect_icon_font(dwrite: &IDWriteFactory) -> &'static str {
    unsafe {
        let mut coll: Option<IDWriteFontCollection> = None;
        if dwrite.GetSystemFontCollection(&mut coll, false).is_ok() {
            if let Some(c) = coll {
                let wide = static_family_wide("Segoe Fluent Icons");
                let mut idx = 0u32;
                let mut exists = BOOL(0);
                if c.FindFamilyName(PCWSTR(wide.as_ptr()), &mut idx, &mut exists).is_ok() && exists.as_bool() {
                    return "Segoe Fluent Icons";
                }
            }
        }
    }
    "Segoe MDL2 Assets"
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
        let wic: IWICImagingFactory =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
        let stroke_props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            ..Default::default()
        };
        let round_stroke = unsafe { d2d_factory.CreateStrokeStyle(&stroke_props, None)? };
        let dash_props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            dashStyle: D2D1_DASH_STYLE_DASH,
            ..Default::default()
        };
        let dashed_stroke = unsafe { d2d_factory.CreateStrokeStyle(&dash_props, None)? };
        let icon_font = detect_icon_font(&dwrite);

        Ok(Self {
            d3d_device,
            d3d_ctx,
            d2d_factory,
            d2d_device,
            offscreen_ctx,
            dwrite,
            wic,
            round_stroke,
            dashed_stroke,
            icon_font,
            text_formats: RefCell::new(HashMap::with_capacity(32)),
            offscreen_brush: RefCell::new(None),
            album_cache: RefCell::new(None),
            staging_bitmaps: RefCell::new(HashMap::with_capacity(4)),
            blur_bitmaps: RefCell::new(HashMap::with_capacity(4)),
        })
    }

    /// Trims D2D internal caches, DXGI temporary surfaces, and OS working set during idle.
    pub fn trim_gpu_memory(&self) {
        *self.album_cache.borrow_mut() = None;
        self.staging_bitmaps.borrow_mut().clear();
        self.blur_bitmaps.borrow_mut().clear();
        unsafe {
            self.d2d_device.ClearResources(0);
            if let Ok(dxgi3) = self.d3d_device.cast::<IDXGIDevice3>() {
                dxgi3.Trim();
            }
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    /// Decodes encoded image bytes (PNG/JPEG/BMP) into premultiplied 32bpp PBGRA pixels via WIC.
    pub fn decode_image_bgra(&self, encoded: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
        decode_with_wic(&self.wic, encoded)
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

    fn get_or_create_staging_bitmap(
        &self,
        cache: &RefCell<HashMap<(u32, u32), ID2D1Bitmap1>>,
        px_w: u32,
        px_h: u32,
    ) -> Result<ID2D1Bitmap1> {
        let key = (px_w.max(8), px_h.max(8));
        if let Some(existing) = cache.borrow().get(&key).cloned() {
            return Ok(existing);
        }
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let bmp: ID2D1Bitmap1 = unsafe {
            self.offscreen_ctx
                .CreateBitmap(D2D_SIZE_U { width: key.0, height: key.1 }, None, 0, &props)?
        };
        cache.borrow_mut().insert(key, bmp.clone());
        Ok(bmp)
    }

    #[cfg(test)]
    pub(crate) fn cached_staging_counts(&self) -> (usize, usize) {
        (self.staging_bitmaps.borrow().len(), self.blur_bitmaps.borrow().len())
    }

    /// Draws once at fixed (0, 0) origin into an offscreen staging bitmap and blits 1:1 raw pixels
    /// into the Composition surface so DWM atlas offset changes never shift text/icon snapping.
    pub fn draw_to_surface<F, R>(&self, surface: &CompositionDrawingSurface, dpi_scale: f32, f: F) -> Result<R>
    where
        F: FnOnce(&D2dCanvas<'_>) -> R,
    {
        let sz = surface.Size()?;
        let px_w = sz.Width.round().max(8.0) as u32;
        let px_h = sz.Height.round().max(8.0) as u32;
        let staging_bmp = self.get_or_create_staging_bitmap(&self.staging_bitmaps, px_w, px_h)?;

        let dpi = 96.0 * dpi_scale;
        unsafe {
            self.offscreen_ctx.SetTarget(&staging_bmp);
            self.offscreen_ctx.SetDpi(dpi, dpi);
            self.offscreen_ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.offscreen_ctx.BeginDraw();
            self.offscreen_ctx.SetTransform(&Matrix3x2::identity());
            self.offscreen_ctx.Clear(Some(&rgba(0, 0, 0, 0.0)));
        }
        let canvas = D2dCanvas {
            ctx: &self.offscreen_ctx,
            factory: &self.d2d_factory,
            dwrite: &self.dwrite,
            round_stroke: &self.round_stroke,
            dashed_stroke: &self.dashed_stroke,
            icon_font: self.icon_font,
            text_formats: &self.text_formats,
            solid_brush: &self.offscreen_brush,
            album_cache: Some(&self.album_cache),
            no_snap_text: Cell::new(false),
        };
        let res = f(&canvas);
        let end_res = unsafe {
            let r = self.offscreen_ctx.EndDraw(None, None);
            self.offscreen_ctx.SetTarget(None);
            self.offscreen_ctx.SetDpi(96.0, 96.0);
            r
        };
        end_res?;

        let interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut offset = POINT::default();
        let ctx: ID2D1DeviceContext = unsafe { interop.BeginDraw(None, &mut offset)? };
        unsafe {
            ctx.SetDpi(96.0, 96.0);
            ctx.SetTransform(&Matrix3x2::identity());
            let dst_pt = D2D_POINT_2F { x: offset.x as f32, y: offset.y as f32 };
            let src_rc = D2D_RECT_F { left: 0.0, top: 0.0, right: px_w as f32, bottom: px_h as f32 };
            ctx.DrawImage(
                &staging_bmp,
                Some(&dst_pt),
                Some(&src_rc),
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_COPY,
            );
            interop.EndDraw()?;
        }
        Ok(res)
    }

    /// Draws content once to an offscreen bitmap, blurs it via CLSID_D2D1GaussianBlur, and blits
    /// 1:1 raw pixels into `blur_surface` with zero atlas offset drift.
    pub fn draw_blurred_to_surface<F>(
        &self,
        blur_surface: &CompositionDrawingSurface,
        _w_dip: f32,
        _h_dip: f32,
        dpi_scale: f32,
        std_dev_dip: f32,
        f: F,
    ) -> Result<()>
    where
        F: FnOnce(&D2dCanvas<'_>),
    {
        let surf_sz = blur_surface.Size()?;
        let surf_w_px = surf_sz.Width.round().max(8.0) as u32;
        let surf_h_px = surf_sz.Height.round().max(8.0) as u32;
        let src_bmp = self.get_or_create_staging_bitmap(&self.staging_bitmaps, surf_w_px, surf_h_px)?;
        let dst_bmp = self.get_or_create_staging_bitmap(&self.blur_bitmaps, surf_w_px, surf_h_px)?;

        let dpi = 96.0 * dpi_scale;
        unsafe {
            self.offscreen_ctx.SetTarget(&src_bmp);
            self.offscreen_ctx.SetDpi(dpi, dpi);
            self.offscreen_ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.offscreen_ctx.BeginDraw();
            self.offscreen_ctx.SetTransform(&Matrix3x2::identity());
            self.offscreen_ctx.Clear(Some(&rgba(0, 0, 0, 0.0)));
        }
        let canvas = D2dCanvas {
            ctx: &self.offscreen_ctx,
            factory: &self.d2d_factory,
            dwrite: &self.dwrite,
            round_stroke: &self.round_stroke,
            dashed_stroke: &self.dashed_stroke,
            icon_font: self.icon_font,
            text_formats: &self.text_formats,
            solid_brush: &self.offscreen_brush,
            album_cache: Some(&self.album_cache),
            no_snap_text: Cell::new(false),
        };
        f(&canvas);
        let src_end = unsafe {
            let r = self.offscreen_ctx.EndDraw(None, None);
            self.offscreen_ctx.SetTarget(None);
            r
        };
        src_end?;

        unsafe {
            self.offscreen_ctx.SetTarget(&dst_bmp);
            self.offscreen_ctx.SetDpi(96.0, 96.0);
            self.offscreen_ctx.BeginDraw();
            self.offscreen_ctx.SetTransform(&Matrix3x2::identity());
            self.offscreen_ctx.Clear(Some(&rgba(0, 0, 0, 0.0)));
            if let Ok(effect) = self.offscreen_ctx.CreateEffect(&CLSID_D2D1GaussianBlur) {
                effect.SetInput(0, &src_bmp, true);
                let sd = (std_dev_dip * dpi_scale).to_ne_bytes();
                let _ = effect.SetValue(
                    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                    windows::Win32::Graphics::Direct2D::D2D1_PROPERTY_TYPE_FLOAT,
                    &sd,
                );
                if let Ok(out_img) = effect.GetOutput() {
                    self.offscreen_ctx.DrawImage(
                        &out_img,
                        None,
                        None,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        D2D1_COMPOSITE_MODE_SOURCE_OVER,
                    );
                }
            }
            let r = self.offscreen_ctx.EndDraw(None, None);
            self.offscreen_ctx.SetTarget(None);
            r?;
        }

        let interop: ICompositionDrawingSurfaceInterop = blur_surface.cast()?;
        let mut offset = POINT::default();
        let ctx: ID2D1DeviceContext = unsafe { interop.BeginDraw(None, &mut offset)? };
        unsafe {
            ctx.SetDpi(96.0, 96.0);
            ctx.SetTransform(&Matrix3x2::identity());
            let dst_pt = D2D_POINT_2F { x: offset.x as f32, y: offset.y as f32 };
            let src_rc = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: surf_w_px as f32,
                bottom: surf_h_px as f32,
            };
            ctx.DrawImage(
                &dst_bmp,
                Some(&dst_pt),
                Some(&src_rc),
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_COPY,
            );
            interop.EndDraw()?;
        }
        Ok(())
    }

    /// Renders any notch state deterministically to an offscreen D2D bitmap and writes PNG.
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
            dashed_stroke: &self.dashed_stroke,
            icon_font: self.icon_font,
            text_formats: &self.text_formats,
            solid_brush: &self.offscreen_brush,
            album_cache: Some(&self.album_cache),
            no_snap_text: Cell::new(false),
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

    /// Evaluates drawing callbacks on the offscreen D2D context (for layout & hit-testing unit tests).
    pub fn eval_canvas<F, R>(&self, w_dip: f32, h_dip: f32, f: F) -> Result<R>
    where
        F: FnOnce(&D2dCanvas<'_>) -> R,
    {
        let target_props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let target_bmp = unsafe {
            self.offscreen_ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: w_dip.round().max(16.0) as u32,
                    height: h_dip.round().max(16.0) as u32,
                },
                None,
                0,
                &target_props,
            )?
        };
        unsafe {
            self.offscreen_ctx.SetTarget(&target_bmp);
            self.offscreen_ctx.SetDpi(96.0, 96.0);
            self.offscreen_ctx.BeginDraw();
            self.offscreen_ctx.SetTransform(&Matrix3x2::identity());
            self.offscreen_ctx.Clear(Some(&rgba(0, 0, 0, 1.0)));
        }
        let canvas = D2dCanvas {
            ctx: &self.offscreen_ctx,
            factory: &self.d2d_factory,
            dwrite: &self.dwrite,
            round_stroke: &self.round_stroke,
            dashed_stroke: &self.dashed_stroke,
            icon_font: self.icon_font,
            text_formats: &self.text_formats,
            solid_brush: &self.offscreen_brush,
            album_cache: Some(&self.album_cache),
            no_snap_text: Cell::new(false),
        };
        let out = f(&canvas);
        unsafe {
            let _ = self.offscreen_ctx.EndDraw(None, None);
            self.offscreen_ctx.SetTarget(None);
        }
        Ok(out)
    }

    /// Creates reusable GPU target and CPU-read staging bitmaps for multi-frame video/animation capture.
    pub fn create_frame_renderer(
        &self,
        px_w: u32,
        px_h: u32,
        dpi_scale: f32,
    ) -> Result<OffscreenFrameRenderer> {
        let w = px_w.max(16);
        let h = px_h.max(16);
        let dpi = 96.0 * dpi_scale.max(0.5);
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
                .CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &target_props)?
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
                .CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &read_props)?
        };
        Ok(OffscreenFrameRenderer { px_w: w, px_h: h, dpi, target_bmp, read_bmp })
    }
}

/// Reusable GPU offscreen render target + staging bitmap for high-throughput frame capture.
pub struct OffscreenFrameRenderer {
    pub px_w: u32,
    pub px_h: u32,
    dpi: f32,
    target_bmp: ID2D1Bitmap1,
    read_bmp: ID2D1Bitmap1,
}

impl OffscreenFrameRenderer {
    /// Draws a frame on Direct2D and reads packed 32bpp BGRA bytes into `out_bgra`.
    pub fn render_bgra<F: FnOnce(&D2dCanvas<'_>)>(
        &self,
        gfx: &GfxDevice,
        out_bgra: &mut Vec<u8>,
        f: F,
    ) -> Result<()> {
        let row_bytes = (self.px_w as usize) * 4;
        let total_bytes = row_bytes * (self.px_h as usize);
        if out_bgra.len() != total_bytes {
            out_bgra.resize(total_bytes, 0);
        }

        unsafe {
            gfx.offscreen_ctx.SetTarget(&self.target_bmp);
            gfx.offscreen_ctx.SetDpi(self.dpi, self.dpi);
            gfx.offscreen_ctx.BeginDraw();
            gfx.offscreen_ctx.SetTransform(&Matrix3x2::identity());
            gfx.offscreen_ctx.Clear(Some(&rgba(0, 0, 0, 1.0)));
        }
        let canvas = D2dCanvas {
            ctx: &gfx.offscreen_ctx,
            factory: &gfx.d2d_factory,
            dwrite: &gfx.dwrite,
            round_stroke: &gfx.round_stroke,
            dashed_stroke: &gfx.dashed_stroke,
            icon_font: gfx.icon_font,
            text_formats: &gfx.text_formats,
            solid_brush: &gfx.offscreen_brush,
            album_cache: Some(&gfx.album_cache),
            no_snap_text: Cell::new(false),
        };
        f(&canvas);
        unsafe {
            gfx.offscreen_ctx.EndDraw(None, None)?;
            gfx.offscreen_ctx.SetTarget(None);
            self.read_bmp.CopyFromBitmap(None, &self.target_bmp, None)?;
            let mapped = self.read_bmp.Map(D2D1_MAP_OPTIONS_READ)?;
            let pitch = mapped.pitch as usize;
            if pitch == row_bytes {
                let src = std::slice::from_raw_parts(mapped.bits, total_bytes);
                out_bgra.copy_from_slice(src);
            } else {
                for y in 0..(self.px_h as usize) {
                    let srow = std::slice::from_raw_parts(mapped.bits.add(y * pitch), row_bytes);
                    out_bgra[y * row_bytes..(y + 1) * row_bytes].copy_from_slice(srow);
                }
            }
            self.read_bmp.Unmap()?;
        }
        Ok(())
    }
}

/// Unified DirectComposition + DXGI SwapChain surface for Settings & Snip windows,
/// sharing the same GfxDevice (zero duplicate GPU stack).
pub struct WindowSwapSurface {
    pub d2d_ctx: ID2D1DeviceContext,
    pub dcomp_device: IDCompositionDevice,
    pub dcomp_target: IDCompositionTarget,
    pub dcomp_visual: IDCompositionVisual,
    pub swap_chain: IDXGISwapChain1,
    pub target_bitmap: Option<ID2D1Bitmap1>,
    solid_brush: RefCell<Option<ID2D1SolidColorBrush>>,
    pub width_px: u32,
    pub height_px: u32,
    pub dpi_scale: f32,
}

impl WindowSwapSurface {
    pub fn new(gfx: &GfxDevice, hwnd: HWND, width_px: u32, height_px: u32, dpi_scale: f32) -> Result<Self> {
        let w = width_px.max(16);
        let h = height_px.max(16);
        let dxgi_device: IDXGIDevice = gfx.d3d_device.cast()?;
        let dxgi_adapter = unsafe { dxgi_device.GetAdapter()? };
        let dxgi_factory: IDXGIFactory2 = unsafe { dxgi_adapter.GetParent()? };
        let d2d_ctx = unsafe { gfx.d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)? };
        unsafe {
            d2d_ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }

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
            unsafe { dxgi_factory.CreateSwapChainForComposition(&gfx.d3d_device, &sc_desc, None)? };

        let dcomp_device: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi_device)? };
        let dcomp_target = unsafe { dcomp_device.CreateTargetForHwnd(hwnd, true)? };
        let dcomp_visual = unsafe { dcomp_device.CreateVisual()? };
        unsafe {
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp_device.Commit()?;
        }

        let mut surf = Self {
            d2d_ctx,
            dcomp_device,
            dcomp_target,
            dcomp_visual,
            swap_chain,
            target_bitmap: None,
            solid_brush: RefCell::new(None),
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

    pub fn draw_and_present<F, R>(&self, gfx: &GfxDevice, clear: D2D1_COLOR_F, f: F) -> Result<R>
    where
        F: FnOnce(&D2dCanvas<'_>) -> R,
    {
        unsafe {
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.SetTransform(&Matrix3x2::identity());
            self.d2d_ctx.Clear(Some(&clear));
        }
        let canvas = D2dCanvas {
            ctx: &self.d2d_ctx,
            factory: &gfx.d2d_factory,
            dwrite: &gfx.dwrite,
            round_stroke: &gfx.round_stroke,
            dashed_stroke: &gfx.dashed_stroke,
            icon_font: gfx.icon_font,
            text_formats: &gfx.text_formats,
            solid_brush: &self.solid_brush,
            album_cache: Some(&gfx.album_cache),
            no_snap_text: Cell::new(false),
        };
        let res = f(&canvas);
        unsafe {
            self.d2d_ctx.EndDraw(None, None)?;
            let _ = self.swap_chain.Present(1, DXGI_PRESENT(0));
            self.dcomp_device.Commit()?;
        }
        Ok(res)
    }
}

/// Builds Classic notch silhouette with smooth cubic-Bezier (`kappa = 0.5523`) concave top ears.
pub fn create_concave_notch_geometry(
    factory: &ID2D1Factory1,
    left: f32,
    top: f32,
    w: f32,
    h: f32,
    r_bottom: f32,
    ear: f32,
) -> Result<ID2D1PathGeometry> {
    const KAPPA: f32 = 0.5523;
    let ear = ear.min(w * 0.16).min(h * 0.48).max(2.0);
    let rb = r_bottom.min(w * 0.45).min((h - ear).max(2.0) * 0.85).max(2.0);
    let right = left + w;
    let bottom = top + h;
    let ear_h = ear * KAPPA;
    let rb_h = rb * KAPPA;

    unsafe {
        let geo = factory.CreatePathGeometry()?;
        let sink = geo.Open()?;
        sink.BeginFigure(pt(left - ear, top), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(pt(right + ear, top));
        // Top-right concave ear: quarter-circle centered at (right + ear, top + ear)
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: pt(right + ear - ear_h, top),
            point2: pt(right, top + ear - ear_h),
            point3: pt(right, top + ear),
        });
        sink.AddLine(pt(right, bottom - rb));
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: pt(right, bottom - rb + rb_h),
            point2: pt(right - rb + rb_h, bottom),
            point3: pt(right - rb, bottom),
        });
        sink.AddLine(pt(left + rb, bottom));
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: pt(left + rb - rb_h, bottom),
            point2: pt(left, bottom - rb + rb_h),
            point3: pt(left, bottom - rb),
        });
        sink.AddLine(pt(left, top + ear));
        // Top-left concave ear: quarter-circle centered at (left - ear, top + ear)
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: pt(left, top + ear - ear_h),
            point2: pt(left - ear + ear_h, top),
            point3: pt(left - ear, top),
        });
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(geo.into())
    }
}

/// Extracts dominant saturated color from premultiplied PBGRA image bytes for Music ambient glow.
/// Standalone thread-safe WIC image decoder (for background media thumbnail threads).
pub fn decode_image_bytes_bgra(encoded: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        decode_with_wic(&wic, encoded)
    }
}

fn decode_with_wic(wic: &IWICImagingFactory, encoded: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let stream = wic.CreateStream()?;
        stream.InitializeFromMemory(encoded)?;
        let decoder =
            wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let mut w = 0u32;
        let mut h = 0u32;
        frame.GetSize(&mut w, &mut h)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let stride = w * 4;
        let mut buf = vec![0u8; (stride * h) as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut buf)?;
        Ok((w, h, buf))
    }
}

pub fn extract_dominant_color(bgra: &[u8]) -> (u8, u8, u8) {
    let mut sum_r = 0.0_f64;
    let mut sum_g = 0.0_f64;
    let mut sum_b = 0.0_f64;
    let mut total_w = 0.0_f64;

    let stride = 16; // sample every 4th pixel for fast O(N/4) scan
    for chunk in bgra.chunks_exact(4).step_by(stride / 4) {
        let a = chunk[3] as f64;
        if a < 128.0 {
            continue;
        }
        let b = (chunk[0] as f64 * 255.0 / a).min(255.0);
        let g = (chunk[1] as f64 * 255.0 / a).min(255.0);
        let r = (chunk[2] as f64 * 255.0 / a).min(255.0);
        let maxc = r.max(g).max(b);
        let minc = r.min(g).min(b);
        let sat = if maxc > 1.0 { (maxc - minc) / maxc } else { 0.0 };
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if lum < 24.0 || lum > 230.0 {
            continue;
        }
        let weight = 0.2 + sat * sat * 3.0;
        sum_r += r * weight;
        sum_g += g * weight;
        sum_b += b * weight;
        total_w += weight;
    }

    if total_w > 1.0 {
        (
            (sum_r / total_w).round().clamp(20.0, 220.0) as u8,
            (sum_g / total_w).round().clamp(20.0, 220.0) as u8,
            (sum_b / total_w).round().clamp(20.0, 220.0) as u8,
        )
    } else {
        (52, 68, 96)
    }
}

/// Immediate-mode Direct2D + DirectWrite drawing helper operating on any ID2D1DeviceContext.
pub struct D2dCanvas<'a> {
    pub ctx: &'a ID2D1DeviceContext,
    pub factory: &'a ID2D1Factory1,
    pub dwrite: &'a IDWriteFactory,
    pub round_stroke: &'a ID2D1StrokeStyle1,
    pub dashed_stroke: &'a ID2D1StrokeStyle1,
    pub icon_font: &'static str,
    text_formats: &'a RefCell<HashMap<TextFormatKey, IDWriteTextFormat>>,
    solid_brush: &'a RefCell<Option<ID2D1SolidColorBrush>>,
    album_cache: Option<&'a RefCell<Option<AlbumArtGpuCache>>>,
    no_snap_text: Cell<bool>,
}

impl<'a> D2dCanvas<'a> {
    pub fn with_no_snap_text<R>(&self, enabled: bool, f: impl FnOnce() -> R) -> R {
        let prev = self.no_snap_text.replace(enabled);
        let out = f();
        self.no_snap_text.set(prev);
        out
    }
    fn brush(&self, color: D2D1_COLOR_F) -> Result<ID2D1SolidColorBrush> {
        let existing = self.solid_brush.borrow().clone();
        if let Some(b) = existing {
            unsafe {
                b.SetColor(&color);
            }
            return Ok(b);
        }
        let b = unsafe { self.ctx.CreateSolidColorBrush(&color, None)? };
        *self.solid_brush.borrow_mut() = Some(b.clone());
        Ok(b)
    }

    fn text_format(
        &self,
        font_family: &str,
        size: f32,
        weight: FontWeight,
        align: TextAlign,
        wrap: bool,
    ) -> Option<IDWriteTextFormat> {
        let key = TextFormatKey {
            family_hash: fnv1a_bytes(font_family.as_bytes()),
            size_tenths: (size.max(4.0) * 10.0).round() as u16,
            weight_u8: match weight {
                FontWeight::Normal => 0,
                FontWeight::SemiBold => 1,
                FontWeight::Bold => 2,
            },
            align_u8: match align {
                TextAlign::Left => 0,
                TextAlign::Center => 1,
                TextAlign::Right => 2,
            },
            wrap,
        };
        if let Some(hit) = self.text_formats.borrow().get(&key).cloned() {
            return Some(hit);
        }

        let family_w = static_family_wide(font_family);
        let locale = static_locale_en_us();
        let dw_weight = match weight {
            FontWeight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
            FontWeight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            FontWeight::Bold => DWRITE_FONT_WEIGHT_BOLD,
        };
        let fmt = unsafe {
            self.dwrite
                .CreateTextFormat(
                    PCWSTR(family_w.as_ptr()),
                    None,
                    dw_weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(locale.as_ptr()),
                )
                .ok()?
        };
        unsafe {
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
        }
        self.text_formats.borrow_mut().insert(key, fmt.clone());
        Some(fmt)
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

    pub fn draw_dashed_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, stroke: f32, color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT { rect: rect_f(x, y, w, h), radiusX: radius, radiusY: radius };
            unsafe { self.ctx.DrawRoundedRectangle(&rr, &b, stroke, self.dashed_stroke); }
        }
    }

    pub fn draw_circle(&self, cx: f32, cy: f32, r: f32, stroke: f32, color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            let e = D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r, radiusY: r };
            unsafe { self.ctx.DrawEllipse(&e, &b, stroke, None); }
        }
    }

    pub fn draw_polyline(&self, points: &[(f32, f32)], stroke: f32, closed: bool, color: D2D1_COLOR_F) {
        if points.len() < 2 {
            return;
        }
        if let Ok(b) = self.brush(color) {
            unsafe {
                if let Ok(geo) = self.factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(points[0].0, points[0].1), D2D1_FIGURE_BEGIN_HOLLOW);
                        for p in &points[1..] {
                            sink.AddLine(pt(p.0, p.1));
                        }
                        sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                        let _ = sink.Close();
                        self.ctx.DrawGeometry(&geo, &b, stroke, self.round_stroke);
                    }
                }
            }
        }
    }

    pub fn fill_polygon(&self, points: &[(f32, f32)], color: D2D1_COLOR_F) {
        if points.len() < 3 {
            return;
        }
        if let Ok(b) = self.brush(color) {
            unsafe {
                if let Ok(geo) = self.factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(points[0].0, points[0].1), D2D1_FIGURE_BEGIN_FILLED);
                        for p in &points[1..] {
                            sink.AddLine(pt(p.0, p.1));
                        }
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        self.ctx.FillGeometry(&geo, &b, None);
                    }
                }
            }
        }
    }

    /// Draws a closed cubic-Bezier path (`start` followed by `(c1, c2, end)` segments).
    pub fn fill_cubic_path(&self, start: (f32, f32), segs: &[((f32, f32), (f32, f32), (f32, f32))], color: D2D1_COLOR_F) {
        if segs.is_empty() {
            return;
        }
        if let Ok(b) = self.brush(color) {
            unsafe {
                if let Ok(geo) = self.factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(start.0, start.1), D2D1_FIGURE_BEGIN_FILLED);
                        for &(c1, c2, end) in segs {
                            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                point1: pt(c1.0, c1.1),
                                point2: pt(c2.0, c2.1),
                                point3: pt(end.0, end.1),
                            });
                        }
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        self.ctx.FillGeometry(&geo, &b, None);
                    }
                }
            }
        }
    }

    pub fn draw_cubic_path(&self, start: (f32, f32), segs: &[((f32, f32), (f32, f32), (f32, f32))], stroke: f32, closed: bool, color: D2D1_COLOR_F) {
        if segs.is_empty() {
            return;
        }
        if let Ok(b) = self.brush(color) {
            unsafe {
                if let Ok(geo) = self.factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        sink.BeginFigure(pt(start.0, start.1), D2D1_FIGURE_BEGIN_HOLLOW);
                        for &(c1, c2, end) in segs {
                            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                point1: pt(c1.0, c1.1),
                                point2: pt(c2.0, c2.1),
                                point3: pt(end.0, end.1),
                            });
                        }
                        sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                        let _ = sink.Close();
                        self.ctx.DrawGeometry(&geo, &b, stroke, self.round_stroke);
                    }
                }
            }
        }
    }

    pub fn with_rect_clip<F: FnOnce()>(&self, x: f32, y: f32, w: f32, h: f32, f: F) {
        let rc = rect_f(x, y, w, h);
        unsafe {
            self.ctx.PushAxisAlignedClip(&rc, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        f();
        unsafe {
            self.ctx.PopAxisAlignedClip();
        }
    }

    pub fn with_scaled_origin(&self, x: f32, y: f32, scale: f32, draw: impl FnOnce()) {
        unsafe {
            let mut original = Matrix3x2::identity();
            self.ctx.GetTransform(&mut original);
            let local = Matrix3x2 { M11: scale, M22: scale, M31: x, M32: y, ..Matrix3x2::identity() };
            self.ctx.SetTransform(&(local * original));
            draw();
            self.ctx.SetTransform(&original);
        }
    }

    pub fn draw_bottom_ambient_glow(&self, x: f32, y: f32, w: f32, h: f32, r: u8, g: u8, b: u8, alpha: f32) {
        let top_y = y + h * 0.25;
        self.fill_gradient_rounded_rect(
            x,
            top_y,
            w,
            (y + h) - top_y,
            0.0,
            rgba(r, g, b, 0.0),
            rgba(r, g, b, alpha),
            true,
        );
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

    pub fn fill_radial_glow(&self, cx: f32, cy: f32, rx: f32, ry: f32, inner: D2D1_COLOR_F, outer: D2D1_COLOR_F, bounds: D2D_RECT_F) {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: inner },
            D2D1_GRADIENT_STOP { position: 1.0, color: outer },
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
                let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: pt(cx, cy),
                    gradientOriginOffset: pt(0.0, 0.0),
                    radiusX: rx,
                    radiusY: ry,
                };
                if let Ok(brush) = self.ctx.CreateRadialGradientBrush(&props, None, &coll) {
                    let b: ID2D1RadialGradientBrush = brush;
                    self.ctx.FillRectangle(&bounds, &b);
                }
            }
        }
    }

    pub fn fill_radial_glow_rect(
        &self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        inner: D2D1_COLOR_F,
        outer: D2D1_COLOR_F,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) {
        self.fill_radial_glow(cx, cy, rx, ry, inner, outer, rect_f(x, y, w, h));
    }

    pub fn with_notch_clip<F: FnOnce()>(
        &self,
        left: f32,
        top: f32,
        w: f32,
        h: f32,
        r_bottom: f32,
        ear: f32,
        classic: bool,
        f: F,
    ) {
        use windows::Win32::Graphics::Direct2D::ID2D1Geometry;
        let geom: Option<ID2D1Geometry> = if classic {
            create_concave_notch_geometry(self.factory, left, top, w, h, r_bottom, ear)
                .ok()
                .map(|g| g.into())
        } else {
            let rr = D2D1_ROUNDED_RECT { rect: rect_f(left, top, w, h), radiusX: r_bottom, radiusY: r_bottom };
            unsafe { self.factory.CreateRoundedRectangleGeometry(&rr).ok().map(|g| g.into()) }
        };
        if let Some(g) = geom {
            let margin = if classic { ear + 4.0 } else { 2.0 };
            let mut params = D2D1_LAYER_PARAMETERS1 {
                contentBounds: rect_f(left - margin, top, w + margin * 2.0, h + 2.0),
                geometricMask: std::mem::ManuallyDrop::new(Some(g)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            unsafe {
                self.ctx.PushLayer(&params, None);
            }
            f();
            unsafe {
                self.ctx.PopLayer();
                std::mem::ManuallyDrop::drop(&mut params.geometricMask);
            }
        } else {
            f();
        }
    }

    pub fn with_opacity_layer<F: FnOnce()>(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        opacity: f32,
        f: F,
    ) {
        let op = opacity.clamp(0.0, 1.0);
        if op <= 0.001 {
            return;
        }
        if op >= 0.999 {
            f();
            return;
        }
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: rect_f(x, y, w, h),
            geometricMask: std::mem::ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: op,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe {
            self.ctx.PushLayer(&params, None);
        }
        f();
        unsafe {
            self.ctx.PopLayer();
        }
    }

    pub fn with_rounded_clip<F: FnOnce()>(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        f: F,
    ) {
        use windows::Win32::Graphics::Direct2D::ID2D1Geometry;
        let rr = D2D1_ROUNDED_RECT { rect: rect_f(x, y, w, h), radiusX: radius, radiusY: radius };
        let geom: Option<ID2D1Geometry> =
            unsafe { self.factory.CreateRoundedRectangleGeometry(&rr).ok().map(|g| g.into()) };
        if let Some(g) = geom {
            let mut params = D2D1_LAYER_PARAMETERS1 {
                contentBounds: rect_f(x, y, w, h),
                geometricMask: std::mem::ManuallyDrop::new(Some(g)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            unsafe {
                self.ctx.PushLayer(&params, None);
            }
            f();
            unsafe {
                self.ctx.PopLayer();
                std::mem::ManuallyDrop::drop(&mut params.geometricMask);
            }
        } else {
            f();
        }
    }

    pub fn draw_concave_shell(
        &self,
        left: f32,
        top: f32,
        w: f32,
        h: f32,
        r_bottom: f32,
        ear: f32,
        fill: D2D1_COLOR_F,
        border: D2D1_COLOR_F,
    ) {
        if let Ok(geo) = create_concave_notch_geometry(self.factory, left, top, w, h, r_bottom, ear) {
            unsafe {
                if let Ok(fb) = self.brush(fill) {
                    self.ctx.FillGeometry(&geo, &fb, None);
                }
                if let Ok(sb) = self.brush(border) {
                    self.ctx.DrawGeometry(&geo, &sb, 1.0, None);
                }
            }
        }
    }

    pub fn draw_bgra_rounded(&self, w: u32, h: u32, bgra: &[u8], x: f32, y: f32, dw: f32, dh: f32, radius: f32) {
        if w == 0 || h == 0 || dw <= 0.5 || dh <= 0.5 || bgra.len() < (w * h * 4) as usize {
            return;
        }
        let hash = fast_bgra_hash(w, h, bgra);
        let cached_brush = self.album_cache.and_then(|cell| {
            let borrow = cell.borrow();
            borrow
                .as_ref()
                .filter(|c| c.hash == hash && c.w == w && c.h == h)
                .map(|c| c.brush.clone())
        });

        let brush: ID2D1BitmapBrush1 = if let Some(b) = cached_brush {
            b
        } else {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS(0),
                ..Default::default()
            };
            unsafe {
                let Ok(bmp) = self.ctx.CreateBitmap(
                    D2D_SIZE_U { width: w, height: h },
                    Some(bgra.as_ptr() as *const _),
                    w * 4,
                    &props,
                ) else {
                    return;
                };
                let Ok(bmp_base) = bmp.cast::<ID2D1Bitmap>() else {
                    return;
                };
                let bprops = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                    extendModeX: D2D1_EXTEND_MODE_CLAMP,
                    extendModeY: D2D1_EXTEND_MODE_CLAMP,
                    interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                };
                let Ok(new_brush) = self.ctx.CreateBitmapBrush(&bmp_base, Some(&bprops), None) else {
                    return;
                };
                if let Some(cell) = self.album_cache {
                    *cell.borrow_mut() = Some(AlbumArtGpuCache {
                        hash,
                        w,
                        h,
                        bitmap: bmp,
                        brush: new_brush.clone(),
                    });
                }
                new_brush
            }
        };

        let mat = Matrix3x2 {
            M11: dw / (w as f32),
            M12: 0.0,
            M21: 0.0,
            M22: dh / (h as f32),
            M31: x,
            M32: y,
        };
        let rr = D2D1_ROUNDED_RECT { rect: rect_f(x, y, dw, dh), radiusX: radius, radiusY: radius };
        unsafe {
            brush.SetTransform(&mat);
            self.ctx.FillRoundedRectangle(&rr, &brush);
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

    pub fn draw_fluent_icon(&self, glyph: &str, x: f32, y: f32, w: f32, h: f32, size: f32, color: D2D1_COLOR_F) {
        self.draw_text_font(
            self.icon_font,
            glyph,
            x,
            y,
            w,
            h,
            size,
            FontWeight::Normal,
            TextAlign::Center,
            false,
            color,
        );
    }

    pub fn measure_text_width(&self, text: &str, size: f32, weight: FontWeight) -> f32 {
        if let Some(fmt) = self.text_format(
            crate::ui::theme::ThemeTokens::FONT_UI,
            size,
            weight,
            TextAlign::Left,
            false,
        ) {
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe {
                if let Ok(layout) = self.dwrite.CreateTextLayout(&wide, &fmt, 2000.0, 100.0) {
                    let mut metrics = DWRITE_TEXT_METRICS::default();
                    if layout.GetMetrics(&mut metrics).is_ok() {
                        return metrics.widthIncludingTrailingWhitespace;
                    }
                }
            }
        }
        (text.len() as f32) * size * 0.54
    }

    pub fn draw_strikethrough_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        weight: FontWeight,
        color: D2D1_COLOR_F,
    ) {
        self.draw_text(text, x, y, w, h, size, weight, TextAlign::Left, false, color);
        let tw = self.measure_text_width(text, size, weight).min(w);
        if tw > 1.0 {
            let cy = y + h * 0.5 + 0.5;
            self.draw_line(x, cy, x + tw, cy, 1.0, color);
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
        let Some(fmt) = self.text_format(font_family, size, weight, align, wrap) else {
            return;
        };
        if let Ok(b) = self.brush(color) {
            let wide: Vec<u16> = text.encode_utf16().collect();
            let r = rect_f(x, y, w, h);
            let opts = if self.no_snap_text.get() {
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP
            } else {
                D2D1_DRAW_TEXT_OPTIONS_CLIP
            };
            unsafe {
                self.ctx.DrawText(
                    &wide,
                    &fmt,
                    &r,
                    &b,
                    opts,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_font_resolves_for_win10_or_win11() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            );
        }
        let gfx = GfxDevice::new().expect("GfxDevice");
        assert!(
            gfx.icon_font == "Segoe Fluent Icons" || gfx.icon_font == "Segoe MDL2 Assets",
            "unexpected icon font: {}",
            gfx.icon_font
        );
    }
}
