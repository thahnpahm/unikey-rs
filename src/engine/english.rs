use crate::engine::syllable::{is_valid_vietnamese_syllable, segment_syllable, VChar};
use crate::engine::tables::{Tone, VowelMod};

/// Result of evaluating a word at word boundary for mixed English-Vietnamese tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryDecision {
    /// Word was transformed by Telex/VNI but is likely English -> restore raw keys and increment streak.
    RestoreEnglish,
    /// Word was untransformed (or already raw-restored) and is English -> increment streak.
    KeepEnglish,
    /// Valid Vietnamese word with diacritics -> reset English context streak to 0.
    VietnameseWithDiacritics,
    /// Neutral word (plain ASCII valid Vietnamese syllable or non-alphabetic) -> preserve streak.
    Neutral,
}

/// Tier-1 unambiguous high-frequency English & developer words that collide with Telex/VNI.
/// MUST remain strictly sorted in ASCII lowercase order for binary search.
/// Excludes ALL Vietnamese-colliding words (`rust`, `test`, `bust`, `last`, `cos`, `car`, `its`, etc.).
const TIER1_ENGLISH_WORDS: &[&str] = &["deem", "seem"];

/// Tier-2 ambiguous English words that collide with valid Vietnamese syllables,
/// restored only when `english_context_streak >= 1`.
/// Excludes ultra-common Vietnamese words (`cos`, `car`, `as`, `is`, `us`, `of`, `or`, `if`, `his`, `has`).
/// MUST remain strictly sorted in ASCII lowercase order for binary search.
const TIER2_AMBIGUOUS_WORDS: &[&str] = &[
    "air",
    "bar",
    "base",
    "been",
    "beer",
    "best",
    "bots",
    "bow",
    "box",
    "bust",
    "care",
    "case",
    "cast",
    "char",
    "core",
    "cost",
    "cow",
    "docs",
    "door",
    "down",
    "dust",
    "free",
    "her",
    "here",
    "host",
    "how",
    "its",
    "last",
    "list",
    "lost",
    "low",
    "max",
    "mist",
    "mix",
    "more",
    "most",
    "mow",
    "must",
    "nest",
    "now",
    "rest",
    "row",
    "rows",
    "rust",
    "see",
    "seen",
    "sets",
    "six",
    "sow",
    "tar",
    "tax",
    "test",
    "this",
    "too",
    "tow",
    "tree",
    "trust",
    "var",
    "vast",
    "vest",
    "war",
    "was",
    "way",
    "were",
    "wow",
];

/// Tier-2 high-collision English words that require a stronger English context
/// (`english_context_streak >= 2`, i.e., 2+ consecutive English words before them).
/// MUST remain strictly sorted in ASCII lowercase order for binary search.
const TIER2_STRICT_WORDS: &[&str] = &["is"];

