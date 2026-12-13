use unikey_rs::config::{AppConfig, InputMethod, MacroEntry, ToggleShortcut, ToneStyle};
use unikey_rs::converter;
use unikey_rs::engine::{EngineAction, EngineConfig, VietnameseEngine};
use unikey_rs::macro_engine::expand_macro;

fn simulate_typing(engine: &mut VietnameseEngine, keys: &str) -> String {
    let mut screen: Vec<char> = Vec::new();
    for ch in keys.chars() {
        if ch == '\x08' {
            screen.pop();
            engine.feed_backspace();
            continue;
        }
        match engine.feed_char(ch) {
            EngineAction::PassThrough => {
                screen.push(ch);
            }
            EngineAction::Replace { backspaces, text } => {
                let keep = screen.len().saturating_sub(backspaces);
                screen.truncate(keep);
                screen.extend(text.chars());
                assert_eq!(
                    screen.iter().collect::<String>(),
                    engine.current_word(),
                    "Screen state diverged from engine buffer while typing `{keys}`"
                );
            }
        }
    }
    screen.iter().collect()
}

fn type_telex(keys: &str, tone_style: ToneStyle) -> String {
    let mut engine = VietnameseEngine::new(EngineConfig {
        input_method: InputMethod::Telex,
        tone_style,
        spell_check: true,
        auto_restore_english: true,
        smart_english: true,
    });
    simulate_typing(&mut engine, keys)
}

fn type_simple_telex(keys: &str) -> String {
    let mut engine = VietnameseEngine::new(EngineConfig {
        input_method: InputMethod::SimpleTelex,
        tone_style: ToneStyle::Modern,
        spell_check: true,
        auto_restore_english: true,
        smart_english: true,
    });
    simulate_typing(&mut engine, keys)
}

fn type_vni(keys: &str, tone_style: ToneStyle) -> String {
    let mut engine = VietnameseEngine::new(EngineConfig {
        input_method: InputMethod::Vni,
        tone_style,
        spell_check: true,
        auto_restore_english: true,
        smart_english: true,
    });
    simulate_typing(&mut engine, keys)
}

#[test]
fn telex_common_words() {
    let cases = [
        ("vieetj", "việt"),
        ("tieengs", "tiếng"),
        ("duowcj", "dược"),
        ("dduowcj", "được"),
        ("nguowif", "người"),
        ("nguoifw", "người"),
        ("truowngf", "trường"),
        ("huowng", "hương"),
        ("huongw", "hương"),
        ("thuwowng", "thương"),
        ("quowf", "quờ"),
        ("quyeenf", "quyền"),
        ("giuowngf", "giường"),
        ("giaf", "già"),
        ("gif", "gì"),
        ("hoafn", "hoàn"),
        ("khor", "khỏ"),
        ("muaw", "mưa"),
        ("quawmf", "quằm"),
        ("hoawcj", "hoặc"),
        ("VIEETJ", "VIỆT"),
        ("Vieetj", "Việt"),
        ("DDaajp", "Đập"),
        ("w", "ư"),
        ("W", "Ư"),
    ];
    for (input, expected) in cases {
        assert_eq!(
            type_telex(input, ToneStyle::Modern),
            expected,
            "Telex failed for `{input}`"
        );
    }
}

#[test]
fn tone_style_modern_vs_classic() {
    assert_eq!(type_telex("hoaf", ToneStyle::Modern), "hoà");
    assert_eq!(type_telex("hoaf", ToneStyle::Classic), "hòa");
    assert_eq!(type_telex("thuys", ToneStyle::Modern), "thuý");
    assert_eq!(type_telex("thuys", ToneStyle::Classic), "thúy");
    assert_eq!(type_telex("khoer", ToneStyle::Modern), "khoẻ");
    assert_eq!(type_telex("khoer", ToneStyle::Classic), "khỏe");
}

#[test]
fn simple_telex_keeps_standalone_w() {
    assert_eq!(type_simple_telex("w"), "w");
    assert_eq!(type_simple_telex("window"), "window");
    assert_eq!(type_simple_telex("dduowcj"), "được");
}

#[test]
fn vni_common_words() {
    let cases = [
        ("vie65t", "việt"),
        ("tie61ng", "tiếng"),
        ("d9u7o75c", "được"),
        ("nguo7i2", "người"),
        ("hoa2", "hoà"),
        ("hoa2n", "hoàn"),
        ("2026", "2026"),
    ];
    for (input, expected) in cases {
        assert_eq!(
            type_vni(input, ToneStyle::Modern),
            expected,
            "VNI failed for `{input}`"
        );
    }
    assert_eq!(type_vni("hoa2", ToneStyle::Classic), "hòa");
}

