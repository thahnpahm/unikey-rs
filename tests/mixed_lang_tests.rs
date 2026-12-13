use unikey_rs::config::{InputMethod, ToneStyle};
use unikey_rs::engine::{EngineAction, EngineConfig, VietnameseEngine};

/// Simulates typing a full sentence including word boundaries (`' '`, `','`, `'.'`, `'\n'`, etc.)
/// through `feed_char` and `feed_word_boundary`.
fn simulate_sentence(engine: &mut VietnameseEngine, input: &str) -> String {
    let mut screen: Vec<char> = Vec::new();
    for ch in input.chars() {
        if ch == '\x08' {
            screen.pop();
            engine.feed_backspace();
            continue;
        }
        if matches!(ch, ' ' | ',' | '.' | ';' | ':' | '!' | '?' | '\n' | '\t') {
            let boundary_opt = if ch == '\n' || ch == '\t' { None } else { Some(ch) };
            match engine.feed_word_boundary(boundary_opt, &[], false) {
                Some(EngineAction::Replace { backspaces, text }) => {
                    let keep = screen.len().saturating_sub(backspaces);
                    screen.truncate(keep);
                    screen.extend(text.chars());
                    if boundary_opt.is_none() {
                        screen.push(ch);
                    }
                }
                _ => {
                    screen.push(ch);
                }
            }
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
            }
        }
    }
    // Commit trailing word at end of input (no trailing boundary char)
    if !engine.is_empty() {
        if let Some(EngineAction::Replace { backspaces, text }) =
            engine.feed_word_boundary(None, &[], false)
        {
            let keep = screen.len().saturating_sub(backspaces);
            screen.truncate(keep);
            screen.extend(text.chars());
        }
    }
    screen.iter().collect()
}

fn type_telex_sentence(input: &str) -> String {
    let mut engine = VietnameseEngine::new(EngineConfig::default());
    simulate_sentence(&mut engine, input)
}

#[test]
fn pure_vietnamese_sentences_remain_intact() {
    let cases = [
        ("tooi ruts tieenf raats its", "tôi rút tiền rất ít"),
        ("tooi rust tieenf", "tôi rút tiền"),
        ("caay bust chif", "cây bút chì"),
        ("last nuwax", "lát nữa"),
        ("taats car bacs six ddeeuf cos mawjt", "tất cả bác sĩ đều có mặt"),
        ("tieengs vieetj dduowcj vieets raats ddepj", "tiếng việt được viết rất đẹp"),
        ("tooi thuowr xuwa cowf hoawcj quawmf", "tôi thưở xưa cờ hoặc quằm"),
        ("caau caay ddaau ddaay tuaanf xuaan", "câu cây đâu đây tuần xuân"),
        ("ghef gheef ghis gif ginf kieens", "ghè ghề ghí gì gìn kiến"),
    ];
    for (input, expected) in cases {
        assert_eq!(
            type_telex_sentence(input),
            expected,
            "Pure Vietnamese sentence failed for `{input}`"
        );
    }
}