/// Common English context cue words (including words that pass through untransformed)
/// that increment `english_context_streak`.
/// Excludes common plain-ASCII Vietnamese words (`cho`, `trong`, `do`, `to`, `an`, `be`, `can`, etc.).
/// MUST remain strictly sorted in ASCII lowercase order for binary search.
const ENGLISH_CONTEXT_CUES: &[&str] = &[
    "about",
    "after",
    "also",
    "and",
    "app",
    "are",
    "been",
    "build",
    "but",
    "by",
    "call",
    "check",
    "code",
    "come",
    "copy",
    "data",
    "dev",
    "does",
    "done",
    "down",
    "each",
    "else",
    "end",
    "error",
    "even",
    "file",
    "find",
    "fix",
    "folder",
    "for",
    "from",
    "get",
    "git",
    "good",
    "had",
    "has",
    "have",
    "hello",
    "help",
    "here",
    "high",
    "home",
    "how",
    "into",
    "its",
    "just",
    "keep",
    "key",
    "know",
    "let",
    "like",
    "line",
    "link",
    "log",
    "long",
    "look",
    "made",
    "main",
    "make",
    "menu",
    "mode",
    "more",
    "move",
    "name",
    "need",
    "new",
    "next",
    "node",
    "not",
    "now",
    "null",
    "of",
    "off",
    "one",
    "only",
    "open",
    "or",
    "other",
    "our",
    "out",
    "over",
    "page",
    "part",
    "path",
    "ping",
    "plan",
    "play",
    "please",
    "port",
    "pull",
    "push",
    "put",
    "read",
    "real",
    "release",
    "repo",
    "run",
    "same",
    "save",
    "scan",
    "see",
    "send",
    "server",
    "set",
    "she",
    "show",
    "side",
    "some",
    "sort",
    "step",
    "stop",
    "such",
    "sync",
    "take",
    "task",
    "team",
    "tell",
    "that",
    "the",
    "them",
    "then",
    "there",
    "they",
    "this",
    "time",
    "todo",
    "tool",
    "turn",
    "two",
    "type",
    "unit",
    "up",
    "use",
    "user",
    "very",
    "want",
    "way",
    "we",
    "well",
    "what",
    "when",
    "where",
    "which",
    "who",
    "why",
    "will",
    "windows",
    "with",
    "word",
    "work",
    "world",
    "year",
    "you",
    "your",
];

#[inline]
fn to_ascii_lower_buf(raw_keys: &[char], out: &mut [u8; 32]) -> Option<usize> {
    if raw_keys.is_empty() || raw_keys.len() > 32 {
        return None;
    }
    for (i, &ch) in raw_keys.iter().enumerate() {
        if !ch.is_ascii() {
            return None;
        }
        out[i] = (ch as u8).to_ascii_lowercase();
    }
    Some(raw_keys.len())
}

#[inline]
fn contains_sorted(list: &[&str], word: &str) -> bool {
    list.binary_search(&word).is_ok()
}

