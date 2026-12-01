use std::cell::RefCell;
use windows::core::PCWSTR;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC,
    DeleteObject, EndPaint, FillRect, FrameRect, GetDC, GetDIBits, InvalidateRect, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics,
    LoadCursorW, PostQuitMessage, RegisterClassExW, SetLayeredWindowAttributes, ShowWindow,
    TranslateMessage, IDC_CROSS, LWA_ALPHA, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_SHOW, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

struct SnipState {
    origin_x: i32,
    origin_y: i32,
    dragging: bool,
    start_x: i32,
    start_y: i32,
    cur_x: i32,
    cur_y: i32,
    result_rect: Option<(i32, i32, i32, i32)>,
}

thread_local! {
    static SNIP: RefCell<Option<SnipState>> = const { RefCell::new(None) };
}

/// Launches a native Win32 interactive screen-area snip overlay (zero PowerShell),
/// captures only the dragged region with BitBlt, and runs native WinRT OcrEngine.
pub fn run_interactive_ocr_snip_async<F: FnOnce(String) + Send + 'static>(callback: F) {
    std::thread::spawn(move || {
        let sel = run_snip_overlay_modal();
        let text = match sel {
            None => "Smart OCR cancelled.".into(),
            Some((x, y, w, h)) => {
                // Allow DWM 1-2 frames to clear the overlay before capturing
                std::thread::sleep(std::time::Duration::from_millis(65));
                match capture_rect_bgra(x, y, w, h) {
                    Some(bgra) => run_winrt_ocr_on_bgra(&bgra, w, h),
                    None => "Screen capture failed.".into(),
                }
            }
        };
        callback(text);
    });
}

fn run_snip_overlay_modal() -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let hinst = GetModuleHandleW(None).ok()?;
        let cls: Vec<u16> = "IntipOcrSnipOverlay\0".encode_utf16().collect();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(snip_wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(640);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(480);

        SNIP.with(|c| {
            *c.borrow_mut() = Some(SnipState {
                origin_x: vx,
                origin_y: vy,
                dragging: false,
                start_x: 0,
                start_y: 0,
                cur_x: 0,
                cur_y: 0,
                result_rect: None,
            });
        });

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            PCWSTR(cls.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            vx,
            vy,
            vw,
            vh,
            None,
            None,
            hinst,
            None,
        )
        .ok()?;

        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 95, LWA_ALPHA);
        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = DestroyWindow(hwnd);
        SNIP.with(|c| c.borrow_mut().take().and_then(|s| s.result_rect))
    }
}

unsafe extern "system" fn snip_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            SNIP.with(|c| {
                if let Some(ref mut s) = *c.borrow_mut() {
                    s.dragging = true;
                    s.start_x = x;
                    s.start_y = y;
                    s.cur_x = x;
                    s.cur_y = y;
                }
            });
            let _ = SetCapture(hwnd);
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut redraw = false;
            SNIP.with(|c| {
                if let Some(ref mut s) = *c.borrow_mut() {
                    if s.dragging {
                        s.cur_x = x;
                        s.cur_y = y;
                        redraw = true;
                    }
                }
            });
            if redraw {
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let _ = ReleaseCapture();
            SNIP.with(|c| {
                if let Some(ref mut s) = *c.borrow_mut() {
                    s.dragging = false;
                    let x0 = s.start_x.min(x);
                    let y0 = s.start_y.min(y);
                    let w = (s.start_x - x).abs();
                    let h = (s.start_y - y).abs();
                    if w >= 8 && h >= 8 {
                        s.result_rect = Some((s.origin_x + x0, s.origin_y + y0, w, h));
                    }
                }
            });
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let _ = ReleaseCapture();
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 == 0x1B {
                // VK_ESCAPE cancels snip
                let _ = ReleaseCapture();
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let bg = CreateSolidBrush(COLORREF(0x00120E0A));
            FillRect(hdc, &ps.rcPaint, bg);
            let _ = DeleteObject(bg);

            SNIP.with(|c| {
                if let Some(ref s) = *c.borrow() {
                    if s.dragging {
                        let rc = RECT {
                            left: s.start_x.min(s.cur_x),
                            top: s.start_y.min(s.cur_y),
                            right: s.start_x.max(s.cur_x),
                            bottom: s.start_y.max(s.cur_y),
                        };
                        let sel_fill = CreateSolidBrush(COLORREF(0x00604020));
                        FillRect(hdc, &rc, sel_fill);
                        let _ = DeleteObject(sel_fill);
                        let border = CreateSolidBrush(COLORREF(0x00FFFFFF));
                        FrameRect(hdc, &rc, border);
                        let inner = RECT {
                            left: rc.left + 1,
                            top: rc.top + 1,
                            right: rc.right - 1,
                            bottom: rc.bottom - 1,
                        };
                        FrameRect(hdc, &inner, border);
                        let _ = DeleteObject(border);
                    }
                }
            });

            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn capture_rect_bgra(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let hdc_screen = GetDC(HWND::default());
        if hdc_screen.is_invalid() {
            return None;
        }
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbmp = CreateCompatibleBitmap(hdc_screen, w, h);
        let old = SelectObject(hdc_mem, hbmp);
        let ok = BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, x, y, SRCCOPY).is_ok();

        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down BGRA
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };

        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = if ok {
            GetDIBits(hdc_mem, hbmp, 0, h as u32, Some(buf.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS)
        } else {
            0
        };

        SelectObject(hdc_mem, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND::default(), hdc_screen);

        if lines == 0 {
            return None;
        }
        // Ensure alpha channel is 255 for clean WinRT SoftwareBitmap OCR
        for px in buf.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Some(buf)
    }
}

fn run_winrt_ocr_on_bgra(bgra: &[u8], w: i32, h: i32) -> String {
    unsafe {
        let _ = RoInitialize(RO_INIT_SINGLETHREADED);
    }
    let result = (|| -> windows::core::Result<String> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(bgra)?;
        let buffer = writer.DetachBuffer()?;
        let sbm = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w, h)?;
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
        let ocr = engine.RecognizeAsync(&sbm)?.get()?;
        Ok(ocr.Text()?.to_string())
    })();
    unsafe {
        RoUninitialize();
    }
    match result {
        Ok(raw) => {
            let trimmed = raw.trim().to_string();
            if trimmed.is_empty() {
                "Area captured — no readable text detected.".into()
            } else {
                crate::services::write_clipboard_text(&trimmed);
                let short: String = trimmed.chars().take(180).collect();
                short
            }
        }
        Err(_) => "Windows OCR language unavailable.".into(),
    }
}