#[test]
fn mixed_vietnamese_and_english_sentences() {
    let cases = [
        (
            "build cos looix",
            "build có lỗi",
        ),
        (
            "check car hai",
            "check cả hai",
        ),
        (
            "code cos bug",
            "code có bug",
        ),
        (
            "server cos vaasn ddeef",
            "server có vấn đề",
        ),
        (
            "tooi dungf code rust vaf windows",
            "tôi dùng code rust và windows",
        ),
        (
            "hayx chayj build test release cho app",
            "hãy chạy build test release cho app",
        ),
        (
            "code rust",
            "code rust",
        ),
        (
            "check folder server vaf fix error trong buffer",
            "check folder server và fix error trong buffer",
        ),
        (
            "root boot meet keep deep loop use yes post pass",
            "root boot meet keep deep loop use yes post pass",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(
            type_telex_sentence(input),
            expected,
            "Mixed Vi+En failed for `{input}`"
        );
    }
}

#[test]
fn pure_english_sentences_auto_restore() {
    let cases = [
        (
            "hello world this is a rust test list",
            "hello world this is a rust test list",
        ),
        (
            "please check the code for this and its cost",
            "please check the code for this and its cost",
        ),
        (
            "we use git to push our new tree and see more",
            "we use git to push our new tree and see more",
        ),
        (
            "Root Boot Meet Keep Deep Loop Use Yes Post Pass",
            "Root Boot Meet Keep Deep Loop Use Yes Post Pass",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(
            type_telex_sentence(input),
            expected,
            "Pure English failed for `{input}`"
        );
    }
}

#[test]
fn phonotactics_edge_cases_and_orthography() {
    // Stopped codas without Acute/Dot restore to English
    assert_eq!(type_telex_sentence("root boot meet keep deep loop beep seep coop"), "root boot meet keep deep loop beep seep coop");
    // Diphthongs ie/ye/ue/uo without Circumflex/Horn restore to English
    assert_eq!(type_telex_sentence("use yes cues dues hues sues"), "use yes cues dues hues sues");
    // Bare p onset on transformed words restores to English
    assert_eq!(type_telex_sentence("post past peer poor pure"), "post past peer poor pure");
    // Vietnamese `c/k/g/ng` mismatch & `ă`/`â` without coda/glide
    assert_eq!(type_telex_sentence("gets raw saw law"), "gets raw saw law");
    // `ph` onset stays Vietnamese
    assert_eq!(type_telex_sentence("phoots phots phus"), "phốt phót phú");
    // `qu` + `e`/`a` and `gi` + `i` stay Vietnamese
    assert_eq!(type_telex_sentence("quee ques gif"), "quê qué gì");
}

#[test]
fn english_context_streak_lifecycle() {
    let mut engine = VietnameseEngine::new(EngineConfig::default());
    assert_eq!(engine.english_context_streak(), 0);

    // Pure Vietnamese word keeps streak at 0
    assert_eq!(simulate_sentence(&mut engine, "tooi "), "tôi ");
    assert_eq!(engine.english_context_streak(), 0);

    // English cue increments streak and preserves across feed_word_boundary
    assert_eq!(simulate_sentence(&mut engine, "hello "), "hello ");
    assert!(engine.english_context_streak() >= 1);

    // Ambiguous Tier-2 words (`its`, `rust`, `test`) restore in English context
    assert_eq!(simulate_sentence(&mut engine, "its "), "its ");
    assert_eq!(simulate_sentence(&mut engine, "rust "), "rust ");
    assert!(engine.english_context_streak() >= 3);

    // `is` requires streak >= 2 (2+ consecutive English words), not triggered on streak == 1
    let mut eng_is = VietnameseEngine::new(EngineConfig::default());
    assert_eq!(simulate_sentence(&mut eng_is, "hello "), "hello ");
    assert_eq!(eng_is.english_context_streak(), 1);
    assert_eq!(simulate_sentence(&mut eng_is, "is "), "í ");
    assert_eq!(eng_is.english_context_streak(), 0);
    assert_eq!(simulate_sentence(&mut eng_is, "hello world "), "hello world ");
    assert_eq!(eng_is.english_context_streak(), 2);
    assert_eq!(simulate_sentence(&mut eng_is, "is "), "is ");
    assert_eq!(eng_is.english_context_streak(), 3);

    // Valid Vietnamese word with diacritics resets streak to 0
    let mut eng2 = VietnameseEngine::new(EngineConfig::default());
    assert_eq!(simulate_sentence(&mut eng2, "hello "), "hello ");
    assert!(eng2.english_context_streak() >= 1);
    assert_eq!(simulate_sentence(&mut eng2, "tieengs "), "tiếng ");
    assert_eq!(eng2.english_context_streak(), 0);

    // After streak reset, `its`/`rust`/`cos`/`car` work as Vietnamese again
    assert_eq!(simulate_sentence(&mut eng2, "its rust cos car"), "ít rút có cả");

    // engine.reset() clears streak to 0
    assert_eq!(simulate_sentence(&mut eng2, "hello "), "hello ");
    assert!(eng2.english_context_streak() >= 1);
    eng2.reset();
    assert_eq!(eng2.english_context_streak(), 0);
}

#[test]
fn smart_english_can_be_disabled() {
    let mut engine = VietnameseEngine::new(EngineConfig {
        input_method: InputMethod::Telex,
        tone_style: ToneStyle::Modern,
        spell_check: true,
        auto_restore_english: true,
        smart_english: false,
    });
    assert_eq!(simulate_sentence(&mut engine, "root use yes"), "rôt úe ýe");
}

#[test]
fn enter_and_tab_boundaries_also_restore() {
    assert_eq!(type_telex_sentence("root\nuse\tyes\n"), "root\nuse\tyes\n");
}