/// Checks strict Vietnamese final-syllable phonotactics (evaluated at word boundary).
/// Zero heap allocations.
pub fn is_valid_final_vietnamese_syllable(chars: &[VChar]) -> bool {
    if !is_valid_vietnamese_syllable(chars) {
        return false;
    }
    if chars.is_empty() {
        return true;
    }

    let parts = segment_syllable(chars);
    let vowels = parts.vowels();
    if vowels.is_empty() {
        return true;
    }

    let mut onset_buf = [0u8; 8];
    for (i, c) in chars[..parts.onset_end].iter().enumerate() {
        onset_buf[i] = c.base as u8;
    }
    let onset = &onset_buf[..parts.onset_end];

    let coda_len = chars.len() - parts.coda_start;
    let mut coda_buf = [0u8; 8];
    for (i, c) in chars[parts.coda_start..].iter().enumerate() {
        coda_buf[i] = c.base as u8;
    }
    let coda = &coda_buf[..coda_len];

    // 1. Stopped codas (`c`, `ch`, `p`, `t`) MUST carry Tone::Acute or Tone::Dot (never Tone::None).
    if matches!(coda, b"c" | b"ch" | b"p" | b"t") {
        let has_stopped_tone = vowels
            .iter()
            .any(|&vi| matches!(chars[vi].tone, Tone::Acute | Tone::Dot));
        if !has_stopped_tone {
            return false;
        }
    }

    // 2. Vietnamese `c`/`k`/`g`/`gh`/`ng`/`ngh` onset-vowel spelling constraints.
    let first_v = chars[vowels[0]].base;
    match onset {
        b"c" if matches!(first_v, 'e' | 'i' | 'y') => return false,
        b"k" if !matches!(first_v, 'e' | 'i' | 'y') => return false,
        b"g" if first_v == 'e' => return false,
        b"ng" if matches!(first_v, 'e' | 'i' | 'y') => return false,
        b"gh" | b"ngh" if !matches!(first_v, 'e' | 'i') => return false,
        _ => {}
    }

    // 3. Vowel modifier & cluster validity rules.
    for &vi in vowels {
        let vc = chars[vi];
        if matches!(vc.base, 'i' | 'y') && vc.modifier != VowelMod::None {
            return false;
        }
    }

    for w in vowels.windows(2) {
        let a = chars[w[0]];
        let b = chars[w[1]];
        match (a.base, b.base) {
            // `ie`, `ye`, `ue` MUST have Circumflex on `e` (`iê`, `yê`, `uê`), never plain `e`
            ('i', 'e') | ('y', 'e') | ('u', 'e') => {
                if a.modifier != VowelMod::None || b.modifier != VowelMod::Circumflex {
                    return false;
                }
            }
            // `uo` MUST be `uô`, `ươ`, or `uơ` (`thuở`, `huơ`), never plain `uo`
            ('u', 'o') => {
                let valid_uo = (a.modifier == VowelMod::None && b.modifier == VowelMod::Circumflex)
                    || (a.modifier == VowelMod::Horn && b.modifier == VowelMod::Horn)
                    || (a.modifier == VowelMod::None && b.modifier == VowelMod::Horn);
                if !valid_uo {
                    return false;
                }
            }
            // `o` in `oa`/`oe` must be plain; `a` in `oa` can be None or Breve (`oă`), `e` in `oe` must be None
            ('o', 'a') => {
                if a.modifier != VowelMod::None
                    || !matches!(b.modifier, VowelMod::None | VowelMod::Breve)
                {
                    return false;
                }
            }
            ('o', 'e') => {
                if a.modifier != VowelMod::None || b.modifier != VowelMod::None {
                    return false;
                }
            }
            // `ua`: either `ưa` (`a` = None), `uâ` (`u` = None, `a` = Circumflex), or plain `ua`
            ('u', 'a') => {
                let valid_ua = (a.modifier == VowelMod::Horn && b.modifier == VowelMod::None)
                    || (a.modifier == VowelMod::None
                        && matches!(b.modifier, VowelMod::None | VowelMod::Circumflex));
                if !valid_ua {
                    return false;
                }
            }
            // `uy` must have plain `u` (`u` cannot have Horn)
            ('u', 'y') => {
                if a.modifier != VowelMod::None {
                    return false;
                }
            }
            _ => {}
        }
    }

    // `ư` cannot precede `ay`/`ai`/`ao` (`ưay` from English `way` is invalid)
    if vowels.len() == 3
        && chars[vowels[0]].base == 'u'
        && chars[vowels[0]].modifier == VowelMod::Horn
        && chars[vowels[1]].base == 'a'
    {
        return false;
    }

    // 4. `ă` requires a coda; `â` requires a coda or glide (`u`/`y`).
    if coda_len == 0 {
        for &vi in vowels {
            if chars[vi].base == 'a' && chars[vi].modifier == VowelMod::Breve {
                return false;
            }
        }
        let last_v = chars[vowels[vowels.len() - 1]];
        if last_v.base == 'a' && last_v.modifier == VowelMod::Circumflex {
            return false;
        }
    } else {
        // With a consonant coda, only specific 2-vowel and 3-vowel nuclei are valid in Vietnamese
        if vowels.len() == 2 {
            let v0 = chars[vowels[0]];
            let v1 = chars[vowels[1]];
            let valid_closed_2 = matches!(
                (v0.base, v1.base),
                ('i', 'e') | ('y', 'e') | ('u', 'o') | ('o', 'a') | ('o', 'e') | ('u', 'y')
            ) || (v0.base == 'u'
                && v0.modifier == VowelMod::None
                && v1.base == 'a'
                && v1.modifier == VowelMod::Circumflex);
            if !valid_closed_2 {
                return false;
            }
        } else if vowels.len() == 3 {
            let v0 = chars[vowels[0]].base;
            let v1 = chars[vowels[1]].base;
            let v2 = chars[vowels[2]];
            if !(v0 == 'u' && v1 == 'y' && v2.base == 'e' && v2.modifier == VowelMod::Circumflex) {
                return false;
            }
        }
    }

    true
}

