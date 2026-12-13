use crate::config::{InputMethod, MacroEntry, ToneStyle};
use crate::engine::syllable::{
    find_tone_index, has_valid_onset_prefix, is_valid_vietnamese_syllable, segment_syllable, VChar,
};
use crate::engine::tables::{Tone, VowelMod};
use crate::macro_engine::expand_macro;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineAction {
    PassThrough,
    Replace { backspaces: usize, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransformKind {
    Stroke,
    Circumflex(char),
    HornOrBreve,
    StandaloneW(usize),
    Tone(Tone),
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub input_method: InputMethod,
    pub tone_style: ToneStyle,
    pub spell_check: bool,
    pub auto_restore_english: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            input_method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            spell_check: true,
            auto_restore_english: true,
        }
    }
}

pub struct VietnameseEngine {
    pub config: EngineConfig,
    chars: Vec<VChar>,
    raw_keys: Vec<char>,
    displayed: Vec<char>,
    raw_mode: bool,
    current_tone: Tone,
    standalone_w_idx: Option<usize>,
    last_transform: Option<TransformKind>,
}

impl VietnameseEngine {
    pub fn new(config: EngineConfig) -> Self {
        Self {
            config,
            chars: Vec::with_capacity(32),
            raw_keys: Vec::with_capacity(32),
            displayed: Vec::with_capacity(32),
            raw_mode: false,
            current_tone: Tone::None,
            standalone_w_idx: None,
            last_transform: None,
        }
    }

    pub fn update_config(&mut self, config: EngineConfig) {
        self.config = config;
    }

    pub fn reset(&mut self) {
        self.chars.clear();
        self.raw_keys.clear();
        self.displayed.clear();
        self.raw_mode = false;
        self.current_tone = Tone::None;
        self.standalone_w_idx = None;
        self.last_transform = None;
    }

    pub fn current_word(&self) -> String {
        self.displayed.iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.displayed.is_empty()
    }

    /// Handles a word-boundary character (space, Enter, punctuation).
    /// Returns `Some(EngineAction::Replace { .. })` when a macro expands; always resets buffer.
    pub fn feed_word_boundary(
        &mut self,
        boundary_char: Option<char>,
        macros: &[MacroEntry],
        macro_enabled: bool,
    ) -> Option<EngineAction> {
        let action = if macro_enabled && !self.displayed.is_empty() {
            let word: String = self.displayed.iter().collect();
            expand_macro(&word, macros).map(|expanded| {
                let mut text = expanded;
                if let Some(bc) = boundary_char {
                    text.push(bc);
                }
                EngineAction::Replace {
                    backspaces: self.displayed.len(),
                    text,
                }
            })
        } else {
            None
        };
        self.reset();
        action
    }

    pub fn feed_backspace(&mut self) {
        if self.chars.is_empty() {
            self.reset();
            return;
        }
        let removed_idx = self.chars.len() - 1;
        self.chars.pop();
        self.displayed.pop();
        if !self.raw_keys.is_empty() {
            self.raw_keys.pop();
        }
        if self.standalone_w_idx == Some(removed_idx) {
            self.standalone_w_idx = None;
        }
        if self.chars.is_empty() {
            self.reset();
            return;
        }
        self.current_tone = self
            .chars
            .iter()
            .map(|c| c.tone)
            .find(|&t| t != Tone::None)
            .unwrap_or(Tone::None);
        self.last_transform = None;
    }

    pub fn feed_char(&mut self, ch: char) -> EngineAction {
        self.raw_keys.push(ch);

        if self.raw_mode {
            self.chars.push(VChar::plain(ch));
            return self.compute_diff_and_commit(ch);
        }

        // Prevent infinite words from growing unboundedly
        if self.chars.len() >= 24 {
            self.chars.push(VChar::plain(ch));
            return self.compute_diff_and_commit(ch);
        }

        let lower = ch.to_ascii_lowercase();
        let onset_ok = !self.config.spell_check || has_valid_onset_prefix(&self.chars);

        if onset_ok {
            if let Some(action) = self.try_transform(ch, lower) {
                return action;
            }
        }

        // Literal character append
        self.chars.push(VChar::plain(ch));
        self.last_transform = None;

        if self.current_tone != Tone::None {
            self.reposition_tone();
        }

        // Check English auto-restore if a transformation had already occurred in this word
        if self.config.spell_check && self.config.auto_restore_english && self.was_transformed() {
            if !is_valid_vietnamese_syllable(&self.chars) {
                self.restore_raw_word();
            }
        }

        self.compute_diff_and_commit(ch)
    }

