#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    None = 0,
    Acute = 1, // sắc
    Grave = 2, // huyền
    Hook = 3,  // hỏi
    Tilde = 4, // ngã
    Dot = 5,   // nặng
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VowelMod {
    None,
    Circumflex, // â, ê, ô
    Breve,      // ă
    Horn,       // ơ, ư
    Stroke,     // đ
}

const VOWEL_ROWS: &[(char, VowelMod, [char; 6], [char; 6])] = &[
    ('a', VowelMod::None, ['a', 'á', 'à', 'ả', 'ã', 'ạ'], ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ']),
    ('a', VowelMod::Breve, ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'], ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ']),
    ('a', VowelMod::Circumflex, ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'], ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ']),
    ('e', VowelMod::None, ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'], ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ']),
    ('e', VowelMod::Circumflex, ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'], ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ']),
    ('i', VowelMod::None, ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'], ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị']),
    ('o', VowelMod::None, ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'], ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ']),
    ('o', VowelMod::Circumflex, ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'], ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ']),
    ('o', VowelMod::Horn, ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'], ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ']),
    ('u', VowelMod::None, ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'], ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ']),
    ('u', VowelMod::Horn, ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'], ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự']),
    ('y', VowelMod::None, ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'], ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ']),
];

const TONES: [Tone; 6] = [
    Tone::None,
    Tone::Acute,
    Tone::Grave,
    Tone::Hook,
    Tone::Tilde,
    Tone::Dot,
];

/// Checks whether a lowercase ASCII character is a Vietnamese vowel base.
pub fn is_vowel_base(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

/// Composes a base ASCII character, modifier, tone, and case into a precomposed Unicode char.
pub fn compose_char(base: char, modifier: VowelMod, tone: Tone, upper: bool) -> char {
    let lower_base = base.to_ascii_lowercase();
    if lower_base == 'd' {
        return match (modifier, upper) {
            (VowelMod::Stroke, true) => 'Đ',
            (VowelMod::Stroke, false) => 'đ',
            (_, true) => 'D',
            (_, false) => 'd',
        };
    }

    for &(b, m, lowers, uppers) in VOWEL_ROWS {
        if b == lower_base && m == modifier {
            let idx = tone as usize;
            return if upper { uppers[idx] } else { lowers[idx] };
        }
    }

    // Fallback: if invalid modifier for this vowel, keep base without modifier
    for &(b, m, lowers, uppers) in VOWEL_ROWS {
        if b == lower_base && m == VowelMod::None {
            let idx = tone as usize;
            return if upper { uppers[idx] } else { lowers[idx] };
        }
    }

    if upper {
        base.to_ascii_uppercase()
    } else {
        lower_base
    }
}

/// Decomposes a Vietnamese Unicode character into `(base_lowercase, modifier, tone, is_upper)`.
pub fn decompose_char(c: char) -> Option<(char, VowelMod, Tone, bool)> {
    match c {
        'đ' => return Some(('d', VowelMod::Stroke, Tone::None, false)),
        'Đ' => return Some(('d', VowelMod::Stroke, Tone::None, true)),
        _ => {}
    }

    for &(base, modifier, lowers, uppers) in VOWEL_ROWS {
        for (idx, &tone) in TONES.iter().enumerate() {
            if lowers[idx] == c {
                return Some((base, modifier, tone, false));
            }
            if uppers[idx] == c {
                return Some((base, modifier, tone, true));
            }
        }
    }

    if c.is_ascii_alphabetic() {
        Some((c.to_ascii_lowercase(), VowelMod::None, Tone::None, c.is_ascii_uppercase()))
    } else {
        None
    }
}

/// Strips all Vietnamese diacritics and stroke (`đ` -> `d`) from a string.
pub fn strip_diacritics(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if let Some((base, _, _, upper)) = decompose_char(c) {
            out.push(if upper {
                base.to_ascii_uppercase()
            } else {
                base
            });
        } else {
            out.push(c);
        }
    }
    out
}