/// Returns `true` if a transformed word at word boundary is likely an English word
/// that should be restored to `raw_keys`. Zero heap allocations.
pub fn is_likely_english_word(
    raw_keys: &[char],
    chars: &[VChar],
    english_context_streak: u8,
) -> bool {
    // 1. Strict Vietnamese final-syllable phonotactics
    if !is_valid_final_vietnamese_syllable(chars) {
        return true;
    }

    // 2. Bare `p` onset (not `ph`) on a transformed word -> English (`post`, `peer`, `pure`, ...)
    let parts = segment_syllable(chars);
    if parts.onset_end == 1 && chars[0].base == 'p' {
        return true;
    }

    // 3. Dictionary checks on stack lowercase buffer
    let mut lower_buf = [0u8; 32];
    let Some(len) = to_ascii_lower_buf(raw_keys, &mut lower_buf) else {
        return false;
    };
    let Ok(word) = core::str::from_utf8(&lower_buf[..len]) else {
        return false;
    };

    if contains_sorted(TIER1_ENGLISH_WORDS, word) {
        return true;
    }

    if english_context_streak >= 1 && contains_sorted(TIER2_AMBIGUOUS_WORDS, word) {
        return true;
    }

    if english_context_streak >= 2 && contains_sorted(TIER2_STRICT_WORDS, word) {
        return true;
    }

    false
}

/// Evaluates a word at word boundary to decide whether to restore English and how to update
/// `english_context_streak`. Zero heap allocations.
pub fn evaluate_word_boundary(
    raw_keys: &[char],
    chars: &[VChar],
    was_transformed: bool,
    english_context_streak: u8,
) -> BoundaryDecision {
    if was_transformed {
        if is_likely_english_word(raw_keys, chars, english_context_streak) {
            return BoundaryDecision::RestoreEnglish;
        }
        return BoundaryDecision::VietnameseWithDiacritics;
    }

    // Untransformed (or already auto-restored mid-word): check if clearly English
    let has_alpha = raw_keys.iter().any(|c| c.is_ascii_alphabetic());
    if !has_alpha {
        return BoundaryDecision::Neutral;
    }

    // Any invalid Vietnamese letter (`f`, `j`, `w`, `z`) or failed Vietnamese syllable
    if !is_valid_final_vietnamese_syllable(chars) {
        return BoundaryDecision::KeepEnglish;
    }

    let mut lower_buf = [0u8; 32];
    if let Some(len) = to_ascii_lower_buf(raw_keys, &mut lower_buf) {
        if let Ok(word) = core::str::from_utf8(&lower_buf[..len]) {
            if contains_sorted(ENGLISH_CONTEXT_CUES, word) {
                return BoundaryDecision::KeepEnglish;
            }
        }
    }

    BoundaryDecision::Neutral
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_strictly_sorted(list: &[&str], name: &str) {
        for w in list.windows(2) {
            assert!(
                w[0] < w[1],
                "{name} is not strictly sorted: `{}` >= `{}`",
                w[0],
                w[1]
            );
        }
    }

    #[test]
    fn static_word_lists_are_strictly_sorted() {
        assert_strictly_sorted(TIER1_ENGLISH_WORDS, "TIER1_ENGLISH_WORDS");
        assert_strictly_sorted(TIER2_AMBIGUOUS_WORDS, "TIER2_AMBIGUOUS_WORDS");
        assert_strictly_sorted(TIER2_STRICT_WORDS, "TIER2_STRICT_WORDS");
        assert_strictly_sorted(ENGLISH_CONTEXT_CUES, "ENGLISH_CONTEXT_CUES");
    }
}