    fn try_transform(&mut self, ch: char, lower: char) -> Option<EngineAction> {
        match self.config.input_method {
            InputMethod::Telex => self.try_telex(ch, lower, true),
            InputMethod::SimpleTelex => self.try_telex(ch, lower, false),
            InputMethod::Vni => self.try_vni(ch, lower),
        }
    }

    fn try_telex(&mut self, ch: char, lower: char, allow_standalone_w: bool) -> Option<EngineAction> {
        // 1. Stroke: 'd' -> 'đ'
        if lower == 'd' {
            if let Some(res) = self.apply_stroke(ch) {
                return Some(res);
            }
        }

        // 2. Circumflex: 'a', 'e', 'o'
        if matches!(lower, 'a' | 'e' | 'o') {
            if let Some(res) = self.apply_circumflex(ch, lower) {
                return Some(res);
            }
        }

        // 3. Horn / Breve: 'w'
        if lower == 'w' {
            if let Some(res) = self.apply_horn_or_breve(ch, allow_standalone_w) {
                return Some(res);
            }
        }

        // 4. Tone: s, f, r, x, j, z
        if let Some(tone) = telex_tone(lower) {
            if let Some(res) = self.apply_tone(ch, tone) {
                return Some(res);
            }
        }

        None
    }

    fn try_vni(&mut self, ch: char, lower: char) -> Option<EngineAction> {
        match lower {
            '9' => self.apply_stroke(ch),
            '6' => self.apply_circumflex_any(ch),
            '7' => self.apply_vni_horn(ch),
            '8' => self.apply_vni_breve(ch),
            '1' => self.apply_tone(ch, Tone::Acute),
            '2' => self.apply_tone(ch, Tone::Grave),
            '3' => self.apply_tone(ch, Tone::Hook),
            '4' => self.apply_tone(ch, Tone::Tilde),
            '5' => self.apply_tone(ch, Tone::Dot),
            '0' => self.apply_tone(ch, Tone::None),
            _ => None,
        }
    }

    fn apply_stroke(&mut self, ch: char) -> Option<EngineAction> {
        let target_idx = if self.config.spell_check {
            if self.chars.first().map(|c| c.base) == Some('d') {
                Some(0)
            } else {
                None
            }
        } else {
            self.chars.iter().rposition(|c| c.base == 'd')
        }?;

        if self.chars[target_idx].modifier == VowelMod::Stroke {
            self.chars[target_idx].modifier = VowelMod::None;
            self.chars.push(VChar::plain(ch));
            self.raw_mode = true;
            self.last_transform = None;
            return Some(self.compute_diff_and_commit(ch));
        }

        self.chars[target_idx].modifier = VowelMod::Stroke;
        self.last_transform = Some(TransformKind::Stroke);
        Some(self.compute_diff_and_commit(ch))
    }

    fn apply_circumflex(&mut self, ch: char, target_base: char) -> Option<EngineAction> {
        let parts = segment_syllable(&self.chars);
        let idx = parts
            .vowel_indices
            .iter()
            .rev()
            .copied()
            .find(|&i| self.chars[i].base == target_base)?;

        if self.chars[idx].modifier == VowelMod::Circumflex {
            self.chars[idx].modifier = VowelMod::None;
            self.chars.push(VChar::plain(ch));
            self.raw_mode = true;
            self.last_transform = None;
            self.reposition_tone();
            return Some(self.compute_diff_and_commit(ch));
        }

        self.chars[idx].modifier = VowelMod::Circumflex;
        self.last_transform = Some(TransformKind::Circumflex(target_base));
        self.reposition_tone();
        Some(self.compute_diff_and_commit(ch))
    }

