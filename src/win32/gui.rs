use std::mem::size_of;
use std::ptr;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetSysColorBrush, SetBkMode, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE,
    DEFAULT_CHARSET, DEFAULT_PITCH, FF_SWISS, FW_NORMAL, HFONT, OUT_DEFAULT_PRECIS,
    CLEARTYPE_QUALITY, TRANSPARENT,
};
use windows_sys::Win32::UI::Controls::BST_CHECKED;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgItem,
    GetWindowTextLengthW, GetWindowTextW, LoadCursorW, PostQuitMessage, RegisterClassExW,
    SendMessageW, SetForegroundWindow, SetWindowPos, SetWindowTextW, ShowWindow,
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_GROUPBOX, BS_PUSHBUTTON, CBN_SELCHANGE,
    CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CW_USEDEFAULT, ES_AUTOHSCROLL,
    HICON, IDC_ARROW, LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, SWP_NOMOVE,
    SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_CTLCOLORSTATIC, WM_DESTROY, WM_SETFONT, WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::config::{InputMethod, MacroEntry, ToggleShortcut, ToneStyle};
use crate::converter;
use crate::win32::autostart;
use crate::win32::clipboard;
use crate::win32::icon::to_wide;
use crate::win32::tray::{
    self, ID_TRAY_CLIP_REMOVE_MARKS, ID_TRAY_EXIT, ID_TRAY_METHOD_SIMPLE_TELEX,
    ID_TRAY_METHOD_TELEX, ID_TRAY_METHOD_VNI, ID_TRAY_OPEN_PANEL, ID_TRAY_TOGGLE_ENABLED,
    WM_TRAY_ICON,
};
use crate::win32::{with_app_state, WM_APP_SHOW_WINDOW, WM_APP_SYNC_UI};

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

const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;

fn scale(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

pub fn create_ui_font(dpi: u32) -> HFONT {
    let height = -scale(14, dpi);
    let face = to_wide("Segoe UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL as i32,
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

pub fn register_and_create_window(hinstance: HINSTANCE, icon: HICON) -> Result<HWND, String> {
    let class_name = to_wide(WINDOW_CLASS_NAME);
    let title = to_wide("UniKey-RS v1.0.0");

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
            hbrBackground: (COLOR_BTNFACE + 1) as *mut core::ffi::c_void,
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon,
        };

        if RegisterClassExW(&wc) == 0 {
            return Err("RegisterClassExW failed".to_string());
        }

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            486,
            550,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        );

        if hwnd.is_null() {
            return Err("CreateWindowExW failed".to_string());
        }

        let dpi = GetDpiForWindow(hwnd).max(96);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: scale(470, dpi),
            bottom: scale(514, dpi),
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

unsafe fn build_controls(hwnd: HWND, hinstance: HINSTANCE, font: HFONT, dpi: u32) {
    let btn_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32;
    let chk_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32;
    let grp_style = WS_CHILD | WS_VISIBLE | BS_GROUPBOX as u32;
    let lbl_style = WS_CHILD | WS_VISIBLE;
    let cmb_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST as u32;
    let edt_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32;
    let lst_style =
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WS_VSCROLL | LBS_NOTIFY as u32;

    create_ctrl(
        hwnd, hinstance, font, "BUTTON", "", btn_style, 0, 16, 14, 438, 34, ID_BTN_TOGGLE, dpi,
    );

    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Cấu hình gõ tiếng Việt",
        grp_style,
        0,
        16,
        56,
        438,
        178,
        0,
        dpi,
    );

    create_ctrl(
        hwnd, hinstance, font, "STATIC", "Kiểu gõ:", lbl_style, 0, 28, 82, 98, 20, 0, dpi,
    );
    let cmb_method = create_ctrl(
        hwnd, hinstance, font, "COMBOBOX", "", cmb_style, 0, 130, 78, 160, 140, ID_CMB_METHOD, dpi,
    );
    for item in ["Telex", "VNI", "Simple Telex"] {
        let w = to_wide(item);
        SendMessageW(cmb_method, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }

    create_ctrl(
        hwnd, hinstance, font, "STATIC", "Phím chuyển:", lbl_style, 0, 28, 112, 98, 20, 0, dpi,
    );
    let cmb_shortcut = create_ctrl(
        hwnd, hinstance, font, "COMBOBOX", "", cmb_style, 0, 130, 108, 160, 120, ID_CMB_SHORTCUT,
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
        28,
        142,
        412,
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
        28,
        166,
        412,
        22,
        ID_CHK_SPELL,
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
        28,
        192,
        205,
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
        242,
        192,
        202,
        22,
        ID_CHK_AUTOSTART,
        dpi,
    );

    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Bảng gõ tắt nhanh",
        grp_style,
        0,
        16,
        242,
        438,
        146,
        0,
        dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "LISTBOX", "", lst_style, 0, 28, 264, 240, 114, ID_LST_MACROS, dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "STATIC", "Từ tắt:", lbl_style, 0, 278, 264, 164, 18, 0, dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "EDIT", "", edt_style, 0, 278, 282, 164, 22, ID_EDT_MACRO_KEY, dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "STATIC", "Nội dung:", lbl_style, 0, 278, 310, 164, 18, 0, dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "EDIT", "", edt_style, 0, 278, 328, 164, 22, ID_EDT_MACRO_VAL, dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "BUTTON", "Thêm", btn_style, 0, 278, 356, 79, 24, ID_BTN_MACRO_ADD,
        dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "BUTTON", "Xóa", btn_style, 0, 363, 356, 79, 24, ID_BTN_MACRO_DEL,
        dpi,
    );

    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Công cụ chuyển mã Clipboard",
        grp_style,
        0,
        16,
        394,
        438,
        74,
        0,
        dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "BUTTON", "Bỏ dấu", btn_style, 0, 28, 416, 76, 26, ID_BTN_CLIP_STRIP,
        dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "BUTTON", "CHỮ HOA", btn_style, 0, 108, 416, 78, 26,
        ID_BTN_CLIP_UPPER, dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "BUTTON", "chữ thường", btn_style, 0, 190, 416, 86, 26,
        ID_BTN_CLIP_LOWER, dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "BUTTON", "TCVN3→Uni", btn_style, 0, 280, 416, 86, 26,
        ID_BTN_CLIP_TCVN3, dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "BUTTON", "VNI→Uni", btn_style, 0, 370, 416, 72, 26, ID_BTN_CLIP_VNI,
        dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "STATIC", "", lbl_style, 0, 28, 446, 414, 18, ID_LBL_STATUS, dpi,
    );

    create_ctrl(
        hwnd,
        hinstance,
        font,
        "BUTTON",
        "Đóng (Ẩn xuống khay)",
        btn_style,
        0,
        198,
        476,
        152,
        28,
        ID_BTN_HIDE,
        dpi,
    );
    create_ctrl(
        hwnd, hinstance, font, "BUTTON", "Kết thúc", btn_style, 0, 358, 476, 96, 28, ID_BTN_EXIT,
        dpi,
    );
}

