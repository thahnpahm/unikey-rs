#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    {
        let start_minimized = std::env::args().any(|a| a == "--minimized");
        let preview_mode = std::env::args().any(|a| a == "--preview");
        if let Err(err) = unikey_rs::win32::run_app(start_minimized, preview_mode) {
            eprintln!("UniKey-RS error: {err}");
            std::process::exit(1);
        }
    }
}
