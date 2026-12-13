pub mod autostart;
pub mod clipboard;
pub mod gui;
pub mod hook;
pub mod icon;
pub mod tray;

use std::cell::{Cell, RefCell};
use std::ptr;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND};
use windows_sys::Win32::Graphics::Gdi::{HBRUSH, HFONT, HPEN};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DispatchMessageW, FindWindowW, GetMessageW, PostMessageW, TranslateMessage,
    HICON, MSG, WM_APP,
};

use crate::config::AppConfig;
use crate::engine::{EngineConfig, VietnameseEngine};
use crate::win32::gui::WINDOW_CLASS_NAME;
use crate::win32::hook::HookHandles;
use crate::win32::icon::{create_gradient_tray_icon, to_wide};

pub const WM_APP_SYNC_UI: u32 = WM_APP + 10;
pub const WM_APP_SHOW_WINDOW: u32 = WM_APP + 11;
pub const WM_APP_UPDATE_RESULT: u32 = WM_APP + 12;
pub const WM_APP_DOWNLOAD_RESULT: u32 = WM_APP + 13;

pub struct AppState {
    pub hwnd: HWND,
    pub config: AppConfig,
    pub engine: VietnameseEngine,
    pub ctrl_shift_armed: bool,
    pub skip_next_lbuttonup: bool,
    pub preview_mode: bool,
    pub update_checking: bool,
    pub icon_vi: HICON,
    pub icon_en: HICON,
    pub ui_font: HFONT,
    pub font_bold: HFONT,
    pub font_title: HFONT,
    pub font_section: HFONT,
    pub font_small: HFONT,
    pub brush_canvas: HBRUSH,
    pub brush_card: HBRUSH,
    pub pen_border: HPEN,
}

impl AppState {
    pub fn active_icon(&self) -> HICON {
        if self.config.enabled {
            self.icon_vi
        } else {
            self.icon_en
        }
    }

    pub fn save_config(&self) {
        if !self.preview_mode {
            let _ = self.config.save();
        }
    }

    pub fn sync_engine_config(&mut self) {
        self.engine.update_config(EngineConfig {
            input_method: self.config.input_method,
            tone_style: self.config.tone_style,
            spell_check: self.config.spell_check,
            auto_restore_english: self.config.auto_restore_english,
            smart_english: self.config.smart_english,
        });
        self.engine.reset();
    }
}

thread_local! {
    static APP_STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
    static IN_HOOK_GUARD: Cell<bool> = const { Cell::new(false) };
}

pub fn with_app_state<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    if IN_HOOK_GUARD.with(|g| g.get()) {
        return None;
    }
    IN_HOOK_GUARD.with(|g| g.set(true));
    let res = APP_STATE.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            guard.as_mut().map(f)
        } else {
            None
        }
    });
    IN_HOOK_GUARD.with(|g| g.set(false));
    res
}

pub fn run_app(start_minimized: bool, preview_mode: bool) -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let hmutex = if !preview_mode {
            let mutex_name = to_wide("Local\\UniKeyRsSingleInstanceMutex");
            let m = CreateMutexW(ptr::null(), 1, mutex_name.as_ptr());
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let cls = to_wide(WINDOW_CLASS_NAME);
                let existing = FindWindowW(cls.as_ptr(), ptr::null());
                if !existing.is_null() {
                    PostMessageW(existing, WM_APP_SHOW_WINDOW, 0, 0);
                }
                if !m.is_null() {
                    CloseHandle(m);
                }
                return Ok(());
            }
            m
        } else {
            ptr::null_mut()
        };

        let mut config = AppConfig::load();
        if !preview_mode {
            config.start_with_windows = autostart::is_autostart_enabled();
        }
        let auto_check_on_start = config.auto_check_updates && !preview_mode;

        let icon_vi = create_gradient_tray_icon(true);
        let icon_en = create_gradient_tray_icon(false);

        let engine = VietnameseEngine::new(EngineConfig {
            input_method: config.input_method,
            tone_style: config.tone_style,
            spell_check: config.spell_check,
            auto_restore_english: config.auto_restore_english,
            smart_english: config.smart_english,
        });

        APP_STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                hwnd: ptr::null_mut(),
                config,
                engine,
                ctrl_shift_armed: false,
                skip_next_lbuttonup: false,
                preview_mode,
                update_checking: false,
                icon_vi,
                icon_en,
                ui_font: ptr::null_mut(),
                font_bold: ptr::null_mut(),
                font_title: ptr::null_mut(),
                font_section: ptr::null_mut(),
                font_small: ptr::null_mut(),
                brush_canvas: ptr::null_mut(),
                brush_card: ptr::null_mut(),
                pen_border: ptr::null_mut(),
            });
        });

        let hinstance = GetModuleHandleW(ptr::null());
        let hwnd = gui::register_and_create_window(hinstance, icon_vi)?;

        APP_STATE.with(|cell| {
            if let Some(state) = cell.borrow_mut().as_mut() {
                state.hwnd = hwnd;
                if !preview_mode {
                    tray::add_tray_icon(hwnd, state.active_icon(), &state.config);
                }
            }
        });

        gui::sync_controls_from_state(hwnd);
        if preview_mode || !start_minimized {
            gui::show_main_window(hwnd);
        }

        let hooks = if !preview_mode {
            Some(HookHandles::install()?)
        } else {
            None
        };

        if auto_check_on_start {
            with_app_state(|state| {
                state.update_checking = true;
            });
            crate::updater::check_for_updates_async(hwnd as isize, WM_APP_UPDATE_RESULT, true);
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if let Some(h) = hooks {
            h.uninstall();
        }

        APP_STATE.with(|cell| {
            if let Some(state) = cell.borrow_mut().take() {
                if !state.icon_vi.is_null() {
                    DestroyIcon(state.icon_vi);
                }
                if !state.icon_en.is_null() {
                    DestroyIcon(state.icon_en);
                }
            }
        });

        if !hmutex.is_null() {
            CloseHandle(hmutex);
        }

        Ok(())
    }
}