    fn apply_circumflex_any(&mut self, ch: char) -> Option<EngineAction> {
        let parts = segment_syllable(&self.chars);
        let idx = parts
            .vowel_indices
            .iter()
            .rev()
            .copied()
            .find(|&i| matches!(self.chars[i].base, 'a' | 'e' | 'o'))?;

        if self.chars[idx].modifier == VowelMod::Circumflex {
            self.chars[idx].modifier = VowelMod::None;
            self.chars.push(VChar::plain(ch));
            self.raw_mode = true;
            self.last_transform = None;
            self.reposition_tone();
            return Some(self.compute_diff_and_commit(ch));
        }

        self.chars[idx].modifier = VowelMod::Circumflex;
        self.last_transform = Some(TransformKind::Circumflex(self.chars[idx].base));
        self.reposition_tone();
        Some(self.compute_diff_and_commit(ch))
    }

    fn apply_horn_or_breve(&mut self, ch: char, allow_standalone_w: bool) -> Option<EngineAction> {
        let parts = segment_syllable(&self.chars);
        let vowels = &parts.vowel_indices;

        // 1. Check adjacent `uo` pair in nucleus
        for w in vowels.windows(2) {
            let i0 = w[0];
            let i1 = w[1];
            if self.chars[i0].base == 'u' && self.chars[i1].base == 'o' {
                match (self.chars[i0].modifier, self.chars[i1].modifier) {
                    (VowelMod::Horn, VowelMod::Horn) => {
                        self.chars[i0].modifier = VowelMod::None;
                        self.chars[i1].modifier = VowelMod::None;
                        self.chars.push(VChar::plain(ch));
                        self.raw_mode = true;
                        self.last_transform = None;
                        self.reposition_tone();
                        return Some(self.compute_diff_and_commit(ch));
                    }
                    _ => {
                        self.chars[i0].modifier = VowelMod::Horn;
                        self.chars[i1].modifier = VowelMod::Horn;
                        self.last_transform = Some(TransformKind::HornOrBreve);
                        self.reposition_tone();
                        return Some(self.compute_diff_and_commit(ch));
                    }
                }
            }
        }

        // 2. Check `oa` pair -> `oă` (`hoặc`, `xoắn`)
        for w in vowels.windows(2) {
            let i0 = w[0];
            let i1 = w[1];
            if self.chars[i0].base == 'o' && self.chars[i1].base == 'a' {
                if self.chars[i1].modifier == VowelMod::Breve {
                    self.chars[i1].modifier = VowelMod::None;
                    self.chars.push(VChar::plain(ch));
                    self.raw_mode = true;
                    self.last_transform = None;
                } else {
                    self.chars[i1].modifier = VowelMod::Breve;
                    self.last_transform = Some(TransformKind::HornOrBreve);
                }
                self.reposition_tone();
                return Some(self.compute_diff_and_commit(ch));
            }
        }

        // 3. Check `ua` pair -> `ưa` (`mưa`, `cửa`), note `qu` is already in onset
        for w in vowels.windows(2) {
            let i0 = w[0];
            let i1 = w[1];
            if self.chars[i0].base == 'u' && self.chars[i1].base == 'a' {
                if self.chars[i0].modifier == VowelMod::Horn {
                    self.chars[i0].modifier = VowelMod::None;
                    self.chars.push(VChar::plain(ch));
                    self.raw_mode = true;
                    self.last_transform = None;
                } else {
                    self.chars[i0].modifier = VowelMod::Horn;
                    self.last_transform = Some(TransformKind::HornOrBreve);
                }
                self.reposition_tone();
                return Some(self.compute_diff_and_commit(ch));
            }
        }

        // 4. Nearest `{a, o, u}` in nucleus
        if let Some(&idx) = vowels
            .iter()
            .rev()
            .find(|&&i| matches!(self.chars[i].base, 'a' | 'o' | 'u'))
        {
            let target_mod = if self.chars[idx].base == 'a' {
                VowelMod::Breve
            } else {
                VowelMod::Horn
            };

            if self.chars[idx].modifier == target_mod {
                // If this `ư` came from standalone `w`, restore literal `'w'` instead of `'u' + 'w'`
                if self.standalone_w_idx == Some(idx) {
                    let was_upper = self.chars[idx].upper;
                    self.chars[idx] = VChar {
                        base: 'w',
                        upper: was_upper,
                        modifier: VowelMod::None,
                        tone: Tone::None,
                    };
                    self.standalone_w_idx = None;
                    self.current_tone = self
                        .chars
                        .iter()
                        .map(|c| c.tone)
                        .find(|&t| t != Tone::None)
                        .unwrap_or(Tone::None);
                    self.raw_mode = true;
                    self.last_transform = None;
                    return Some(self.compute_diff_and_commit(ch));
                }

                self.chars[idx].modifier = VowelMod::None;
                self.chars.push(VChar::plain(ch));
                self.raw_mode = true;
                self.last_transform = None;
                self.reposition_tone();
                return Some(self.compute_diff_and_commit(ch));
            }

            self.chars[idx].modifier = target_mod;
            self.last_transform = Some(TransformKind::HornOrBreve);
            self.reposition_tone();
            return Some(self.compute_diff_and_commit(ch));
        }

        // 5. Standalone `w` -> `ư` (full Telex only, when no vowels exist yet)
        if allow_standalone_w && vowels.is_empty() {
            let onset: String = self.chars.iter().map(|c| c.base).collect();
            if onset != "q" {
                let new_idx = self.chars.len();
                self.chars.push(VChar {
                    base: 'u',
                    upper: ch.is_ascii_uppercase(),
                    modifier: VowelMod::Horn,
                    tone: Tone::None,
                });
                self.standalone_w_idx = Some(new_idx);
                self.last_transform = Some(TransformKind::StandaloneW(new_idx));
                return Some(self.compute_diff_and_commit(ch));
            }
        }

        None
    }

