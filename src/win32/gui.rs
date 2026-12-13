use std::mem::size_of;
use std::ptr;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{FreeLibrary, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, Ellipse,
    EndPaint, FillRect, GetSysColorBrush, InvalidateRect, RoundRect, SelectObject, SetBkMode,
    SetTextColor, UpdateWindow, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    FF_SWISS, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC, HFONT, HPEN, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Controls::{BST_CHECKED, DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect,
    GetDlgCtrlID, GetDlgItem, GetWindowTextLengthW, GetWindowTextW, LoadCursorW, MessageBoxW,
    PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW, SetForegroundWindow,
    SetWindowPos, SetWindowTextW, ShowWindow, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX,
    BS_OWNERDRAW,
    CBN_SELCHANGE, CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CW_USEDEFAULT, ES_AUTOHSCROLL, HICON, IDC_ARROW, IDYES, LBS_NOTIFY, LB_ADDSTRING,
    LB_GETCURSEL, LB_RESETCONTENT, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK,
    MB_YESNO, SWP_NOMOVE, SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_PAINT, WM_SETFONT,
    WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::config::{InputMethod, MacroEntry, ToggleShortcut, ToneStyle};
use crate::converter;
use crate::updater::{
    check_for_updates_async, download_and_install_update, take_pending_update_result,
    UpdateCheckResult, CURRENT_VERSION,
};
use crate::win32::autostart;
use crate::win32::clipboard;
use crate::win32::icon::{paint_logo_badge, to_wide};
use crate::win32::tray::{
    self, ID_TRAY_CHECK_UPDATE, ID_TRAY_CLIP_REMOVE_MARKS, ID_TRAY_EXIT,
    ID_TRAY_METHOD_SIMPLE_TELEX, ID_TRAY_METHOD_TELEX, ID_TRAY_METHOD_VNI, ID_TRAY_OPEN_PANEL,
    ID_TRAY_TOGGLE_ENABLED, WM_TRAY_ICON,
};
use crate::win32::{
    with_app_state, WM_APP_DOWNLOAD_RESULT, WM_APP_SHOW_WINDOW, WM_APP_SYNC_UI,
    WM_APP_UPDATE_RESULT,
};

static PENDING_DOWNLOAD_RESULT: Mutex<Option<(Result<String, String>, String)>> = Mutex::new(None);

pub const WINDOW_CLASS_NAME: &str = "UniKeyRsMainWindow";

const ID_BTN_TOGGLE: i32 = 1001;
const ID_CMB_METHOD: i32 = 1002;
const ID_CMB_SHORTCUT: i32 = 1003;
const ID_CHK_MODERN_TONE: i32 = 1004;
const ID_CHK_SPELL: i32 = 1005;
const ID_CHK_MACRO: i32 = 1006;
const ID_CHK_AUTOSTART: i32 = 1007;
const ID_LST_MACROS: i32 = 1008;
const ID_EDT_MACRO_KEY: i32 = 1009;
const ID_EDT_MACRO_VAL: i32 = 1010;
const ID_BTN_MACRO_ADD: i32 = 1011;
const ID_BTN_MACRO_DEL: i32 = 1012;
const ID_BTN_CLIP_STRIP: i32 = 1013;
const ID_BTN_CLIP_UPPER: i32 = 1014;
const ID_BTN_CLIP_LOWER: i32 = 1015;
const ID_BTN_CLIP_TCVN3: i32 = 1016;
const ID_BTN_CLIP_VNI: i32 = 1017;
const ID_LBL_STATUS: i32 = 1018;
const ID_BTN_HIDE: i32 = 1019;
const ID_BTN_EXIT: i32 = 1020;
const ID_CHK_AUTO_UPDATE: i32 = 1021;
const ID_BTN_CHECK_UPDATE: i32 = 1022;
const ID_CHK_SMART_ENGLISH: i32 = 1023;

const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;

const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWCP_ROUND: u32 = 2;

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
}

const COLOR_CANVAS_RGB: u32 = 0xF3F4F6;
const COLOR_CANVAS: u32 = rgb(0xF3, 0xF4, 0xF6);
const COLOR_CARD: u32 = rgb(0xFF, 0xFF, 0xFF);
const COLOR_BORDER: u32 = rgb(0xE2, 0xE8, 0xF0);
const COLOR_TEXT_PRIMARY: u32 = rgb(0x0F, 0x17, 0x2A);
const COLOR_TEXT_MUTED: u32 = rgb(0x64, 0x74, 0x8B);
const COLOR_PILL_VI: u32 = rgb(0xDC, 0x26, 0x26);
const COLOR_PILL_VI_PRESSED: u32 = rgb(0xB9, 0x1C, 0x1C);
const COLOR_PILL_EN: u32 = rgb(0x25, 0x63, 0xEB);
const COLOR_PILL_EN_PRESSED: u32 = rgb(0x1D, 0x4E, 0xD8);
const COLOR_WHITE: u32 = rgb(0xFF, 0xFF, 0xFF);
const COLOR_BTN_BG: u32 = rgb(0xF8, 0xFA, 0xFC);
const COLOR_BTN_PRESSED: u32 = rgb(0xE2, 0xE8, 0xF0);
const COLOR_BTN_BORDER: u32 = rgb(0xCB, 0xD5, 0xE1);
const COLOR_BTN_EXIT_BORDER: u32 = rgb(0xFC, 0xA5, 0xA5);
const COLOR_BTN_EXIT_PRESSED: u32 = rgb(0xFE, 0xE2, 0xE2);

const CLIENT_W: i32 = 488;
const CLIENT_H: i32 = 604;

fn scale(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

fn create_segoe_font(dpi: u32, px: i32, weight: u32) -> HFONT {
    let height = -scale(px, dpi);
    let face = to_wide("Segoe UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            face.as_ptr(),
        )
    }
}

pub fn create_ui_font(dpi: u32) -> HFONT {
    create_segoe_font(dpi, 14, FW_NORMAL)
}

unsafe fn apply_win11_dwm_style(hwnd: HWND) {
    type DwmSetWindowAttributeFn = unsafe extern "system" fn(
        hwnd: HWND,
        dw_attribute: u32,
        pv_attribute: *const core::ffi::c_void,
        cb_attribute: u32,
    ) -> i32;

    let dll_name = to_wide("dwmapi.dll");
    let hmod = LoadLibraryW(dll_name.as_ptr());
    if hmod.is_null() {
        return;
    }

    if let Some(proc) = GetProcAddress(hmod, b"DwmSetWindowAttribute\0".as_ptr()) {
        let dwm_set: DwmSetWindowAttributeFn = std::mem::transmute(proc);
        let corner_pref = DWMWCP_ROUND;
        let _ = dwm_set(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const u32 as *const core::ffi::c_void,
            size_of::<u32>() as u32,
        );
        let caption_color = COLOR_CANVAS;
        let _ = dwm_set(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption_color as *const u32 as *const core::ffi::c_void,
            size_of::<u32>() as u32,
        );
    }

    FreeLibrary(hmod);
}

pub fn register_and_create_window(hinstance: HINSTANCE, icon: HICON) -> Result<HWND, String> {
    let class_name = to_wide(WINDOW_CLASS_NAME);
    let title = to_wide(&format!("UniKey-RS v{CURRENT_VERSION}"));

    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: icon,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon,
        };

        if RegisterClassExW(&wc) == 0 {
            return Err("RegisterClassExW failed".to_string());
        }

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CLIENT_W + 16,
            CLIENT_H + 40,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        );

        if hwnd.is_null() {
            return Err("CreateWindowExW failed".to_string());
        }

        apply_win11_dwm_style(hwnd);

        let dpi = GetDpiForWindow(hwnd).max(96);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: scale(CLIENT_W, dpi),
            bottom: scale(CLIENT_H, dpi),
        };
        AdjustWindowRectEx(&mut rect, style, 0, 0);
        SetWindowPos(
            hwnd,
            ptr::null_mut(),
            0,
            0,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_NOMOVE | SWP_NOZORDER,
        );

        Ok(hwnd)
    }
}

