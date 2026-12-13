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
    None = 0,
    Circumflex = 1, // â, ê, ô
    Breve = 2,      // ă
    Horn = 3,       // ơ, ư
    Stroke = 4,     // đ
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

const VOWEL_MASK: u32 = (1 << 0) | (1 << 4) | (1 << 8) | (1 << 14) | (1 << 20) | (1 << 24);

// Maps `'a'..='z'` offset (0..26) -> vowel index (0..=5), `'d'` -> 6, others -> 255.
const LETTER_KIND: [u8; 26] = {
    let mut t = [255u8; 26];
    t[0] = 0; // a
    t[3] = 6; // d
    t[4] = 1; // e
    t[8] = 2; // i
    t[14] = 3; // o
    t[20] = 4; // u
    t[24] = 5; // y
    t
};

const fn vowel_to_slot(b: char) -> usize {
    match b {
        'a' => 0,
        'e' => 1,
        'i' => 2,
        'o' => 3,
        'u' => 4,
        'y' => 5,
        _ => panic!("unexpected vowel base"),
    }
}

const fn mod_to_slot(m: VowelMod) -> usize {
    match m {
        VowelMod::None | VowelMod::Stroke => 0,
        VowelMod::Circumflex => 1,
        VowelMod::Breve => 2,
        VowelMod::Horn => 3,
    }
}

// `[vowel_slot][mod_slot][upper][tone]` -> precomposed Unicode char.
// Invalid `(vowel, modifier)` combinations are pre-filled with the `VowelMod::None` row.
const COMPOSE_TABLE: [[[[char; 6]; 2]; 4]; 6] = {
    let mut table = [[[['\0'; 6]; 2]; 4]; 6];
    let mut r = 0;
    while r < VOWEL_ROWS.len() {
        let (b, m, lowers, uppers) = VOWEL_ROWS[r];
        if matches!(m, VowelMod::None) {
            let v = vowel_to_slot(b);
            let mut ms = 0;
            while ms < 4 {
                table[v][ms][0] = lowers;
                table[v][ms][1] = uppers;
                ms += 1;
            }
        }
        r += 1;
    }
    let mut r2 = 0;
    while r2 < VOWEL_ROWS.len() {
        let (b, m, lowers, uppers) = VOWEL_ROWS[r2];
        let v = vowel_to_slot(b);
        let ms = mod_to_slot(m);
        table[v][ms][0] = lowers;
        table[v][ms][1] = uppers;
        r2 += 1;
    }
    table
};

const fn pack_decomp(base: char, modifier: VowelMod, tone: u8, upper: bool) -> u16 {
    let letter = (base as u8 - b'a') as u16; // 0..25 (5 bits)
    let m = modifier as u16; // 0..4 (3 bits)
    let t = tone as u16; // 0..5 (3 bits)
    let u = if upper { 1u16 } else { 0u16 };
    0x8000 | letter | (m << 5) | (t << 8) | (u << 11)
}

const LOW_LIMIT: usize = 0x01B1;
const EXT_START: u32 = 0x1EA0;
const EXT_END: u32 = 0x1EF9;
const EXT_LEN: usize = (EXT_END - EXT_START + 1) as usize;