    fn apply_vni_horn(&mut self, ch: char) -> Option<EngineAction> {
        let parts = segment_syllable(&self.chars);
        let vowels = &parts.vowel_indices;

        // Check `uo` pair -> `ươ`
        for w in vowels.windows(2) {
            let i0 = w[0];
            let i1 = w[1];
            if self.chars[i0].base == 'u' && self.chars[i1].base == 'o' {
                if self.chars[i0].modifier == VowelMod::Horn
                    && self.chars[i1].modifier == VowelMod::Horn
                {
                    self.chars[i0].modifier = VowelMod::None;
                    self.chars[i1].modifier = VowelMod::None;
                    self.chars.push(VChar::plain(ch));
                    self.raw_mode = true;
                    self.last_transform = None;
                } else {
                    self.chars[i0].modifier = VowelMod::Horn;
                    self.chars[i1].modifier = VowelMod::Horn;
                    self.last_transform = Some(TransformKind::HornOrBreve);
                }
                self.reposition_tone();
                return Some(self.compute_diff_and_commit(ch));
            }
        }

        // Check `ua` -> `ưa`
        for w in vowels.windows(2) {
            let i0 = w[0];
            let i1 = w[1];
            if self.chars[i0].base == 'u' && self.chars[i1].base == 'a' {
                if self.chars[i0].modifier == VowelMod::Horn {
                    self.chars[i0].modifier = VowelMod::None;
                    self.chars.push(VChar::plain(ch));
                    self.raw_mode = true;
                    self.last_transform = None;
                } else {
                    self.chars[i0].modifier = VowelMod::Horn;
                    self.last_transform = Some(TransformKind::HornOrBreve);
                }
                self.reposition_tone();
                return Some(self.compute_diff_and_commit(ch));
            }
        }

        let idx = vowels
            .iter()
            .rev()
            .copied()
            .find(|&i| matches!(self.chars[i].base, 'o' | 'u'))?;

        if self.chars[idx].modifier == VowelMod::Horn {
            self.chars[idx].modifier = VowelMod::None;
            self.chars.push(VChar::plain(ch));
            self.raw_mode = true;
            self.last_transform = None;
        } else {
            self.chars[idx].modifier = VowelMod::Horn;
            self.last_transform = Some(TransformKind::HornOrBreve);
        }
        self.reposition_tone();
        Some(self.compute_diff_and_commit(ch))
    }

    fn apply_vni_breve(&mut self, ch: char) -> Option<EngineAction> {
        let parts = segment_syllable(&self.chars);
        let idx = parts
            .vowel_indices
            .iter()
            .rev()
            .copied()
            .find(|&i| self.chars[i].base == 'a')?;

        if self.chars[idx].modifier == VowelMod::Breve {
            self.chars[idx].modifier = VowelMod::None;
            self.chars.push(VChar::plain(ch));
            self.raw_mode = true;
            self.last_transform = None;
        } else {
            self.chars[idx].modifier = VowelMod::Breve;
            self.last_transform = Some(TransformKind::HornOrBreve);
        }
        self.reposition_tone();
        Some(self.compute_diff_and_commit(ch))
    }