unsafe fn create_ctrl(
    parent: HWND,
    hinstance: HINSTANCE,
    font: HFONT,
    class: &str,
    text: &str,
    style: u32,
    ex_style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: i32,
    dpi: u32,
) -> HWND {
    let cls_w = to_wide(class);
    let txt_w = to_wide(text);
    let ctrl = CreateWindowExW(
        ex_style,
        cls_w.as_ptr(),
        txt_w.as_ptr(),
        style,
        scale(x, dpi),
        scale(y, dpi),
        scale(w, dpi),
        scale(h, dpi),
        parent,
        id as isize as _,
        hinstance,
        ptr::null(),
    );
    if !ctrl.is_null() && !font.is_null() {
        SendMessageW(ctrl, WM_SETFONT, font as WPARAM, 1);
    }
    ctrl
}

unsafe fn build_controls(
    hwnd: HWND,
    hinstance: HINSTANCE,
    font: HFONT,
    font_small: HFONT,
    dpi: u32,
) {
    let owner_btn_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32;
    let chk_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32;
    let lbl_style = WS_CHILD | WS_VISIBLE;
    let cmb_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST as u32;
    let edt_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32;
    let lst_style =
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WS_VSCROLL | LBS_NOTIFY as u32;

    // Hero pill toggle button
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "",
        owner_btn_style,
        0,
        282,
        19,
        190,
        38,
        ID_BTN_TOGGLE,
        dpi,
    );

    // Card 1: Cấu hình gõ
    create_ctrl(
        hwnd, hinstance, font, "STATIC", "Kiểu gõ:", lbl_style, 0, 30, 117, 74, 20, 0, dpi,
    );
    let cmb_method = create_ctrl(
        hwnd, hinstance, font, "COMBOBOX", "", cmb_style, 0, 108, 113, 132, 140, ID_CMB_METHOD,
        dpi,
    );
    for item in ["Telex", "VNI", "Simple Telex"] {
        let w = to_wide(item);
        SendMessageW(cmb_method, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }

    create_ctrl(
        hwnd, hinstance, font, "STATIC", "Phím tắt:", lbl_style, 0, 254, 117, 66, 20, 0, dpi,
    );
    let cmb_shortcut = create_ctrl(
        hwnd,
        hinstance,
        font,
        "COMBOBOX",
        "",
        cmb_style,
        0,
        324,
        113,
        132,
        120,
        ID_CMB_SHORTCUT,
        dpi,
    );
    for item in ["Ctrl + Shift", "Alt + Z"] {
        let w = to_wide(item);
        SendMessageW(cmb_shortcut, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }

    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Đặt dấu kiểu mới (hoà, thuý, khoẻ)",
        chk_style,
        0,
        30,
        146,
        426,
        22,
        ID_CHK_MODERN_TONE,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Kiểm tra chính tả && tự khôi phục từ tiếng Anh",
        chk_style,
        0,
        30,
        171,
        426,
        22,
        ID_CHK_SPELL,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Tự nhận diện tiếng Anh xen kẽ thông minh",
        chk_style,
        0,
        30,
        196,
        426,
        22,
        ID_CHK_SMART_ENGLISH,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Cho phép gõ tắt (Macro)",
        chk_style,
        0,
        30,
        221,
        204,
        22,
        ID_CHK_MACRO,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Khởi động cùng Windows",
        chk_style,
        0,
        244,
        221,
        214,
        22,
        ID_CHK_AUTOSTART,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Tự động kiểm tra cập nhật khi khởi động",
        chk_style,
        0,
        30,
        246,
        426,
        22,
        ID_CHK_AUTO_UPDATE,
        dpi,
    );

    // Card 2: Bảng gõ tắt nhanh (Macro)
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "LISTBOX",
        "",
        lst_style,
        0,
        30,
        330,
        238,
        112,
        ID_LST_MACROS,
        dpi,
    );
    create_ctrl(
        hwnd, hinstance, font_small, "STATIC", "Từ tắt:", lbl_style, 0, 280, 328, 176, 16, 0, dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "EDIT",
        "",
        edt_style,
        0,
        280,
        346,
        176,
        22,
        ID_EDT_MACRO_KEY,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font_small,
        "STATIC",
        "Nội dung:",
        lbl_style,
        0,
        280,
        372,
        176,
        16,
        0,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "EDIT",
        "",
        edt_style,
        0,
        280,
        390,
        176,
        22,
        ID_EDT_MACRO_VAL,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Thêm",
        owner_btn_style,
        0,
        280,
        418,
        84,
        24,
        ID_BTN_MACRO_ADD,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Xóa",
        owner_btn_style,
        0,
        372,
        418,
        84,
        24,
        ID_BTN_MACRO_DEL,
        dpi,
    );

    // Card 3: Công cụ Clipboard
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Bỏ dấu",
        owner_btn_style,
        0,
        30,
        498,
        74,
        26,
        ID_BTN_CLIP_STRIP,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "CHỮ HOA",
        owner_btn_style,
        0,
        110,
        498,
        78,
        26,
        ID_BTN_CLIP_UPPER,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "chữ thường",
        owner_btn_style,
        0,
        194,
        498,
        86,
        26,
        ID_BTN_CLIP_LOWER,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "TCVN3→Uni",
        owner_btn_style,
        0,
        286,
        498,
        88,
        26,
        ID_BTN_CLIP_TCVN3,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "VNI→Uni",
        owner_btn_style,
        0,
        380,
        498,
        76,
        26,
        ID_BTN_CLIP_VNI,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font_small,
        "STATIC",
        "",
        lbl_style,
        0,
        30,
        528,
        426,
        18,
        ID_LBL_STATUS,
        dpi,
    );

    // Footer actions
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Kiểm tra cập nhật",
        owner_btn_style,
        0,
        16,
        562,
        148,
        30,
        ID_BTN_CHECK_UPDATE,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Đóng (Ẩn khay)",
        owner_btn_style,
        0,
        238,
        562,
        130,
        30,
        ID_BTN_HIDE,
        dpi,
    );
    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Kết thúc",
        owner_btn_style,
        0,
        376,
        562,
        96,
        30,
        ID_BTN_EXIT,
        dpi,
    );
}

