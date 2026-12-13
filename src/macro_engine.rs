use crate::config::MacroEntry;

/// Expands `word` if it matches a macro entry (case-insensitive match on key),
/// preserving ALL CAPS or Title Case from the typed word.
pub fn expand_macro(word: &str, macros: &[MacroEntry]) -> Option<String> {
    if word.is_empty() || macros.is_empty() {
        return None;
    }
    let word_lower = word.to_lowercase();
    for entry in macros {
        if entry.key.is_empty() {
            continue;
        }
        if entry.key.to_lowercase() == word_lower {
            return Some(apply_case(word, &entry.value));
        }
    }
    None
}

fn apply_case(typed: &str, template: &str) -> String {
    let mut typed_chars = typed.chars();
    let Some(first_typed) = typed_chars.next() else {
        return template.to_string();
    };

    let has_alpha = typed.chars().any(|c| c.is_alphabetic());
    let all_upper = has_alpha && typed.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
    if all_upper && typed.chars().count() > 1 {
        return template.to_uppercase();
    }

    if first_typed.is_uppercase() && typed_chars.all(|c| !c.is_uppercase()) {
        let mut tpl_chars = template.chars();
        if let Some(first_tpl) = tpl_chars.next() {
            let mut out: String = first_tpl.to_uppercase().collect();
            out.push_str(tpl_chars.as_str());
            return out;
        }
    }

    template.to_string()
}
