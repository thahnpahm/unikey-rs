pub mod autostart;
pub mod clipboard;
pub mod gui;
pub mod hook;
pub mod icon;
pub mod tray;

use std::cell::{Cell, RefCell};
use std::ptr;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND};
use windows_sys::Win32::Graphics::Gdi::HFONT;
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
use crate::win32::icon::{create_badge_icon, to_wide};

pub const WM_APP_SYNC_UI: u32 = WM_APP + 10;
pub const WM_APP_SHOW_WINDOW: u32 = WM_APP + 11;

pub struct AppState {
    pub hwnd: HWND,
    pub config: AppConfig,
    pub engine: VietnameseEngine,
    pub ctrl_shift_armed: bool,
    pub skip_next_lbuttonup: bool,
    pub icon_vi: HICON,
    pub icon_en: HICON,
    pub ui_font: HFONT,
}

impl AppState {
    pub fn active_icon(&self) -> HICON {
        if self.config.enabled {
            self.icon_vi
        } else {
            self.icon_en
        }
    }

    pub fn sync_engine_config(&mut self) {
        self.engine.update_config(EngineConfig {
            input_method: self.config.input_method,
            tone_style: self.config.tone_style,
            spell_check: self.config.spell_check,
            auto_restore_english: self.config.auto_restore_english,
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

pub fn run_app(start_minimized: bool) -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let mutex_name = to_wide("Local\\UniKeyRsSingleInstanceMutex");
        let hmutex = CreateMutexW(ptr::null(), 1, mutex_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let cls = to_wide(WINDOW_CLASS_NAME);
            let existing = FindWindowW(cls.as_ptr(), ptr::null());
            if !existing.is_null() {
                PostMessageW(existing, WM_APP_SHOW_WINDOW, 0, 0);
            }
            if !hmutex.is_null() {
                CloseHandle(hmutex);
            }
            return Ok(());
        }

        let mut config = AppConfig::load();
        config.start_with_windows = autostart::is_autostart_enabled();

        let icon_vi = create_badge_icon('V', 0xD92D20);
        let icon_en = create_badge_icon('E', 0x2563EB);

        let engine = VietnameseEngine::new(EngineConfig {
            input_method: config.input_method,
            tone_style: config.tone_style,
            spell_check: config.spell_check,
            auto_restore_english: config.auto_restore_english,
        });

        APP_STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                hwnd: ptr::null_mut(),
                config,
                engine,
                ctrl_shift_armed: false,
                skip_next_lbuttonup: false,
                icon_vi,
                icon_en,
                ui_font: ptr::null_mut(),
            });
        });

        let hinstance = GetModuleHandleW(ptr::null());
        let hwnd = gui::register_and_create_window(hinstance, icon_vi)?;

        APP_STATE.with(|cell| {
            if let Some(state) = cell.borrow_mut().as_mut() {
                state.hwnd = hwnd;
                tray::add_tray_icon(hwnd, state.active_icon(), &state.config);
            }
        });

        gui::sync_controls_from_state(hwnd);
        if !start_minimized {
            gui::show_main_window(hwnd);
        }

        let hooks = HookHandles::install()?;

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        hooks.uninstall();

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