pub fn sync_controls_from_state(hwnd: HWND) {
    let snapshot = with_app_state(|state| {
        if !state.preview_mode {
            let active_icon = state.active_icon();
            tray::update_tray_icon(hwnd, active_icon, &state.config);
        }
        state.config.clone()
    });

    let Some(cfg) = snapshot else {
        return;
    };

    unsafe {
        let toggle_txt = if cfg.enabled {
            "TIẾNG VIỆT (V)"
        } else {
            "TIẾNG ANH (E)"
        };
        set_ctrl_text(hwnd, ID_BTN_TOGGLE, toggle_txt);
        let btn_toggle = GetDlgItem(hwnd, ID_BTN_TOGGLE);
        if !btn_toggle.is_null() {
            InvalidateRect(btn_toggle, ptr::null(), 1);
        }

        let cmb_method = GetDlgItem(hwnd, ID_CMB_METHOD);
        SendMessageW(
            cmb_method,
            CB_SETCURSEL,
            cfg.input_method.as_index() as WPARAM,
            0,
        );

        let cmb_shortcut = GetDlgItem(hwnd, ID_CMB_SHORTCUT);
        SendMessageW(
            cmb_shortcut,
            CB_SETCURSEL,
            cfg.toggle_shortcut.as_index() as WPARAM,
            0,
        );

        set_checked(hwnd, ID_CHK_MODERN_TONE, cfg.tone_style == ToneStyle::Modern);
        set_checked(hwnd, ID_CHK_SPELL, cfg.spell_check);
        set_checked(hwnd, ID_CHK_SMART_ENGLISH, cfg.smart_english);
        set_checked(hwnd, ID_CHK_MACRO, cfg.macro_enabled);
        set_checked(hwnd, ID_CHK_AUTOSTART, cfg.start_with_windows);
        set_checked(hwnd, ID_CHK_AUTO_UPDATE, cfg.auto_check_updates);

        let lst = GetDlgItem(hwnd, ID_LST_MACROS);
        SendMessageW(lst, LB_RESETCONTENT, 0, 0);
        for m in &cfg.macros {
            let line = to_wide(&format!("{}  →  {}", m.key, m.value));
            SendMessageW(lst, LB_ADDSTRING, 0, line.as_ptr() as LPARAM);
        }

        // Redraw hero logo badge to match V/E mode
        let dpi = GetDpiForWindow(hwnd).max(96);
        let badge_rect = RECT {
            left: scale(16, dpi),
            top: scale(16, dpi),
            right: scale(62, dpi),
            bottom: scale(62, dpi),
        };
        InvalidateRect(hwnd, &badge_rect, 0);
    }
}

unsafe fn set_ctrl_text(hwnd: HWND, id: i32, text: &str) {
    let ctrl = GetDlgItem(hwnd, id);
    if !ctrl.is_null() {
        let w = to_wide(text);
        SetWindowTextW(ctrl, w.as_ptr());
    }
}

unsafe fn get_ctrl_text(hwnd: HWND, id: i32) -> String {
    let ctrl = GetDlgItem(hwnd, id);
    if ctrl.is_null() {
        return String::new();
    }
    let len = GetWindowTextLengthW(ctrl);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = GetWindowTextW(ctrl, buf.as_mut_ptr(), len + 1);
    String::from_utf16_lossy(&buf[..copied as usize])
}