const fn build_decomp_tables() -> ([u16; LOW_LIMIT], [u16; EXT_LEN]) {
    let mut low = [0u16; LOW_LIMIT];
    let mut ext = [0u16; EXT_LEN];

    let mut ch = b'a';
    while ch <= b'z' {
        low[ch as usize] = pack_decomp(ch as char, VowelMod::None, 0, false);
        let up = ch - 32;
        low[up as usize] = pack_decomp(ch as char, VowelMod::None, 0, true);
        ch += 1;
    }

    low['đ' as usize] = pack_decomp('d', VowelMod::Stroke, 0, false);
    low['Đ' as usize] = pack_decomp('d', VowelMod::Stroke, 0, true);

    let mut r = 0;
    while r < VOWEL_ROWS.len() {
        let (base, modifier, lowers, uppers) = VOWEL_ROWS[r];
        let mut t = 0u8;
        while t < 6 {
            let lc = lowers[t as usize] as u32;
            let uc = uppers[t as usize] as u32;

            let lp = pack_decomp(base, modifier, t, false);
            if lc < LOW_LIMIT as u32 {
                low[lc as usize] = lp;
            } else if lc >= EXT_START && lc <= EXT_END {
                ext[(lc - EXT_START) as usize] = lp;
            } else {
                panic!("Vietnamese char outside decomposition table range");
            }

            let up = pack_decomp(base, modifier, t, true);
            if uc < LOW_LIMIT as u32 {
                low[uc as usize] = up;
            } else if uc >= EXT_START && uc <= EXT_END {
                ext[(uc - EXT_START) as usize] = up;
            } else {
                panic!("Vietnamese char outside decomposition table range");
            }

            t += 1;
        }
        r += 1;
    }

    (low, ext)
}

const DECOMP_TABLES: ([u16; LOW_LIMIT], [u16; EXT_LEN]) = build_decomp_tables();

const MODS_BY_ID: [VowelMod; 5] = [
    VowelMod::None,
    VowelMod::Circumflex,
    VowelMod::Breve,
    VowelMod::Horn,
    VowelMod::Stroke,
];

const TONES_BY_ID: [Tone; 6] = [
    Tone::None,
    Tone::Acute,
    Tone::Grave,
    Tone::Hook,
    Tone::Tilde,
    Tone::Dot,
];

#[inline(always)]
fn unpack_decomp(packed: u16) -> (char, VowelMod, Tone, bool) {
    let base = (b'a' + (packed & 0x1F) as u8) as char;
    let modifier = MODS_BY_ID[((packed >> 5) & 0x7) as usize];
    let tone = TONES_BY_ID[((packed >> 8) & 0x7) as usize];
    let upper = ((packed >> 11) & 1) != 0;
    (base, modifier, tone, upper)
}

/// Checks whether an ASCII character is a Vietnamese vowel base.
#[inline(always)]
pub fn is_vowel_base(c: char) -> bool {
    let idx = (c as u32 | 0x20).wrapping_sub(b'a' as u32);
    idx < 26 && ((VOWEL_MASK >> idx) & 1) != 0
}

/// Composes a base ASCII character, modifier, tone, and case into a precomposed Unicode char.
#[inline]
pub fn compose_char(base: char, modifier: VowelMod, tone: Tone, upper: bool) -> char {
    let idx = (base as u32 | 0x20).wrapping_sub(b'a' as u32);
    if idx < 26 {
        let kind = LETTER_KIND[idx as usize];
        if kind < 6 {
            let m = mod_to_slot(modifier);
            return COMPOSE_TABLE[kind as usize][m][upper as usize][tone as usize];
        }
        if kind == 6 {
            return match (modifier, upper) {
                (VowelMod::Stroke, true) => 'Đ',
                (VowelMod::Stroke, false) => 'đ',
                (_, true) => 'D',
                (_, false) => 'd',
            };
        }
        return if upper {
            (b'A' + idx as u8) as char
        } else {
            (b'a' + idx as u8) as char
        };
    }

    base
}

/// Decomposes a Vietnamese Unicode character into `(base_lowercase, modifier, tone, is_upper)`.
#[inline]
pub fn decompose_char(c: char) -> Option<(char, VowelMod, Tone, bool)> {
    let cp = c as u32;
    let packed = if cp < LOW_LIMIT as u32 {
        DECOMP_TABLES.0[cp as usize]
    } else if cp >= EXT_START && cp <= EXT_END {
        DECOMP_TABLES.1[(cp - EXT_START) as usize]
    } else {
        return None;
    };

    if packed == 0 {
        None
    } else {
        Some(unpack_decomp(packed))
    }
}

/// Strips all Vietnamese diacritics and stroke (`đ` -> `d`) from a string.
pub fn strip_diacritics(s: &str) -> String {
    if s.is_ascii() {
        return s.to_owned();
    }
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
