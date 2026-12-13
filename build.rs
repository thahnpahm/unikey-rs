use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let res_path = out_dir.join("app.res");
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    let status = if target_env == "msvc" {
        let rc = find_msvc_rc().expect("rc.exe not found for MSVC target");
        Command::new(rc)
            .args(["/nologo", "/DINCLUDE_MANIFEST", "/fo"])
            .arg(&res_path)
            .arg("app.rc")
            .current_dir("assets")
            .status()
            .expect("failed to execute rc.exe")
    } else {
        Command::new("windres")
            .args(["app.rc", "-O", "coff", "-o"])
            .arg(&res_path)
            .current_dir("assets")
            .status()
            .expect("failed to execute windres")
    };

    assert!(status.success(), "resource compilation failed: {status}");
    println!(
        "cargo:rustc-link-arg-bin=unikey-rs={}",
        res_path.display()
    );
}

fn find_msvc_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }

    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest);
        }
    }

    None
}
