#![allow(dead_code)]

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostMessageW, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

static HOOK_TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
static HOOK_MSG_ID: AtomicU32 = AtomicU32::new(0);

const VK_CAPITAL: u32 = 0x14;
const VK_SPACE: u32 = 0x20;
const VK_LEFT: u32 = 0x25;
const VK_RIGHT: u32 = 0x27;
const VK_VOLUME_MUTE: u32 = 0xAD;
const VK_VOLUME_DOWN: u32 = 0xAE;
const VK_VOLUME_UP: u32 = 0xAF;
const VK_LSHIFT: u32 = 0xA0;
const VK_RSHIFT: u32 = 0xA1;
const VK_LMENU: u32 = 0xA4;
const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let vk = kb.vkCode;
            // Zero allocations, zero locks: post only relevant keys to the UI thread.
            let interested = matches!(
                vk,
                VK_CAPITAL
                    | VK_VOLUME_MUTE
                    | VK_VOLUME_DOWN
                    | VK_VOLUME_UP
                    | VK_LEFT
                    | VK_RIGHT
                    | VK_SPACE
                    | VK_LSHIFT
                    | VK_RSHIFT
                    | VK_LMENU
                    | VK_LWIN
                    | VK_RWIN
            );
            if interested {
                let raw_hwnd = HOOK_TARGET_HWND.load(Ordering::Relaxed);
                let msg_id = HOOK_MSG_ID.load(Ordering::Relaxed);
                if raw_hwnd != 0 && msg_id != 0 {
                    let _ = PostMessageW(
                        HWND(raw_hwnd as *mut _),
                        msg_id,
                        WPARAM(vk as usize),
                        LPARAM(kb.flags.0 as isize),
                    );
                }
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

/// Dedicated zero-poll background thread running `WH_KEYBOARD_LL` for instant
/// Caps Lock, Volume, Arrow page nav, and Input-language notifications.
pub struct KeyboardHookHandle {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl KeyboardHookHandle {
    pub fn start(target_hwnd: HWND, msg_id: u32) -> Self {
        HOOK_TARGET_HWND.store(target_hwnd.0 as isize, Ordering::Release);
        HOOK_MSG_ID.store(msg_id, Ordering::Release);

        let tid_shared = std::sync::Arc::new(AtomicU32::new(0));
        let tid_tx = tid_shared.clone();
        let join = std::thread::Builder::new()
            .name("intip-kb-hook".into())
            .spawn(move || unsafe {
                tid_tx.store(GetCurrentThreadId(), Ordering::Release);
                let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), None, 0);
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if let Ok(h) = hook {
                    let _ = UnhookWindowsHookEx(h);
                }
            })
            .ok();

        for _ in 0..50 {
            let tid = tid_shared.load(Ordering::Acquire);
            if tid != 0 {
                return Self {
                    thread_id: tid,
                    join,
                };
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        Self {
            thread_id: tid_shared.load(Ordering::Acquire),
            join,
        }
    }
}

impl Drop for KeyboardHookHandle {
    fn drop(&mut self) {
        HOOK_TARGET_HWND.store(0, Ordering::Release);
        if self.thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
