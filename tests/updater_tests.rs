use unikey_rs::config::AppConfig;
use unikey_rs::updater::{
    is_newer_version, parse_release_json, parse_version, take_pending_update_result,
    CURRENT_VERSION, GITHUB_OWNER, GITHUB_REPO,
};

#[test]
fn constants_match_package_and_repo() {
    assert_eq!(CURRENT_VERSION, "1.1.0");
    assert_eq!(GITHUB_OWNER, "thahnpahm");
    assert_eq!(GITHUB_REPO, "unikey-rs");
    assert_eq!(take_pending_update_result(), None);
}

#[test]
fn parse_version_valid_and_v_prefix() {
    assert_eq!(parse_version("1.0.0"), Some((1, 0, 0)));
    assert_eq!(parse_version("v1.1.0"), Some((1, 1, 0)));
    assert_eq!(parse_version("V2.10.34"), Some((2, 10, 34)));
    assert_eq!(parse_version("  v1.2.3  "), Some((1, 2, 3)));
    assert_eq!(parse_version("v1.2.3-rc.1"), Some((1, 2, 3)));
    assert_eq!(parse_version("1.2.3+build42"), Some((1, 2, 3)));
}

#[test]
fn parse_version_invalid_inputs() {
    assert_eq!(parse_version(""), None);
    assert_eq!(parse_version("v"), None);
    assert_eq!(parse_version("1.2"), None);
    assert_eq!(parse_version("1.2.3.4"), None);
    assert_eq!(parse_version("vv1.2.3"), None);
    assert_eq!(parse_version("1.a.3"), None);
    assert_eq!(parse_version("not-a-version"), None);
}

#[test]
fn is_newer_version_comparisons() {
    assert!(is_newer_version("1.0.0", "1.0.1"));
    assert!(is_newer_version("1.0.9", "1.1.0"));
    assert!(is_newer_version("1.9.9", "2.0.0"));
    assert!(is_newer_version("1.1.0", "v1.2.0"));
    assert!(is_newer_version("v1.1.0", "V1.1.1"));

    assert!(!is_newer_version("1.1.0", "1.1.0"));
    assert!(!is_newer_version("1.1.0", "v1.1.0"));
    assert!(!is_newer_version("1.1.0", "1.0.9"));
    assert!(!is_newer_version("2.0.0", "1.9.9"));
    assert!(!is_newer_version("1.1.0", "invalid"));
    assert!(!is_newer_version("invalid", "1.2.0"));
}

#[test]
fn parse_release_json_valid_with_assets_and_v_prefix() {
    let json = r####"{
        "tag_name": "v1.2.0",
        "html_url": "https://github.com/thahnpahm/unikey-rs/releases/tag/v1.2.0",
        "body": "### What's New\n- Faster engine\n- Auto-updater",
        "assets": [
            {
                "name": "UniKey-RS-Portable-x64.zip",
                "browser_download_url": "https://github.com/thahnpahm/unikey-rs/releases/download/v1.2.0/UniKey-RS-Portable-x64.zip"
            },
            {
                "name": "UniKey-RS-Setup-x64.exe",
                "browser_download_url": "https://github.com/thahnpahm/unikey-rs/releases/download/v1.2.0/UniKey-RS-Setup-x64.exe"
            }
        ]
    }"####;

    let info = parse_release_json(json).expect("valid release JSON should parse");
    assert_eq!(info.version, "1.2.0");
    assert_eq!(info.tag, "v1.2.0");
    assert_eq!(info.notes, "### What's New\n- Faster engine\n- Auto-updater");
    assert_eq!(
        info.setup_url.as_deref(),
        Some("https://github.com/thahnpahm/unikey-rs/releases/download/v1.2.0/UniKey-RS-Setup-x64.exe")
    );
    assert_eq!(
        info.portable_url.as_deref(),
        Some("https://github.com/thahnpahm/unikey-rs/releases/download/v1.2.0/UniKey-RS-Portable-x64.zip")
    );
    assert_eq!(
        info.html_url,
        "https://github.com/thahnpahm/unikey-rs/releases/tag/v1.2.0"
    );
}

#[test]
fn parse_release_json_missing_or_null_assets() {
    let json_missing_assets = r#"{
        "tag_name": "1.3.0",
        "html_url": "https://github.com/thahnpahm/unikey-rs/releases/tag/1.3.0",
        "body": null
    }"#;
    let info = parse_release_json(json_missing_assets).expect("missing assets should still parse");
    assert_eq!(info.version, "1.3.0");
    assert_eq!(info.tag, "1.3.0");
    assert_eq!(info.notes, "");
    assert_eq!(info.setup_url, None);
    assert_eq!(info.portable_url, None);

    let json_empty_assets = r#"{
        "tag_name": "v1.3.1",
        "assets": []
    }"#;
    let info2 = parse_release_json(json_empty_assets).expect("empty assets should still parse");
    assert_eq!(info2.version, "1.3.1");
    assert_eq!(info2.setup_url, None);
    assert_eq!(info2.portable_url, None);
    assert_eq!(
        info2.html_url,
        "https://github.com/thahnpahm/unikey-rs/releases/tag/v1.3.1"
    );
}

#[test]
fn parse_release_json_malformed_or_invalid_tag() {
    assert!(parse_release_json("{ not valid json").is_err());
    assert!(parse_release_json(r#"{"body": "no tag"}"#).is_err());
    assert!(parse_release_json(r#"{"tag_name": ""}"#).is_err());
    assert!(parse_release_json(r#"{"tag_name": "draft-release"}"#).is_err());
}

#[test]
fn app_config_backward_compatibility_auto_check_updates() {
    // Legacy v1.0.0 config JSON without `auto_check_updates`
    let legacy_json = r#"{
        "enabled": true,
        "input_method": "Telex",
        "tone_style": "Modern",
        "spell_check": true,
        "auto_restore_english": true,
        "toggle_shortcut": "CtrlShift",
        "macro_enabled": true,
        "macros": [],
        "start_with_windows": false
    }"#;

    let cfg: AppConfig = serde_json::from_str(legacy_json).expect("legacy config should deserialize");
    assert!(cfg.auto_check_updates);
    assert!(cfg.smart_english);
    assert!(AppConfig::default().auto_check_updates);
    assert!(AppConfig::default().smart_english);

    let explicit_false_json = r#"{
        "enabled": false,
        "auto_check_updates": false
    }"#;
    let cfg_false: AppConfig =
        serde_json::from_str(explicit_false_json).expect("partial config should deserialize");
    assert!(!cfg_false.enabled);
    assert!(!cfg_false.auto_check_updates);
    assert!(cfg_false.smart_english);

    let smart_off: AppConfig =
        serde_json::from_str(r#"{"smart_english": false}"#).expect("smart_english off");
    assert!(!smart_off.smart_english);
    assert!(smart_off.auto_check_updates);
}