unsafe fn set_checked(hwnd: HWND, id: i32, checked: bool) {
    let ctrl = GetDlgItem(hwnd, id);
    if !ctrl.is_null() {
        SendMessageW(ctrl, BM_SETCHECK, if checked { 1 } else { 0 }, 0);
    }
}

unsafe fn is_checked(hwnd: HWND, id: i32) -> bool {
    let ctrl = GetDlgItem(hwnd, id);
    !ctrl.is_null() && SendMessageW(ctrl, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED
}

pub fn show_main_window(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}

unsafe fn run_clipboard_convert<F>(hwnd: HWND, label: &str, f: F)
where
    F: FnOnce(&str) -> String,
{
    match clipboard::get_clipboard_text(hwnd) {
        Some(txt) if !txt.is_empty() => {
            let converted = f(&txt);
            if clipboard::set_clipboard_text(hwnd, &converted) {
                set_ctrl_text(hwnd, ID_LBL_STATUS, &format!("Đã chuyển Clipboard ({label})"));
            } else {
                set_ctrl_text(hwnd, ID_LBL_STATUS, "Không thể ghi vào Clipboard.");
            }
        }
        _ => {
            set_ctrl_text(hwnd, ID_LBL_STATUS, "Clipboard không có văn bản Unicode.");
        }
    }
}

unsafe fn trigger_manual_update_check(hwnd: HWND) {
    let already_checking = with_app_state(|state| {
        if state.update_checking {
            true
        } else {
            state.update_checking = true;
            false
        }
    })
    .unwrap_or(false);

    if already_checking {
        set_ctrl_text(hwnd, ID_LBL_STATUS, "Đang kiểm tra cập nhật...");
        return;
    }

    set_ctrl_text(hwnd, ID_LBL_STATUS, "Đang kiểm tra cập nhật...");
    check_for_updates_async(hwnd as isize, WM_APP_UPDATE_RESULT, false);
}

unsafe fn handle_update_result(hwnd: HWND) {
    with_app_state(|state| {
        state.update_checking = false;
    });

    let Some((result, silent)) = take_pending_update_result() else {
        return;
    };

    let title_w = to_wide("Cập nhật UniKey-RS");
    match result {
        UpdateCheckResult::UpdateAvailable(info) => {
            set_ctrl_text(
                hwnd,
                ID_LBL_STATUS,
                &format!("Có bản cập nhật mới: v{}", info.version),
            );
            let mut notes = info.notes.trim().to_string();
            if notes.chars().count() > 260 {
                notes = notes.chars().take(260).collect::<String>() + "...";
            }
            let prompt = if notes.is_empty() {
                format!(
                    "Đã có UniKey-RS v{} (hiện tại v{}).\n\nBạn có muốn tải xuống và cài đặt ngay không?",
                    info.version, CURRENT_VERSION
                )
            } else {
                format!(
                    "Đã có UniKey-RS v{} (hiện tại v{}).\n\nThay đổi mới:\n{}\n\nBạn có muốn tải xuống và cài đặt ngay không?",
                    info.version, CURRENT_VERSION, notes
                )
            };
            let prompt_w = to_wide(&prompt);
            let choice = MessageBoxW(
                hwnd,
                prompt_w.as_ptr(),
                title_w.as_ptr(),
                MB_YESNO | MB_ICONINFORMATION,
            );
            if choice == IDYES {
                let already_busy = with_app_state(|state| {
                    if state.update_checking {
                        true
                    } else {
                        state.update_checking = true;
                        false
                    }
                })
                .unwrap_or(false);
                if already_busy {
                    return;
                }
                set_ctrl_text(hwnd, ID_LBL_STATUS, "Đang tải xuống bản cập nhật...");
                UpdateWindow(hwnd);
                let hwnd_raw = hwnd as isize;
                std::thread::spawn(move || {
                    let html_url = info.html_url.clone();
                    let res = download_and_install_update(&info);
                    let mut guard = match PENDING_DOWNLOAD_RESULT.lock() {
                        Ok(g) => g,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                    *guard = Some((res, html_url));
                    drop(guard);
                    PostMessageW(hwnd_raw as HWND, WM_APP_DOWNLOAD_RESULT, 0, 0);
                });
            }
        }
        UpdateCheckResult::UpToDate { current } => {
            if !silent {
                let msg = format!("Bạn đang sử dụng phiên bản mới nhất (v{current}).");
                set_ctrl_text(hwnd, ID_LBL_STATUS, &msg);
                let msg_w = to_wide(&msg);
                MessageBoxW(
                    hwnd,
                    msg_w.as_ptr(),
                    title_w.as_ptr(),
                    MB_OK | MB_ICONINFORMATION,
                );
            }
        }
        UpdateCheckResult::Error(err) => {
            if !silent {
                set_ctrl_text(hwnd, ID_LBL_STATUS, "Không thể kiểm tra cập nhật.");
                let err_w = to_wide(&format!("Không thể kiểm tra cập nhật:\n{err}"));
                MessageBoxW(
                    hwnd,
                    err_w.as_ptr(),
                    title_w.as_ptr(),
                    MB_OK | MB_ICONWARNING,
                );
            }
        }
    }
}

unsafe fn handle_download_result(hwnd: HWND) {
    with_app_state(|state| {
        state.update_checking = false;
    });

    let taken = match PENDING_DOWNLOAD_RESULT.lock() {
        Ok(mut guard) => guard.take(),
        Err(poisoned) => poisoned.into_inner().take(),
    };
    let Some((result, html_url)) = taken else {
        return;
    };

    match result {
        Ok(_) => {
            DestroyWindow(hwnd);
        }
        Err(err) => {
            set_ctrl_text(hwnd, ID_LBL_STATUS, "Tải cập nhật thất bại.");
            let title_w = to_wide("Cập nhật UniKey-RS");
            let err_w = to_wide(&format!(
                "Không thể tải hoặc khởi chạy trình cài đặt:\n{err}\n\nTrang phát hành: {html_url}"
            ));
            MessageBoxW(hwnd, err_w.as_ptr(), title_w.as_ptr(), MB_OK | MB_ICONERROR);
        }
    }
}

unsafe fn paint_card(
    hdc: HDC,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
    dpi: u32,
    brush_card: HBRUSH,
    pen_border: HPEN,
    font_section: HFONT,
) {
    let r = scale(12, dpi);
    let old_brush = SelectObject(hdc, brush_card);
    let old_pen = SelectObject(hdc, pen_border);
    RoundRect(
        hdc,
        scale(x, dpi),
        scale(y, dpi),
        scale(x + w, dpi),
        scale(y + h, dpi),
        r,
        r,
    );
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);

    let old_font = SelectObject(hdc, font_section);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, COLOR_TEXT_PRIMARY);
    let mut title_w = to_wide(title);
    let mut rc = RECT {
        left: scale(x + 14, dpi),
        top: scale(y + 10, dpi),
        right: scale(x + w - 14, dpi),
        bottom: scale(y + 30, dpi),
    };
    DrawTextW(
        hdc,
        title_w.as_mut_ptr(),
        -1,
        &mut rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(hdc, old_font);
}

unsafe fn paint_window(hwnd: HWND) {
    let (is_vi, brush_canvas, brush_card, pen_border, font_title, font_section, font_small) =
        with_app_state(|state| {
            (
                state.config.enabled,
                state.brush_canvas,
                state.brush_card,
                state.pen_border,
                state.font_title,
                state.font_section,
                state.font_small,
            )
        })
        .unwrap_or((
            true,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        ));

    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    if hdc.is_null() {
        return;
    }

    let dpi = GetDpiForWindow(hwnd).max(96);
    if !brush_canvas.is_null() {
        let mut client_rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client_rc);
        FillRect(hdc, &client_rc, brush_canvas);
    }

    // Hero logo badge
    let badge_size = scale(42, dpi);
    paint_logo_badge(
        hdc,
        scale(16, dpi),
        scale(17, dpi),
        badge_size,
        is_vi,
        COLOR_CANVAS_RGB,
    );

    // Hero title & subtitle
    SetBkMode(hdc, TRANSPARENT as i32);
    if !font_title.is_null() {
        let old_font = SelectObject(hdc, font_title);
        SetTextColor(hdc, COLOR_TEXT_PRIMARY);
        let mut title_w = to_wide("UniKey-RS");
        let mut rc = RECT {
            left: scale(68, dpi),
            top: scale(15, dpi),
            right: scale(274, dpi),
            bottom: scale(41, dpi),
        };
        DrawTextW(
            hdc,
            title_w.as_mut_ptr(),
            -1,
            &mut rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
    }

    if !font_small.is_null() {
        let old_font = SelectObject(hdc, font_small);
        SetTextColor(hdc, COLOR_TEXT_MUTED);
        let mut sub_w = to_wide(&format!("v{CURRENT_VERSION} • Bộ gõ tiếng Việt"));
        let mut rc = RECT {
            left: scale(68, dpi),
            top: scale(40, dpi),
            right: scale(274, dpi),
            bottom: scale(58, dpi),
        };
        DrawTextW(
            hdc,
            sub_w.as_mut_ptr(),
            -1,
            &mut rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
    }

    if !brush_card.is_null() && !pen_border.is_null() && !font_section.is_null() {
        // Card 1: Cấu hình gõ
        paint_card(
            hdc,
            16,
            74,
            456,
            208,
            "Cấu hình gõ",
            dpi,
            brush_card,
            pen_border,
            font_section,
        );
        // Card 2: Bảng gõ tắt nhanh (Macro)
        paint_card(
            hdc,
            16,
            294,
            456,
            160,
            "Bảng gõ tắt nhanh (Macro)",
            dpi,
            brush_card,
            pen_border,
            font_section,
        );
        // Card 3: Công cụ Clipboard
        paint_card(
            hdc,
            16,
            466,
            456,
            84,
            "Công cụ Clipboard",
            dpi,
            brush_card,
            pen_border,
            font_section,
        );
    }

    EndPaint(hwnd, &ps);
}

unsafe fn draw_toggle_pill(hwnd: HWND, dis: &DRAWITEMSTRUCT) {
    let (is_vi, brush_canvas, font_bold) = with_app_state(|state| {
        (state.config.enabled, state.brush_canvas, state.font_bold)
    })
    .unwrap_or((true, ptr::null_mut(), ptr::null_mut()));

    let hdc = dis.hDC;
    let rc = dis.rcItem;
    if !brush_canvas.is_null() {
        FillRect(hdc, &rc, brush_canvas);
    }

    let pressed = (dis.itemState & ODS_SELECTED) != 0;
    let focused = (dis.itemState & ODS_FOCUS) != 0;
    let fill_color = match (is_vi, pressed) {
        (true, false) => COLOR_PILL_VI,
        (true, true) => COLOR_PILL_VI_PRESSED,
        (false, false) => COLOR_PILL_EN,
        (false, true) => COLOR_PILL_EN_PRESSED,
    };
    let border_color = if focused {
        COLOR_TEXT_PRIMARY
    } else {
        fill_color
    };

    let pill_brush = CreateSolidBrush(fill_color);
    let pill_pen = CreatePen(PS_SOLID as i32, 1, border_color);
    let old_brush = SelectObject(hdc, pill_brush);
    let old_pen = SelectObject(hdc, pill_pen);
    let radius = (rc.bottom - rc.top).max(16);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    DeleteObject(pill_pen);
    DeleteObject(pill_brush);

    // Small white mode indicator dot on left side of pill
    let dpi = GetDpiForWindow(hwnd).max(96);
    let dot_d = scale(8, dpi);
    let dot_x = rc.left + scale(16, dpi);
    let dot_y = rc.top + ((rc.bottom - rc.top) - dot_d) / 2;
    let dot_brush = CreateSolidBrush(COLOR_WHITE);
    let dot_pen = CreatePen(PS_SOLID as i32, 1, COLOR_WHITE);
    let old_brush = SelectObject(hdc, dot_brush);
    let old_pen = SelectObject(hdc, dot_pen);
    Ellipse(hdc, dot_x, dot_y, dot_x + dot_d, dot_y + dot_d);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    DeleteObject(dot_pen);
    DeleteObject(dot_brush);

    let old_font = if !font_bold.is_null() {
        SelectObject(hdc, font_bold)
    } else {
        ptr::null_mut()
    };
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, COLOR_WHITE);
    let mut txt_w = to_wide(if is_vi {
        "TIẾNG VIỆT (V)"
    } else {
        "TIẾNG ANH (E)"
    });
    let mut text_rc = RECT {
        left: rc.left + scale(22, dpi),
        top: rc.top,
        right: rc.right - scale(8, dpi),
        bottom: rc.bottom,
    };
    DrawTextW(
        hdc,
        txt_w.as_mut_ptr(),
        -1,
        &mut text_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    if !old_font.is_null() {
        SelectObject(hdc, old_font);
    }
}

unsafe fn draw_modern_button(hwnd: HWND, dis: &DRAWITEMSTRUCT) {
    let id = dis.CtlID as i32;
    let (brush_canvas, brush_card, ui_font, font_bold) = with_app_state(|state| {
        (
            state.brush_canvas,
            state.brush_card,
            state.ui_font,
            state.font_bold,
        )
    })
    .unwrap_or((
        ptr::null_mut(),
        ptr::null_mut(),
        ptr::null_mut(),
        ptr::null_mut(),
    ));

    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let on_canvas = matches!(id, ID_BTN_CHECK_UPDATE | ID_BTN_HIDE | ID_BTN_EXIT);
    let parent_brush = if on_canvas { brush_canvas } else { brush_card };
    if !parent_brush.is_null() {
        FillRect(hdc, &rc, parent_brush);
    }

    let pressed = (dis.itemState & ODS_SELECTED) != 0;
    let focused = (dis.itemState & ODS_FOCUS) != 0;

    let (fill_color, border_color, text_color, use_bold) = match id {
        ID_BTN_HIDE => (
            if pressed {
                COLOR_PILL_EN_PRESSED
            } else {
                COLOR_PILL_EN
            },
            if focused {
                COLOR_TEXT_PRIMARY
            } else {
                COLOR_PILL_EN
            },
            COLOR_WHITE,
            true,
        ),
        ID_BTN_EXIT => (
            if pressed {
                COLOR_BTN_EXIT_PRESSED
            } else {
                COLOR_CARD
            },
            if focused {
                COLOR_PILL_VI
            } else {
                COLOR_BTN_EXIT_BORDER
            },
            COLOR_PILL_VI,
            false,
        ),
        _ => (
            if pressed {
                COLOR_BTN_PRESSED
            } else {
                COLOR_BTN_BG
            },
            if focused {
                COLOR_PILL_EN
            } else {
                COLOR_BTN_BORDER
            },
            COLOR_TEXT_PRIMARY,
            false,
        ),
    };

    let dpi = GetDpiForWindow(hwnd).max(96);
    let corner = scale(8, dpi);
    let fill_brush = CreateSolidBrush(fill_color);
    let border_pen = CreatePen(PS_SOLID as i32, 1, border_color);
    let old_brush = SelectObject(hdc, fill_brush);
    let old_pen = SelectObject(hdc, border_pen);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, corner, corner);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    DeleteObject(border_pen);
    DeleteObject(fill_brush);

    let len = GetWindowTextLengthW(dis.hwndItem);
    if len > 0 {
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(dis.hwndItem, buf.as_mut_ptr(), len + 1);
        let font = if use_bold && !font_bold.is_null() {
            font_bold
        } else {
            ui_font
        };
        let old_font = if !font.is_null() {
            SelectObject(hdc, font)
        } else {
            ptr::null_mut()
        };
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, text_color);
        let mut text_rc = rc;
        DrawTextW(
            hdc,
            buf.as_mut_ptr(),
            copied,
            &mut text_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        if !old_font.is_null() {
            SelectObject(hdc, old_font);
        }
    }
}

unsafe fn close_or_hide(hwnd: HWND) {
    let preview = with_app_state(|state| state.preview_mode).unwrap_or(false);
    if preview {
        DestroyWindow(hwnd);
    } else {
        ShowWindow(hwnd, SW_HIDE);
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let dpi = GetDpiForWindow(hwnd).max(96);
            let font = create_ui_font(dpi);
            let font_bold = create_segoe_font(dpi, 14, FW_SEMIBOLD);
            let font_title = create_segoe_font(dpi, 20, FW_BOLD);
            let font_section = create_segoe_font(dpi, 14, FW_SEMIBOLD);
            let font_small = create_segoe_font(dpi, 12, FW_NORMAL);
            let brush_canvas = CreateSolidBrush(COLOR_CANVAS);
            let brush_card = CreateSolidBrush(COLOR_CARD);
            let pen_border = CreatePen(PS_SOLID as i32, 1, COLOR_BORDER);

            with_app_state(|state| {
                state.ui_font = font;
                state.font_bold = font_bold;
                state.font_title = font_title;
                state.font_section = font_section;
                state.font_small = font_small;
                state.brush_canvas = brush_canvas;
                state.brush_card = brush_card;
                state.pen_border = pen_border;
            });
            build_controls(hwnd, cs.hInstance, font, font_small, dpi);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_window(hwnd);
            0
        }
        WM_DRAWITEM => {
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            if dis.CtlID == ID_BTN_TOGGLE as u32 {
                draw_toggle_pill(hwnd, dis);
                1
            } else {
                draw_modern_button(hwnd, dis);
                1
            }
        }
        WM_CTLCOLORSTATIC => {
            let hdc = wparam as HDC;
            let ctrl = lparam as HWND;
            let ctrl_id = GetDlgCtrlID(ctrl);
            SetBkMode(hdc, TRANSPARENT as i32);
            SetTextColor(
                hdc,
                if ctrl_id == ID_LBL_STATUS {
                    COLOR_TEXT_MUTED
                } else {
                    COLOR_TEXT_PRIMARY
                },
            );
            let brush = with_app_state(|state| state.brush_card).unwrap_or(ptr::null_mut());
            if !brush.is_null() {
                brush as LRESULT
            } else {
                GetSysColorBrush(COLOR_BTNFACE as i32) as LRESULT
            }
        }
        WM_APP_SYNC_UI => {
            with_app_state(|state| {
                state.save_config();
            });
            sync_controls_from_state(hwnd);
            0
        }
        WM_APP_SHOW_WINDOW => {
            show_main_window(hwnd);
            0
        }
        WM_APP_UPDATE_RESULT => {
            handle_update_result(hwnd);
            0
        }
        WM_APP_DOWNLOAD_RESULT => {
            handle_download_result(hwnd);
            0
        }
        WM_TRAY_ICON => {
            let event = lparam as u32;
            match event {
                WM_LBUTTONUP => {
                    let toggled = with_app_state(|state| {
                        if state.skip_next_lbuttonup {
                            state.skip_next_lbuttonup = false;
                            false
                        } else {
                            state.config.enabled = !state.config.enabled;
                            state.engine.reset();
                            state.save_config();
                            true
                        }
                    })
                    .unwrap_or(false);
                    if toggled {
                        sync_controls_from_state(hwnd);
                    }
                }
                WM_LBUTTONDBLCLK => {
                    with_app_state(|state| {
                        // Reverse the 1st click toggle and ignore the 2nd WM_LBUTTONUP
                        state.config.enabled = !state.config.enabled;
                        state.engine.reset();
                        state.save_config();
                        state.skip_next_lbuttonup = true;
                    });
                    sync_controls_from_state(hwnd);
                    show_main_window(hwnd);
                }
                WM_RBUTTONUP => {
                    if let Some(cfg) = with_app_state(|state| state.config.clone()) {
                        tray::show_tray_menu(hwnd, &cfg);
                    }
                }
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let notif = ((wparam >> 16) & 0xFFFF) as u32;

            match id as usize {
                ID_TRAY_TOGGLE_ENABLED => {
                    with_app_state(|state| {
                        state.config.enabled = !state.config.enabled;
                        state.engine.reset();
                        state.save_config();
                    });
                    sync_controls_from_state(hwnd);
                    return 0;
                }
                ID_TRAY_OPEN_PANEL => {
                    show_main_window(hwnd);
                    return 0;
                }
                ID_TRAY_METHOD_TELEX => {
                    with_app_state(|state| {
                        state.config.input_method = InputMethod::Telex;
                        state.sync_engine_config();
                        state.save_config();
                    });
                    sync_controls_from_state(hwnd);
                    return 0;
                }
                ID_TRAY_METHOD_VNI => {
                    with_app_state(|state| {
                        state.config.input_method = InputMethod::Vni;
                        state.sync_engine_config();
                        state.save_config();
                    });
                    sync_controls_from_state(hwnd);
                    return 0;
                }
                ID_TRAY_METHOD_SIMPLE_TELEX => {
                    with_app_state(|state| {
                        state.config.input_method = InputMethod::SimpleTelex;
                        state.sync_engine_config();
                        state.save_config();
                    });
                    sync_controls_from_state(hwnd);
                    return 0;
                }
                ID_TRAY_CLIP_REMOVE_MARKS => {
                    run_clipboard_convert(hwnd, "Bỏ dấu", converter::remove_diacritics);
                    return 0;
                }
                ID_TRAY_CHECK_UPDATE => {
                    show_main_window(hwnd);
                    trigger_manual_update_check(hwnd);
                    return 0;
                }
                ID_TRAY_EXIT => {
                    DestroyWindow(hwnd);
                    return 0;
                }
                _ => {}
            }

            match id {
                ID_BTN_TOGGLE => {
                    with_app_state(|state| {
                        state.config.enabled = !state.config.enabled;
                        state.engine.reset();
                        state.save_config();
                    });
                    sync_controls_from_state(hwnd);
                }
                ID_CMB_METHOD if notif == CBN_SELCHANGE => {
                    let sel =
                        SendMessageW(GetDlgItem(hwnd, ID_CMB_METHOD), CB_GETCURSEL, 0, 0) as i32;
                    with_app_state(|state| {
                        state.config.input_method = InputMethod::from_index(sel);
                        state.sync_engine_config();
                        state.save_config();
                    });
                    sync_controls_from_state(hwnd);
                }
                ID_CMB_SHORTCUT if notif == CBN_SELCHANGE => {
                    let sel =
                        SendMessageW(GetDlgItem(hwnd, ID_CMB_SHORTCUT), CB_GETCURSEL, 0, 0) as i32;
                    with_app_state(|state| {
                        state.config.toggle_shortcut = ToggleShortcut::from_index(sel);
                        state.save_config();
                    });
                    sync_controls_from_state(hwnd);
                }
                ID_CHK_MODERN_TONE => {
                    let checked = is_checked(hwnd, ID_CHK_MODERN_TONE);
                    with_app_state(|state| {
                        state.config.tone_style = if checked {
                            ToneStyle::Modern
                        } else {
                            ToneStyle::Classic
                        };
                        state.sync_engine_config();
                        state.save_config();
                    });
                }
                ID_CHK_SPELL => {
                    let checked = is_checked(hwnd, ID_CHK_SPELL);
                    with_app_state(|state| {
                        state.config.spell_check = checked;
                        state.config.auto_restore_english = checked;
                        state.sync_engine_config();
                        state.save_config();
                    });
                }
                ID_CHK_SMART_ENGLISH => {
                    let checked = is_checked(hwnd, ID_CHK_SMART_ENGLISH);
                    with_app_state(|state| {
                        state.config.smart_english = checked;
                        state.sync_engine_config();
                        state.save_config();
                    });
                }
                ID_CHK_MACRO => {
                    let checked = is_checked(hwnd, ID_CHK_MACRO);
                    with_app_state(|state| {
                        state.config.macro_enabled = checked;
                        state.save_config();
                    });
                }
                ID_CHK_AUTOSTART => {
                    let checked = is_checked(hwnd, ID_CHK_AUTOSTART);
                    let preview = with_app_state(|state| state.preview_mode).unwrap_or(false);
                    if preview {
                        with_app_state(|state| {
                            state.config.start_with_windows = checked;
                        });
                    } else if let Err(err) = autostart::set_autostart(checked) {
                        set_ctrl_text(hwnd, ID_LBL_STATUS, &format!("Lỗi Auto-start: {err}"));
                        set_checked(hwnd, ID_CHK_AUTOSTART, !checked);
                    } else {
                        with_app_state(|state| {
                            state.config.start_with_windows = checked;
                            state.save_config();
                        });
                    }
                }
                ID_CHK_AUTO_UPDATE => {
                    let checked = is_checked(hwnd, ID_CHK_AUTO_UPDATE);
                    with_app_state(|state| {
                        state.config.auto_check_updates = checked;
                        state.save_config();
                    });
                }
                ID_BTN_MACRO_ADD => {
                    let key = get_ctrl_text(hwnd, ID_EDT_MACRO_KEY).trim().to_string();
                    let val = get_ctrl_text(hwnd, ID_EDT_MACRO_VAL).trim().to_string();
                    if key.is_empty() || val.is_empty() {
                        set_ctrl_text(
                            hwnd,
                            ID_LBL_STATUS,
                            "Vui lòng nhập đủ Từ tắt và Nội dung.",
                        );
                    } else {
                        with_app_state(|state| {
                            if let Some(existing) = state
                                .config
                                .macros
                                .iter_mut()
                                .find(|m| m.key.eq_ignore_ascii_case(&key))
                            {
                                existing.value = val;
                            } else {
                                state.config.macros.push(MacroEntry { key, value: val });
                            }
                            state.save_config();
                        });
                        set_ctrl_text(hwnd, ID_EDT_MACRO_KEY, "");
                        set_ctrl_text(hwnd, ID_EDT_MACRO_VAL, "");
                        set_ctrl_text(hwnd, ID_LBL_STATUS, "Đã lưu từ gõ tắt.");
                        sync_controls_from_state(hwnd);
                    }
                }
                ID_BTN_MACRO_DEL => {
                    let sel =
                        SendMessageW(GetDlgItem(hwnd, ID_LST_MACROS), LB_GETCURSEL, 0, 0) as isize;
                    if sel >= 0 {
                        with_app_state(|state| {
                            let idx = sel as usize;
                            if idx < state.config.macros.len() {
                                state.config.macros.remove(idx);
                                state.save_config();
                            }
                        });
                        set_ctrl_text(hwnd, ID_LBL_STATUS, "Đã xóa từ gõ tắt.");
                        sync_controls_from_state(hwnd);
                    }
                }
                ID_BTN_CLIP_STRIP => {
                    run_clipboard_convert(hwnd, "Bỏ dấu", converter::remove_diacritics)
                }
                ID_BTN_CLIP_UPPER => {
                    run_clipboard_convert(hwnd, "CHỮ HOA", converter::to_uppercase_vn)
                }
                ID_BTN_CLIP_LOWER => {
                    run_clipboard_convert(hwnd, "chữ thường", converter::to_lowercase_vn)
                }
                ID_BTN_CLIP_TCVN3 => {
                    run_clipboard_convert(hwnd, "TCVN3→Uni", converter::tcvn3_to_unicode)
                }
                ID_BTN_CLIP_VNI => {
                    run_clipboard_convert(hwnd, "VNI→Uni", converter::vni_windows_to_unicode)
                }
                ID_BTN_CHECK_UPDATE => {
                    trigger_manual_update_check(hwnd);
                }
                ID_BTN_HIDE => {
                    close_or_hide(hwnd);
                }
                ID_BTN_EXIT => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            close_or_hide(hwnd);
            0
        }
        WM_DESTROY => {
            let preview = with_app_state(|state| state.preview_mode).unwrap_or(false);
            if !preview {
                tray::remove_tray_icon(hwnd);
            }
            with_app_state(|state| {
                for h in [
                    state.ui_font as *mut core::ffi::c_void,
                    state.font_bold as *mut core::ffi::c_void,
                    state.font_title as *mut core::ffi::c_void,
                    state.font_section as *mut core::ffi::c_void,
                    state.font_small as *mut core::ffi::c_void,
                    state.brush_canvas as *mut core::ffi::c_void,
                    state.brush_card as *mut core::ffi::c_void,
                    state.pen_border as *mut core::ffi::c_void,
                ] {
                    if !h.is_null() {
                        DeleteObject(h);
                    }
                }
                state.ui_font = ptr::null_mut();
                state.font_bold = ptr::null_mut();
                state.font_title = ptr::null_mut();
                state.font_section = ptr::null_mut();
                state.font_small = ptr::null_mut();
                state.brush_canvas = ptr::null_mut();
                state.brush_card = ptr::null_mut();
                state.pen_border = ptr::null_mut();
            });
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