pub fn sync_controls_from_state(hwnd: HWND) {
    with_app_state(|state| unsafe {
        let toggle_txt = if state.config.enabled {
            "Chế độ hiện tại: TIẾNG VIỆT (V) — Nhấn để chuyển sang Anh"
        } else {
            "Chế độ hiện tại: TIẾNG ANH (E) — Nhấn để chuyển sang Việt"
        };
        set_ctrl_text(hwnd, ID_BTN_TOGGLE, toggle_txt);

        let cmb_method = GetDlgItem(hwnd, ID_CMB_METHOD);
        SendMessageW(
            cmb_method,
            CB_SETCURSEL,
            state.config.input_method.as_index() as WPARAM,
            0,
        );

        let cmb_shortcut = GetDlgItem(hwnd, ID_CMB_SHORTCUT);
        SendMessageW(
            cmb_shortcut,
            CB_SETCURSEL,
            state.config.toggle_shortcut.as_index() as WPARAM,
            0,
        );

        set_checked(
            hwnd,
            ID_CHK_MODERN_TONE,
            state.config.tone_style == ToneStyle::Modern,
        );
        set_checked(hwnd, ID_CHK_SPELL, state.config.spell_check);
        set_checked(hwnd, ID_CHK_MACRO, state.config.macro_enabled);
        set_checked(hwnd, ID_CHK_AUTOSTART, state.config.start_with_windows);

        let lst = GetDlgItem(hwnd, ID_LST_MACROS);
        SendMessageW(lst, LB_RESETCONTENT, 0, 0);
        for m in &state.config.macros {
            let line = to_wide(&format!("{}  →  {}", m.key, m.value));
            SendMessageW(lst, LB_ADDSTRING, 0, line.as_ptr() as LPARAM);
        }

        let active_icon = state.active_icon();
        tray::update_tray_icon(hwnd, active_icon, &state.config);
    });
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
            with_app_state(|state| {
                state.ui_font = font;
            });
            build_controls(hwnd, cs.hInstance, font, dpi);
            0
        }
        WM_CTLCOLORSTATIC => {
            let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
            SetBkMode(hdc, TRANSPARENT as i32);
            GetSysColorBrush(COLOR_BTNFACE as i32) as LRESULT
        }
        WM_APP_SYNC_UI => {
            with_app_state(|state| {
                let _ = state.config.save();
            });
            sync_controls_from_state(hwnd);
            0
        }
        WM_APP_SHOW_WINDOW => {
            show_main_window(hwnd);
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
                            let _ = state.config.save();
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
                        let _ = state.config.save();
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
                        let _ = state.config.save();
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
                        let _ = state.config.save();
                    });
                    sync_controls_from_state(hwnd);
                    return 0;
                }
                ID_TRAY_METHOD_VNI => {
                    with_app_state(|state| {
                        state.config.input_method = InputMethod::Vni;
                        state.sync_engine_config();
                        let _ = state.config.save();
                    });
                    sync_controls_from_state(hwnd);
                    return 0;
                }
                ID_TRAY_METHOD_SIMPLE_TELEX => {
                    with_app_state(|state| {
                        state.config.input_method = InputMethod::SimpleTelex;
                        state.sync_engine_config();
                        let _ = state.config.save();
                    });
                    sync_controls_from_state(hwnd);
                    return 0;
                }
                ID_TRAY_CLIP_REMOVE_MARKS => {
                    run_clipboard_convert(hwnd, "Bỏ dấu", converter::remove_diacritics);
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
                        let _ = state.config.save();
                    });
                    sync_controls_from_state(hwnd);
                }
                ID_CMB_METHOD if notif == CBN_SELCHANGE => {
                    let sel = SendMessageW(GetDlgItem(hwnd, ID_CMB_METHOD), CB_GETCURSEL, 0, 0) as i32;
                    with_app_state(|state| {
                        state.config.input_method = InputMethod::from_index(sel);
                        state.sync_engine_config();
                        let _ = state.config.save();
                    });
                    sync_controls_from_state(hwnd);
                }
                ID_CMB_SHORTCUT if notif == CBN_SELCHANGE => {
                    let sel =
                        SendMessageW(GetDlgItem(hwnd, ID_CMB_SHORTCUT), CB_GETCURSEL, 0, 0) as i32;
                    with_app_state(|state| {
                        state.config.toggle_shortcut = ToggleShortcut::from_index(sel);
                        let _ = state.config.save();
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
                        let _ = state.config.save();
                    });
                }
                ID_CHK_SPELL => {
                    let checked = is_checked(hwnd, ID_CHK_SPELL);
                    with_app_state(|state| {
                        state.config.spell_check = checked;
                        state.config.auto_restore_english = checked;
                        state.sync_engine_config();
                        let _ = state.config.save();
                    });
                }
                ID_CHK_MACRO => {
                    let checked = is_checked(hwnd, ID_CHK_MACRO);
                    with_app_state(|state| {
                        state.config.macro_enabled = checked;
                        let _ = state.config.save();
                    });
                }
                ID_CHK_AUTOSTART => {
                    let checked = is_checked(hwnd, ID_CHK_AUTOSTART);
                    if let Err(err) = autostart::set_autostart(checked) {
                        set_ctrl_text(hwnd, ID_LBL_STATUS, &format!("Lỗi Auto-start: {err}"));
                        set_checked(hwnd, ID_CHK_AUTOSTART, !checked);
                    } else {
                        with_app_state(|state| {
                            state.config.start_with_windows = checked;
                            let _ = state.config.save();
                        });
                    }
                }
                ID_BTN_MACRO_ADD => {
                    let key = get_ctrl_text(hwnd, ID_EDT_MACRO_KEY).trim().to_string();
                    let val = get_ctrl_text(hwnd, ID_EDT_MACRO_VAL).trim().to_string();
                    if key.is_empty() || val.is_empty() {
                        set_ctrl_text(hwnd, ID_LBL_STATUS, "Vui lòng nhập đủ Từ tắt và Nội dung.");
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
                            let _ = state.config.save();
                        });
                        set_ctrl_text(hwnd, ID_EDT_MACRO_KEY, "");
                        set_ctrl_text(hwnd, ID_EDT_MACRO_VAL, "");
                        set_ctrl_text(hwnd, ID_LBL_STATUS, "Đã lưu từ gõ tắt.");
                        sync_controls_from_state(hwnd);
                    }
                }
                ID_BTN_MACRO_DEL => {
                    let sel = SendMessageW(GetDlgItem(hwnd, ID_LST_MACROS), LB_GETCURSEL, 0, 0) as isize;
                    if sel >= 0 {
                        with_app_state(|state| {
                            let idx = sel as usize;
                            if idx < state.config.macros.len() {
                                state.config.macros.remove(idx);
                                let _ = state.config.save();
                            }
                        });
                        set_ctrl_text(hwnd, ID_LBL_STATUS, "Đã xóa từ gõ tắt.");
                        sync_controls_from_state(hwnd);
                    }
                }
                ID_BTN_CLIP_STRIP => run_clipboard_convert(hwnd, "Bỏ dấu", converter::remove_diacritics),
                ID_BTN_CLIP_UPPER => run_clipboard_convert(hwnd, "CHỮ HOA", converter::to_uppercase_vn),
                ID_BTN_CLIP_LOWER => run_clipboard_convert(hwnd, "chữ thường", converter::to_lowercase_vn),
                ID_BTN_CLIP_TCVN3 => run_clipboard_convert(hwnd, "TCVN3→Uni", converter::tcvn3_to_unicode),
                ID_BTN_CLIP_VNI => run_clipboard_convert(hwnd, "VNI→Uni", converter::vni_windows_to_unicode),
                ID_BTN_HIDE => {
                    ShowWindow(hwnd, SW_HIDE);
                }
                ID_BTN_EXIT => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_DESTROY => {
            tray::remove_tray_icon(hwnd);
            with_app_state(|state| {
                if !state.ui_font.is_null() {
                    DeleteObject(state.ui_font);
                    state.ui_font = ptr::null_mut();
                }
            });
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
