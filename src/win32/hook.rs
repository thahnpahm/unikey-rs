use std::mem::size_of;
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DELETE, VK_DOWN,
    VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN,
    VK_RIGHT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    EVENT_SYSTEM_FOREGROUND, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WINEVENT_OUTOFCONTEXT, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::config::ToggleShortcut;
use crate::engine::EngineAction;
use crate::win32::{with_app_state, WM_APP_SYNC_UI};

pub const UNIKEY_RS_EXTRA_INFO: usize = 0x554E_494B;

pub struct HookHandles {
    pub kbd_hook: HHOOK,
    pub mouse_hook: HHOOK,
    pub win_event_hook: HWINEVENTHOOK,
}

impl HookHandles {
    pub fn install() -> Result<Self, String> {
        unsafe {
            let kbd_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), ptr::null_mut(), 0);
            if kbd_hook.is_null() {
                return Err("Failed to install WH_KEYBOARD_LL hook".to_string());
            }

            let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), ptr::null_mut(), 0);
            if mouse_hook.is_null() {
                UnhookWindowsHookEx(kbd_hook);
                return Err("Failed to install WH_MOUSE_LL hook".to_string());
            }

            let win_event_hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                ptr::null_mut(),
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );

            Ok(Self {
                kbd_hook,
                mouse_hook,
                win_event_hook,
            })
        }
    }

    pub fn uninstall(self) {
        unsafe {
            if !self.win_event_hook.is_null() {
                UnhookWinEvent(self.win_event_hook);
            }
            if !self.mouse_hook.is_null() {
                UnhookWindowsHookEx(self.mouse_hook);
            }
            if !self.kbd_hook.is_null() {
                UnhookWindowsHookEx(self.kbd_hook);
            }
        }
    }
}

