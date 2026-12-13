use crate::config::ToneStyle;
use crate::engine::tables::{compose_char, is_vowel_base, Tone, VowelMod};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VChar {
    pub base: char, // always lowercase ASCII for letters/digits
    pub upper: bool,
    pub modifier: VowelMod,
    pub tone: Tone,
}

impl VChar {
    #[inline(always)]
    pub fn plain(ch: char) -> Self {
        Self {
            base: ch.to_ascii_lowercase(),
            upper: ch.is_ascii_uppercase(),
            modifier: VowelMod::None,
            tone: Tone::None,
        }
    }

    #[inline(always)]
    pub fn to_char(self) -> char {
        compose_char(self.base, self.modifier, self.tone, self.upper)
    }

    #[inline(always)]
    pub fn is_vowel(self) -> bool {
        is_vowel_base(self.base)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyllableParts {
    pub onset_end: usize,
    pub vowel_indices: [usize; 8],
    pub vowel_len: usize,
    pub coda_start: usize,
    pub has_vowel_after_coda: bool,
}

impl SyllableParts {
    #[inline(always)]
    pub fn vowels(&self) -> &[usize] {
        &self.vowel_indices[..self.vowel_len]
    }
}

#[inline]
fn find_onset_end(chars: &[VChar]) -> usize {
    let len = chars.len();
    let mut idx = 0;

    // Leading consonants
    while idx < len && !chars[idx].is_vowel() {
        idx += 1;
    }

    // Special onset `qu` + vowel: `u` is part of the onset (`q` + `u`)
    if idx == 1
        && chars[0].base == 'q'
        && idx < len
        && chars[idx].base == 'u'
        && chars[idx].modifier == VowelMod::None
        && idx + 1 < len
        && chars[idx + 1].is_vowel()
    {
        idx += 1;
    }
    // Special onset `gi` + vowel: when followed by another vowel, `i` is part of onset `gi`
    else if idx == 1
        && chars[0].base == 'g'
        && idx < len
        && chars[idx].base == 'i'
        && chars[idx].modifier == VowelMod::None
        && idx + 1 < len
        && chars[idx + 1].is_vowel()
    {
        idx += 1;
    }

    idx
}

/// Segments `chars` into onset, nucleus vowel indices, and coda, handling `qu` and `gi`.
#[inline]
pub fn segment_syllable(chars: &[VChar]) -> SyllableParts {
    let len = chars.len();
    if len == 0 {
        return SyllableParts {
            onset_end: 0,
            vowel_indices: [0; 8],
            vowel_len: 0,
            coda_start: 0,
            has_vowel_after_coda: false,
        };
    }

    let onset_end = find_onset_end(chars);
    let mut idx = onset_end;

    let mut vowel_indices = [0usize; 8];
    let mut vowel_len = 0usize;
    while idx < len && chars[idx].is_vowel() {
        if vowel_len < 8 {
            vowel_indices[vowel_len] = idx;
            vowel_len += 1;
        }
        idx += 1;
    }

    let coda_start = idx;
    let mut has_vowel_after_coda = false;
    for j in coda_start..len {
        if chars[j].is_vowel() {
            has_vowel_after_coda = true;
            break;
        }
    }

    SyllableParts {
        onset_end,
        vowel_indices,
        vowel_len,
        coda_start,
        has_vowel_after_coda,
    }
}

/// Finds the optimal index in `chars` where the Vietnamese tone mark should be placed.
#[inline]
pub fn find_tone_index(chars: &[VChar], tone_style: ToneStyle) -> Option<usize> {
    let parts = segment_syllable(chars);
    let vowels = parts.vowels();
    if vowels.is_empty() {
        return None;
    }
    if vowels.len() == 1 {
        return Some(vowels[0]);
    }

    // Special priority for `ươ` (always put tone on `ơ`)
    for w in vowels.windows(2) {
        let a = chars[w[0]];
        let b = chars[w[1]];
        if a.base == 'u'
            && a.modifier == VowelMod::Horn
            && b.base == 'o'
            && b.modifier == VowelMod::Horn
        {
            return Some(w[1]);
        }
    }

    // Any vowel with Circumflex, Breve, or Horn takes the tone
    for &vi in vowels {
        if matches!(
            chars[vi].modifier,
            VowelMod::Circumflex | VowelMod::Breve | VowelMod::Horn
        ) {
            return Some(vi);
        }
    }

    let has_coda = parts.coda_start < chars.len();
    if vowels.len() == 2 {
        let i0 = vowels[0];
        let i1 = vowels[1];
        if has_coda {
            return Some(i1);
        }
        let pair = (chars[i0].base, chars[i1].base);
        if tone_style == ToneStyle::Modern && matches!(pair, ('o', 'a') | ('o', 'e') | ('u', 'y'))
        {
            return Some(i1);
        }
        return Some(i0);
    }

    // 3 or more vowels without special modifiers: place on the middle (2nd) vowel
    Some(vowels[1])
}

#[inline]
pub fn is_valid_vietnamese_onset(onset: &str) -> bool {
    is_valid_vietnamese_onset_bytes(onset.as_bytes())
}

#[inline]
fn is_valid_vietnamese_onset_bytes(onset: &[u8]) -> bool {
    matches!(
        onset,
        b"" | b"b"
            | b"c"
            | b"ch"
            | b"d"
            | b"g"
            | b"gh"
            | b"gi"
            | b"h"
            | b"k"
            | b"kh"
            | b"l"
            | b"m"
            | b"n"
            | b"ng"
            | b"ngh"
            | b"nh"
            | b"p"
            | b"ph"
            | b"q"
            | b"qu"
            | b"r"
            | b"s"
            | b"t"
            | b"th"
            | b"tr"
            | b"v"
            | b"x"
    )
}

#[inline]
pub fn is_valid_vietnamese_coda(coda: &str) -> bool {
    is_valid_vietnamese_coda_bytes(coda.as_bytes())
}

#[inline]
fn is_valid_vietnamese_coda_bytes(coda: &[u8]) -> bool {
    matches!(
        coda,
        b"" | b"c" | b"ch" | b"m" | b"n" | b"ng" | b"nh" | b"p" | b"t"
    )
}

/// Checks whether a typed prefix/word has a valid Vietnamese onset (used before transforming).
#[inline]
pub fn has_valid_onset_prefix(chars: &[VChar]) -> bool {
    let onset_end = find_onset_end(chars);
    if onset_end > 3 {
        return false;
    }

    let mut onset_buf = [0u8; 8];
    for (i, c) in chars[..onset_end].iter().enumerate() {
        if !c.base.is_ascii() {
            return false;
        }
        onset_buf[i] = c.base as u8;
    }
    let onset = &onset_buf[..onset_end];
    if !is_valid_vietnamese_onset_bytes(onset) {
        return false;
    }
    // `đ` only valid as standalone onset `"d"`
    for (i, c) in chars[..onset_end].iter().enumerate() {
        if c.modifier == VowelMod::Stroke && (i != 0 || onset != b"d") {
            return false;
        }
    }
    true
}

/// Validates complete syllable structure for English auto-restore decisions.
#[inline]
pub fn is_valid_vietnamese_syllable(chars: &[VChar]) -> bool {
    if chars.is_empty() {
        return true;
    }
    for c in chars {
        if !c.base.is_ascii_alphabetic() || matches!(c.base, 'f' | 'j' | 'w' | 'z') {
            return false;
        }
    }

    let parts = segment_syllable(chars);
    if parts.onset_end > 3 {
        return false;
    }

    let mut onset_buf = [0u8; 8];
    for (i, c) in chars[..parts.onset_end].iter().enumerate() {
        onset_buf[i] = c.base as u8;
    }
    let onset = &onset_buf[..parts.onset_end];
    if !is_valid_vietnamese_onset_bytes(onset) {
        return false;
    }
    if parts.has_vowel_after_coda {
        return false;
    }
    if parts.vowel_len == 0 {
        // Consonant-only prefix while still typing is allowed if onset is valid
        return parts.coda_start == chars.len();
    }
    if parts.vowel_len > 3 {
        return false;
    }

    let coda_len = chars.len() - parts.coda_start;
    if coda_len > 2 {
        return false;
    }
    let mut coda_buf = [0u8; 8];
    for (i, c) in chars[parts.coda_start..].iter().enumerate() {
        coda_buf[i] = c.base as u8;
    }
    let coda = &coda_buf[..coda_len];
    if !is_valid_vietnamese_coda_bytes(coda) {
        return false;
    }

    // Check valid vowel clusters (1 to 3 vowels)
    let mut vb_buf = [0u8; 8];
    let vowels = parts.vowels();
    for (i, &vi) in vowels.iter().enumerate() {
        vb_buf[i] = chars[vi].base as u8;
    }
    if !is_valid_vowel_cluster_bytes(&vb_buf[..parts.vowel_len]) {
        return false;
    }

    // Check `đ` only at index 0
    for (i, c) in chars.iter().enumerate() {
        if c.modifier == VowelMod::Stroke && i != 0 {
            return false;
        }
    }

    // Check `q` must be followed by `u` + another vowel once vowels exist
    if onset == b"q" {
        return false;
    }

    // Check coda-tone constraint: stopped codas (c, ch, p, t) only allow None, Acute, or Dot
    if matches!(coda, b"c" | b"ch" | b"p" | b"t") {
        for &vi in vowels {
            if matches!(chars[vi].tone, Tone::Grave | Tone::Hook | Tone::Tilde) {
                return false;
            }
        }
    }

    true
}

#[inline]
fn is_valid_vowel_cluster_bytes(cluster: &[u8]) -> bool {
    matches!(
        cluster,
        b"a" | b"e"
            | b"i"
            | b"o"
            | b"u"
            | b"y"
            | b"ai"
            | b"ao"
            | b"au"
            | b"ay"
            | b"eo"
            | b"eu"
            | b"ia"
            | b"ie"
            | b"iu"
            | b"oa"
            | b"oe"
            | b"oi"
            | b"ua"
            | b"ue"
            | b"ui"
            | b"uo"
            | b"uy"
            | b"ye"
            | b"iau"
            | b"ieu"
            | b"oai"
            | b"oao"
            | b"oay"
            | b"oeo"
            | b"uai"
            | b"uao"
            | b"uay"
            | b"uoi"
            | b"uou"
            | b"uya"
            | b"uye"
            | b"uyu"
            | b"yeu"
    )
}