#[test]
fn repeat_key_undo_behavior() {
    assert_eq!(type_telex("aaa", ToneStyle::Modern), "aa");
    assert_eq!(type_telex("eee", ToneStyle::Modern), "ee");
    assert_eq!(type_telex("ooo", ToneStyle::Modern), "oo");
    assert_eq!(type_telex("ddd", ToneStyle::Modern), "dd");
    assert_eq!(type_telex("ass", ToneStyle::Modern), "as");
    assert_eq!(type_telex("off", ToneStyle::Modern), "of");
    assert_eq!(type_telex("oww", ToneStyle::Modern), "ow");
    assert_eq!(type_telex("uww", ToneStyle::Modern), "uw");
    assert_eq!(type_telex("ww", ToneStyle::Modern), "w");
    assert_eq!(type_telex("www", ToneStyle::Modern), "ww");
    assert_eq!(type_vni("a66", ToneStyle::Modern), "a6");
    assert_eq!(type_vni("a11", ToneStyle::Modern), "a1");
}

#[test]
fn english_spell_check_and_auto_restore() {
    let words = ["class", "window", "user", "from", "just", "add", "odd", "github", "software"];
    for w in words {
        assert_eq!(
            type_telex(w, ToneStyle::Modern),
            w,
            "English word `{w}` should stay intact"
        );
    }
}

#[test]
fn backspace_mid_word_sync() {
    assert_eq!(type_telex("tieeng\x08s", ToneStyle::Modern), "tiến");
    assert_eq!(type_telex("hoaf\x08af", ToneStyle::Modern), "hoà");
}

#[test]
fn common_prefix_diff_is_minimal() {
    let mut engine = VietnameseEngine::new(EngineConfig::default());
    assert_eq!(engine.feed_char('t'), EngineAction::PassThrough);
    assert_eq!(engine.feed_char('i'), EngineAction::PassThrough);
    assert_eq!(engine.feed_char('e'), EngineAction::PassThrough);
    assert_eq!(
        engine.feed_char('e'),
        EngineAction::Replace {
            backspaces: 1,
            text: "ê".to_string()
        }
    );
    assert_eq!(engine.feed_char('n'), EngineAction::PassThrough);
    assert_eq!(engine.feed_char('g'), EngineAction::PassThrough);
    assert_eq!(
        engine.feed_char('s'),
        EngineAction::Replace {
            backspaces: 3,
            text: "ếng".to_string()
        }
    );
}

#[test]
fn macro_expansion_preserves_case() {
    let macros = vec![
        MacroEntry {
            key: "vn".to_string(),
            value: "việt nam".to_string(),
        },
        MacroEntry {
            key: "tphcm".to_string(),
            value: "TP. Hồ Chí Minh".to_string(),
        },
    ];
    assert_eq!(expand_macro("vn", &macros), Some("việt nam".to_string()));
    assert_eq!(expand_macro("Vn", &macros), Some("Việt nam".to_string()));
    assert_eq!(expand_macro("VN", &macros), Some("VIỆT NAM".to_string()));
    assert_eq!(
        expand_macro("tphcm", &macros),
        Some("TP. Hồ Chí Minh".to_string())
    );
    assert_eq!(expand_macro("other", &macros), None);
}

#[test]
fn converter_utilities() {
    assert_eq!(
        converter::remove_diacritics("Tiếng Việt Đẹp"),
        "Tieng Viet Dep"
    );
    assert_eq!(
        converter::to_uppercase_vn("tiếng việt đ"),
        "TIẾNG VIỆT Đ"
    );
    assert_eq!(
        converter::to_lowercase_vn("TIẾNG VIỆT Đ"),
        "tiếng việt đ"
    );
    // TCVN3: "TiÕng ViÖt ®Ñp" -> "Tiếng Việt đẹp" (0xD5=ế, 0xD6=ệ, 0xAE=đ, 0xD1=ẹ)
    let tcvn3_sample: String = ['T', 'i', '\u{00D5}', 'n', 'g', ' ', 'V', 'i', '\u{00D6}', 't', ' ', '\u{00AE}', '\u{00D1}', 'p']
        .into_iter()
        .collect();
    assert_eq!(converter::tcvn3_to_unicode(&tcvn3_sample), "Tiếng Việt đẹp");

    // VNI Windows: "Tieá" -> "Tiế" ('e' + 0xE1), "Vieä" -> "Việ" ('e' + 0xE4), 0xF1 -> 'đ'
    let vni_sample: String = ['T', 'i', 'e', '\u{00E1}', 'n', 'g', ' ', '\u{00F1}', 'e', '\u{00EF}', 'p']
        .into_iter()
        .collect();
    assert_eq!(converter::vni_windows_to_unicode(&vni_sample), "Tiếng đẹp");
}

#[test]
fn config_roundtrip_serialization() {
    let cfg = AppConfig {
        enabled: false,
        input_method: InputMethod::Vni,
        tone_style: ToneStyle::Classic,
        spell_check: false,
        auto_restore_english: false,
        toggle_shortcut: ToggleShortcut::AltZ,
        macro_enabled: true,
        macros: vec![MacroEntry {
            key: "hcm".to_string(),
            value: "Hồ Chí Minh".to_string(),
        }],
        start_with_windows: true,
        auto_check_updates: true,
        smart_english: true,
    };
    let json = serde_json::to_string(&cfg).expect("serialize config");
    let decoded: AppConfig = serde_json::from_str(&json).expect("deserialize config");
    assert_eq!(cfg, decoded);
}
