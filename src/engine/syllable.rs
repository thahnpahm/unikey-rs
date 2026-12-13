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
    pub fn plain(ch: char) -> Self {
        Self {
            base: ch.to_ascii_lowercase(),
            upper: ch.is_ascii_uppercase(),
            modifier: VowelMod::None,
            tone: Tone::None,
        }
    }

    pub fn to_char(self) -> char {
        compose_char(self.base, self.modifier, self.tone, self.upper)
    }

    pub fn is_vowel(self) -> bool {
        is_vowel_base(self.base)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyllableParts {
    pub onset_end: usize,
    pub vowel_indices: Vec<usize>,
    pub coda_start: usize,
    pub has_vowel_after_coda: bool,
}

/// Segments `chars` into onset, nucleus vowel indices, and coda, handling `qu` and `gi`.
pub fn segment_syllable(chars: &[VChar]) -> SyllableParts {
    let len = chars.len();
    if len == 0 {
        return SyllableParts {
            onset_end: 0,
            vowel_indices: Vec::new(),
            coda_start: 0,
            has_vowel_after_coda: false,
        };
    }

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

    let onset_end = idx;
    let mut vowel_indices = Vec::new();
    while idx < len && chars[idx].is_vowel() {
        vowel_indices.push(idx);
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
        coda_start,
        has_vowel_after_coda,
    }
}

/// Finds the optimal index in `chars` where the Vietnamese tone mark should be placed.
pub fn find_tone_index(chars: &[VChar], tone_style: ToneStyle) -> Option<usize> {
    let parts = segment_syllable(chars);
    let vowels = &parts.vowel_indices;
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
        if a.base == 'u' && a.modifier == VowelMod::Horn && b.base == 'o' && b.modifier == VowelMod::Horn {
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
        if tone_style == ToneStyle::Modern && matches!(pair, ('o', 'a') | ('o', 'e') | ('u', 'y')) {
            return Some(i1);
        }
        return Some(i0);
    }

    // 3 or more vowels without special modifiers: place on the middle (2nd) vowel
    Some(vowels[1])
}

pub fn is_valid_vietnamese_onset(onset: &str) -> bool {
    matches!(
        onset,
        "" | "b"
            | "c"
            | "ch"
            | "d"
            | "g"
            | "gh"
            | "gi"
            | "h"
            | "k"
            | "kh"
            | "l"
            | "m"
            | "n"
            | "ng"
            | "ngh"
            | "nh"
            | "p"
            | "ph"
            | "q"
            | "qu"
            | "r"
            | "s"
            | "t"
            | "th"
            | "tr"
            | "v"
            | "x"
    )
}

pub fn is_valid_vietnamese_coda(coda: &str) -> bool {
    matches!(coda, "" | "c" | "ch" | "m" | "n" | "ng" | "nh" | "p" | "t")
}

/// Checks whether a typed prefix/word has a valid Vietnamese onset (used before transforming).
pub fn has_valid_onset_prefix(chars: &[VChar]) -> bool {
    let parts = segment_syllable(chars);
    let onset: String = chars[..parts.onset_end].iter().map(|c| c.base).collect();
    if !is_valid_vietnamese_onset(&onset) {
        return false;
    }
    // `đ` only valid as standalone onset `"d"`
    for (i, c) in chars[..parts.onset_end].iter().enumerate() {
        if c.modifier == VowelMod::Stroke && (i != 0 || onset != "d") {
            return false;
        }
    }
    // Check no invalid foreign letters like f, j, w, z inside non-empty onset
    for c in &chars[..parts.onset_end] {
        if matches!(c.base, 'f' | 'j' | 'w' | 'z') {
            return false;
        }
    }
    true
}

/// Validates complete syllable structure for English auto-restore decisions.
pub fn is_valid_vietnamese_syllable(chars: &[VChar]) -> bool {
    if chars.is_empty() {
        return true;
    }
    if chars.iter().any(|c| !c.base.is_ascii_alphabetic()) {
        return false;
    }
    for c in chars {
        if matches!(c.base, 'f' | 'j' | 'w' | 'z') {
            return false;
        }
    }

    let parts = segment_syllable(chars);
    let onset: String = chars[..parts.onset_end].iter().map(|c| c.base).collect();
    if !is_valid_vietnamese_onset(&onset) {
        return false;
    }
    if parts.has_vowel_after_coda {
        return false;
    }
    if parts.vowel_indices.is_empty() {
        // Consonant-only prefix while still typing is allowed if onset is valid
        return parts.coda_start == chars.len();
    }
    if parts.vowel_indices.len() > 3 {
        return false;
    }

    let coda: String = chars[parts.coda_start..].iter().map(|c| c.base).collect();
    if !is_valid_vietnamese_coda(&coda) {
        return false;
    }

    // Check valid vowel clusters (1 to 3 vowels)
    let vowel_bases: String = parts
        .vowel_indices
        .iter()
        .map(|&i| chars[i].base)
        .collect();
    if !is_valid_vowel_cluster(&vowel_bases) {
        return false;
    }

    // Check `đ` only at index 0
    for (i, c) in chars.iter().enumerate() {
        if c.modifier == VowelMod::Stroke && i != 0 {
            return false;
        }
    }

    // Check `q` must be followed by `u` + another vowel once vowels exist
    if onset == "q" {
        return false;
    }

    // Check coda-tone constraint: stopped codas (c, ch, p, t) only allow None, Acute, or Dot
    if matches!(coda.as_str(), "c" | "ch" | "p" | "t") {
        for &vi in &parts.vowel_indices {
            if matches!(chars[vi].tone, Tone::Grave | Tone::Hook | Tone::Tilde) {
                return false;
            }
        }
    }

    true
}

fn is_valid_vowel_cluster(cluster: &str) -> bool {
    matches!(
        cluster,
        "a" | "e"
            | "i"
            | "o"
            | "u"
            | "y"
            | "ai"
            | "ao"
            | "au"
            | "ay"
            | "eo"
            | "eu"
            | "ia"
            | "ie"
            | "iu"
            | "oa"
            | "oe"
            | "oi"
            | "ua"
            | "ue"
            | "ui"
            | "uo"
            | "uy"
            | "ye"
            | "iau"
            | "ieu"
            | "oai"
            | "oao"
            | "oay"
            | "oeo"
            | "uai"
            | "uao"
            | "uay"
            | "uoi"
            | "uou"
            | "uya"
            | "uye"
            | "uyu"
            | "yeu"
    )
}