fn is_key_down(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

fn is_caps_lock_on() -> bool {
    unsafe { (GetKeyState(VK_CAPITAL as i32) & 1) != 0 }
}

fn is_modifier_vk(vk: u32) -> bool {
    let v = vk as u16;
    matches!(v, VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_RWIN)
        || matches!(vk, 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5)
}

fn is_ctrl_or_shift_vk(vk: u32) -> bool {
    let v = vk as u16;
    matches!(v, VK_CONTROL | VK_SHIFT) || matches!(vk, 0xA0 | 0xA1 | 0xA2 | 0xA3)
}

fn map_vk_to_char(vk: u32, shift: bool, caps: bool) -> Option<char> {
    if (0x41..=0x5A).contains(&vk) {
        let base = (vk as u8) as char;
        let upper = shift ^ caps;
        return Some(if upper {
            base.to_ascii_uppercase()
        } else {
            base.to_ascii_lowercase()
        });
    }
    if (0x30..=0x39).contains(&vk) && !shift {
        return Some((vk as u8) as char);
    }
    None
}

fn is_navigation_vk(vk: u32) -> bool {
    let v = vk as u16;
    matches!(
        v,
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_DELETE | VK_ESCAPE
    )
}

fn word_boundary_char(vk: u32, shift: bool) -> Option<Option<char>> {
    let v = vk as u16;
    if v == VK_SPACE {
        return Some(Some(' '));
    }
    if matches!(v, VK_RETURN | VK_TAB) {
        return Some(None);
    }
    match vk {
        0xBC => Some(Some(if shift { '<' } else { ',' })), // VK_OEM_COMMA
        0xBE => Some(Some(if shift { '>' } else { '.' })), // VK_OEM_PERIOD
        0xBA => Some(Some(if shift { ':' } else { ';' })), // VK_OEM_1
        0xBF => Some(Some(if shift { '?' } else { '/' })), // VK_OEM_2
        0xBD => Some(Some(if shift { '_' } else { '-' })), // VK_OEM_MINUS
        0xBB => Some(Some(if shift { '+' } else { '=' })), // VK_OEM_PLUS
        0xDB => Some(Some(if shift { '{' } else { '[' })), // VK_OEM_4
        0xDC => Some(Some(if shift { '|' } else { '\\' })), // VK_OEM_5
        0xDD => Some(Some(if shift { '}' } else { ']' })), // VK_OEM_6
        0xDE => Some(Some(if shift { '"' } else { '\'' })), // VK_OEM_7
        _ => None,
    }
}

pub fn send_replacement(backspaces: usize, text: &str) {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(backspaces * 2 + text.len() * 2);

    for _ in 0..backspaces {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_BACK,
                    wScan: 0,
                    dwFlags: 0,
                    time: 0,
                    dwExtraInfo: UNIKEY_RS_EXTRA_INFO,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_BACK,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: UNIKEY_RS_EXTRA_INFO,
                },
            },
        });
    }

    for unit in text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: UNIKEY_RS_EXTRA_INFO,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: UNIKEY_RS_EXTRA_INFO,
                },
            },
        });
    }

    if !inputs.is_empty() {
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<INPUT>() as i32,
            );
        }
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(ptr::null_mut(), code, wparam, lparam);
    }

    let kb = &*(lparam as *const KBDLLHOOKSTRUCT);

    // Ignore our own synthetic input or any injected keystrokes
    if kb.dwExtraInfo == UNIKEY_RS_EXTRA_INFO || (kb.flags & LLKHF_INJECTED) != 0 {
        return CallNextHookEx(ptr::null_mut(), code, wparam, lparam);
    }

    let msg = wparam as u32;
    let is_keydown = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let is_keyup = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    let vk = kb.vkCode;

    let ctrl_down = is_key_down(VK_CONTROL) || matches!(vk, 0xA2 | 0xA3) && is_keydown;
    let shift_down = is_key_down(VK_SHIFT) || matches!(vk, 0xA0 | 0xA1) && is_keydown;
    let alt_down = is_key_down(VK_MENU) || matches!(vk, 0xA4 | 0xA5) && is_keydown;
    let win_down = is_key_down(VK_LWIN) || is_key_down(VK_RWIN);

    enum HookOutcome {
        Pass,
        Replace(usize, String, bool), // backspaces, text, swallow_original
        Toggle(HWND, bool),           // hwnd, swallow_original
    }

    let outcome = with_app_state(|state| {
        // 1. Handle toggle shortcut detection
        match state.config.toggle_shortcut {
            ToggleShortcut::CtrlShift => {
                if is_keydown {
                    if is_ctrl_or_shift_vk(vk) {
                        if ctrl_down && shift_down && !alt_down && !win_down {
                            state.ctrl_shift_armed = true;
                        }
                    } else {
                        state.ctrl_shift_armed = false;
                    }
                } else if is_keyup && is_ctrl_or_shift_vk(vk) && state.ctrl_shift_armed {
                    state.ctrl_shift_armed = false;
                    state.config.enabled = !state.config.enabled;
                    state.engine.reset();
                    return HookOutcome::Toggle(state.hwnd, false);
                }
            }
            ToggleShortcut::AltZ => {
                state.ctrl_shift_armed = false;
                if is_keydown && vk == 0x5A && alt_down && !ctrl_down && !win_down && !shift_down {
                    state.config.enabled = !state.config.enabled;
                    state.engine.reset();
                    return HookOutcome::Toggle(state.hwnd, true);
                }
            }
        }

        if !is_keydown {
            return HookOutcome::Pass;
        }

        if !state.config.enabled {
            return HookOutcome::Pass;
        }

        // Pure modifier key pressed
        if is_modifier_vk(vk) {
            return HookOutcome::Pass;
        }

        // Ctrl/Alt/Win shortcut combos reset word buffer and pass through
        if ctrl_down || alt_down || win_down {
            state.engine.reset();
            return HookOutcome::Pass;
        }

        // Backspace updates engine buffer
        if vk == VK_BACK as u32 {
            state.engine.feed_backspace();
            return HookOutcome::Pass;
        }

        // Navigation keys reset buffer
        if is_navigation_vk(vk) {
            state.engine.reset();
            return HookOutcome::Pass;
        }

        // Word boundary & macro expansion
        if let Some(boundary_opt) = word_boundary_char(vk, shift_down) {
            if let Some(EngineAction::Replace { backspaces, text }) = state.engine.feed_word_boundary(
                boundary_opt,
                &state.config.macros,
                state.config.macro_enabled,
            ) {
                let swallow = boundary_opt.is_some();
                return HookOutcome::Replace(backspaces, text, swallow);
            }
            return HookOutcome::Pass;
        }

        // Regular alphanumeric key
        if let Some(ch) = map_vk_to_char(vk, shift_down, is_caps_lock_on()) {
            match state.engine.feed_char(ch) {
                EngineAction::PassThrough => return HookOutcome::Pass,
                EngineAction::Replace { backspaces, text } => {
                    return HookOutcome::Replace(backspaces, text, true);
                }
            }
        }

        // Any other non-alphanumeric symbol resets word buffer
        state.engine.reset();
        HookOutcome::Pass
    });

    match outcome {
        Some(HookOutcome::Toggle(hwnd, swallow)) => {
            if !hwnd.is_null() {
                PostMessageW(hwnd, WM_APP_SYNC_UI, 0, 0);
            }
            if swallow {
                1
            } else {
                CallNextHookEx(ptr::null_mut(), code, wparam, lparam)
            }
        }
        Some(HookOutcome::Replace(backspaces, text, swallow)) => {
            send_replacement(backspaces, &text);
            if swallow {
                1
            } else {
                CallNextHookEx(ptr::null_mut(), code, wparam, lparam)
            }
        }
        _ => CallNextHookEx(ptr::null_mut(), code, wparam, lparam),
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam as u32;
        if matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
            with_app_state(|state| {
                state.engine.reset();
            });
        }
    }
    CallNextHookEx(ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    with_app_state(|state| {
        state.engine.reset();
    });
}
