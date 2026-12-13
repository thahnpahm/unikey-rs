use std::mem::size_of;
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, SetForegroundWindow, TrackPopupMenu,
    HICON, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RIGHTBUTTON, WM_APP,
};

use crate::config::{AppConfig, InputMethod};
use crate::win32::icon::to_wide;

pub const WM_TRAY_ICON: u32 = WM_APP + 1;
pub const TRAY_ICON_ID: u32 = 1;

pub const ID_TRAY_TOGGLE_ENABLED: usize = 2001;
pub const ID_TRAY_OPEN_PANEL: usize = 2002;
pub const ID_TRAY_METHOD_TELEX: usize = 2003;
pub const ID_TRAY_METHOD_VNI: usize = 2004;
pub const ID_TRAY_METHOD_SIMPLE_TELEX: usize = 2005;
pub const ID_TRAY_CLIP_REMOVE_MARKS: usize = 2006;
pub const ID_TRAY_CHECK_UPDATE: usize = 2007;
pub const ID_TRAY_EXIT: usize = 2099;

pub fn add_tray_icon(hwnd: HWND, hicon: HICON, config: &AppConfig) {
    let nid = build_nid(hwnd, hicon, config);
    unsafe {
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

pub fn update_tray_icon(hwnd: HWND, hicon: HICON, config: &AppConfig) {
    let nid = build_nid(hwnd, hicon, config);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

pub fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn build_nid(hwnd: HWND, hicon: HICON, config: &AppConfig) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_ICON;
    nid.hIcon = hicon;

    let mode_str = if config.enabled {
        "Tiếng Việt (V)"
    } else {
        "Tiếng Anh (E)"
    };
    let method_str = match config.input_method {
        InputMethod::Telex => "Telex",
        InputMethod::Vni => "VNI",
        InputMethod::SimpleTelex => "Simple Telex",
    };
    let tip = format!(
        "UniKey-RS v{} - {mode_str} [{method_str}]",
        env!("CARGO_PKG_VERSION")
    );
    let wide = to_wide(&tip);
    let copy_len = wide.len().min(nid.szTip.len() - 1);
    nid.szTip[..copy_len].copy_from_slice(&wide[..copy_len]);
    nid.szTip[copy_len] = 0;
    nid
}

pub fn show_tray_menu(hwnd: HWND, config: &AppConfig) {
    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }

        let toggle_label = if config.enabled {
            to_wide("Tắt tiếng Việt (chuyển sang E)")
        } else {
            to_wide("Bật tiếng Việt (chuyển sang V)")
        };
        let panel_label = to_wide("Bảng điều khiển...");
        let telex_label = to_wide("Kiểu gõ: Telex");
        let vni_label = to_wide("Kiểu gõ: VNI");
        let simple_telex_label = to_wide("Kiểu gõ: Simple Telex");
        let clip_label = to_wide("Bỏ dấu văn bản trong Clipboard");
        let update_label = to_wide("Kiểm tra cập nhật...");
        let exit_label = to_wide("Kết thúc");

        AppendMenuW(hmenu, MF_STRING, ID_TRAY_TOGGLE_ENABLED, toggle_label.as_ptr());
        AppendMenuW(hmenu, MF_STRING, ID_TRAY_OPEN_PANEL, panel_label.as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());

        AppendMenuW(
            hmenu,
            MF_STRING | if config.input_method == InputMethod::Telex { MF_CHECKED } else { MF_UNCHECKED },
            ID_TRAY_METHOD_TELEX,
            telex_label.as_ptr(),
        );
        AppendMenuW(
            hmenu,
            MF_STRING | if config.input_method == InputMethod::Vni { MF_CHECKED } else { MF_UNCHECKED },
            ID_TRAY_METHOD_VNI,
            vni_label.as_ptr(),
        );
        AppendMenuW(
            hmenu,
            MF_STRING | if config.input_method == InputMethod::SimpleTelex { MF_CHECKED } else { MF_UNCHECKED },
            ID_TRAY_METHOD_SIMPLE_TELEX,
            simple_telex_label.as_ptr(),
        );

        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(hmenu, MF_STRING, ID_TRAY_CLIP_REMOVE_MARKS, clip_label.as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(hmenu, MF_STRING, ID_TRAY_CHECK_UPDATE, update_label.as_ptr());
        AppendMenuW(hmenu, MF_STRING, ID_TRAY_EXIT, exit_label.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            hmenu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        );
        DestroyMenu(hmenu);
    }
}