    fn apply_tone(&mut self, ch: char, tone: Tone) -> Option<EngineAction> {
        let tone_idx = find_tone_index(&self.chars, self.config.tone_style)?;

        // `z` or `0` removes tone if one exists; otherwise stays literal
        if tone == Tone::None {
            if self.current_tone != Tone::None {
                self.clear_all_tones();
                self.current_tone = Tone::None;
                self.last_transform = None;
                return Some(self.compute_diff_and_commit(ch));
            }
            return None;
        }

        // Repeating the exact same tone key undoes the tone and exits Vietnamese mode for this word
        if self.current_tone == tone {
            self.clear_all_tones();
            self.current_tone = Tone::None;
            self.chars.push(VChar::plain(ch));
            self.raw_mode = true;
            self.last_transform = None;
            return Some(self.compute_diff_and_commit(ch));
        }

        // If a tone was already applied earlier and literal characters were typed after it,
        // another tone key indicates an English word (e.g. `u-s-e-r`) -> restore raw ASCII.
        if self.current_tone != Tone::None
            && !matches!(self.last_transform, Some(TransformKind::Tone(_)))
            && self.config.spell_check
            && self.config.auto_restore_english
        {
            self.restore_raw_word();
            return Some(self.compute_diff_and_commit(ch));
        }

        self.clear_all_tones();
        self.chars[tone_idx].tone = tone;
        self.current_tone = tone;
        self.last_transform = Some(TransformKind::Tone(tone));

        // If stopped coda is already present and tone is incompatible, restore English
        if self.config.spell_check && self.config.auto_restore_english {
            if !is_valid_vietnamese_syllable(&self.chars) {
                self.restore_raw_word();
            }
        }

        Some(self.compute_diff_and_commit(ch))
    }

    fn clear_all_tones(&mut self) {
        for c in &mut self.chars {
            c.tone = Tone::None;
        }
    }

    fn reposition_tone(&mut self) {
        if self.current_tone == Tone::None {
            return;
        }
        self.clear_all_tones();
        if let Some(idx) = find_tone_index(&self.chars, self.config.tone_style) {
            self.chars[idx].tone = self.current_tone;
        }
    }

    fn was_transformed(&self) -> bool {
        if self.chars.len() != self.raw_keys.len() {
            return true;
        }
        for (vc, &raw) in self.chars.iter().zip(self.raw_keys.iter()) {
            if vc.to_char() != raw {
                return true;
            }
        }
        false
    }

    fn restore_raw_word(&mut self) {
        self.chars = self.raw_keys.iter().map(|&c| VChar::plain(c)).collect();
        self.current_tone = Tone::None;
        self.standalone_w_idx = None;
        self.raw_mode = true;
        self.last_transform = None;
    }

    fn compute_diff_and_commit(&mut self, original_ch: char) -> EngineAction {
        let new_rendered: Vec<char> = self.chars.iter().map(|c| c.to_char()).collect();
        let common = self
            .displayed
            .iter()
            .zip(new_rendered.iter())
            .take_while(|(a, b)| a == b)
            .count();

        let backspaces = self.displayed.len() - common;
        let insert: String = new_rendered[common..].iter().collect();

        // Fast path: nothing on screen changed except appending `original_ch`
        if backspaces == 0 && insert.chars().count() == 1 && insert.chars().next() == Some(original_ch) {
            self.displayed = new_rendered;
            return EngineAction::PassThrough;
        }

        self.displayed = new_rendered;
        EngineAction::Replace {
            backspaces,
            text: insert,
        }
    }
}

fn telex_tone(lower: char) -> Option<Tone> {
    match lower {
        's' => Some(Tone::Acute),
        'f' => Some(Tone::Grave),
        'r' => Some(Tone::Hook),
        'x' => Some(Tone::Tilde),
        'j' => Some(Tone::Dot),
        'z' => Some(Tone::None),
        _ => None,
    }
}
