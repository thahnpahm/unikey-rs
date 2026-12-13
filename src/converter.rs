use crate::engine::tables::strip_diacritics;

/// Removes all Vietnamese diacritics and converts `đ`/`Đ` to `d`/`D`.
pub fn remove_diacritics(input: &str) -> String {
    strip_diacritics(input)
}

/// Converts text to uppercase (Unicode-aware for Vietnamese).
pub fn to_uppercase_vn(input: &str) -> String {
    input.to_uppercase()
}

/// Converts text to lowercase (Unicode-aware for Vietnamese).
pub fn to_lowercase_vn(input: &str) -> String {
    input.to_lowercase()
}

/// Converts TCVN3 (ABC 1-byte) encoded text into Unicode.
/// Note: TCVN3 shares lowercase codes for `à/á/ả/ã/ạ` etc. with the 8-bit extended byte table.
pub fn tcvn3_to_unicode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch as u32 {
            0x00A1 => 'Ă',
            0x00A2 => 'Â',
            0x00A3 => 'Ê',
            0x00A4 => 'Ô',
            0x00A5 => 'Ơ',
            0x00A6 => 'Ư',
            0x00A7 => 'Đ',
            0x00A8 => 'ă',
            0x00A9 => 'â',
            0x00AA => 'ê',
            0x00AB => 'ô',
            0x00AC => 'ơ',
            0x00AD => 'ư',
            0x00AE => 'đ',
            0x00B5 => 'à',
            0x00B6 => 'ả',
            0x00B7 => 'ã',
            0x00B8 => 'á',
            0x00B9 => 'ạ',
            0x00BB => 'ằ',
            0x00BC => 'ẳ',
            0x00BD => 'ẵ',
            0x00BE => 'ắ',
            0x00C6 => 'ặ',
            0x00C7 => 'ầ',
            0x00C8 => 'ẩ',
            0x00C9 => 'ẫ',
            0x00CA => 'ấ',
            0x00CB => 'ậ',
            0x00CC => 'è',
            0x00CE => 'ẻ',
            0x00CF => 'ẽ',
            0x00D0 => 'é',
            0x00D1 => 'ẹ',
            0x00D2 => 'ề',
            0x00D3 => 'ể',
            0x00D4 => 'ễ',
            0x00D5 => 'ế',
            0x00D6 => 'ệ',
            0x00D7 => 'ì',
            0x00D8 => 'ỉ',
            0x00DC => 'ĩ',
            0x00DD => 'í',
            0x00DE => 'ị',
            0x00DF => 'ò',
            0x00E1 => 'ỏ',
            0x00E2 => 'õ',
            0x00E3 => 'ó',
            0x00E4 => 'ọ',
            0x00E5 => 'ồ',
            0x00E6 => 'ổ',
            0x00E7 => 'ỗ',
            0x00E8 => 'ố',
            0x00E9 => 'ộ',
            0x00EA => 'ờ',
            0x00EB => 'ở',
            0x00EC => 'ỡ',
            0x00ED => 'ớ',
            0x00EE => 'ợ',
            0x00EF => 'ù',
            0x00F1 => 'ủ',
            0x00F2 => 'ũ',
            0x00F3 => 'ú',
            0x00F4 => 'ụ',
            0x00F5 => 'ừ',
            0x00F6 => 'ử',
            0x00F7 => 'ữ',
            0x00F8 => 'ứ',
            0x00F9 => 'ự',
            0x00FA => 'ỳ',
            0x00FB => 'ỷ',
            0x00FC => 'ỹ',
            0x00FD => 'ý',
            0x00FE => 'ỵ',
            _ => ch,
        };
        out.push(mapped);
    }
    out
}

/// Converts VNI Windows encoded text into Unicode.
pub fn vni_windows_to_unicode(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < chars.len() {
        let c0 = chars[i];
        let c1 = chars.get(i + 1).copied();

        if let Some(next) = c1 {
            if let Some(combined) = vni_two_char_map(c0, next as u32) {
                out.push(combined);
                i += 2;
                continue;
            }
        }

        out.push(vni_single_char_map(c0).unwrap_or(c0));
        i += 1;
    }

    out
}

fn vni_single_char_map(c: char) -> Option<char> {
    match c as u32 {
        0x00D1 => Some('Đ'),
        0x00F1 => Some('đ'),
        0x00D4 => Some('Ơ'),
        0x00F4 => Some('ơ'),
        0x00D6 => Some('Ư'),
        0x00F6 => Some('ư'),
        0x00CC => Some('Ì'),
        0x00EC => Some('ì'),
        0x00CD => Some('Í'),
        0x00ED => Some('í'),
        0x00C8 => Some('Ỉ'),
        0x00E8 => Some('ỉ'),
        0x00D3 => Some('Ĩ'),
        0x00F3 => Some('ĩ'),
        0x00D2 => Some('Ị'),
        0x00F2 => Some('ị'),
        0x00CF => Some('Ỳ'),
        0x00EF => Some('ỳ'),
        0x00D9 => Some('Ý'),
        0x00F9 => Some('ý'),
        0x00DA => Some('Ỷ'),
        0x00FA => Some('ỷ'),
        0x00DB => Some('Ỹ'),
        0x00FB => Some('ỹ'),
        0x00CE => Some('Ỵ'),
        0x00EE => Some('ỵ'),
        _ => None,
    }
}

fn vni_two_char_map(base: char, mark: u32) -> Option<char> {
    match (base, mark) {
        // a / A
        ('a', 0x00F8) => Some('à'),
        ('a', 0x00F9) => Some('á'),
        ('a', 0x00FB) => Some('ả'),
        ('a', 0x00F5) => Some('ã'),
        ('a', 0x00EF) => Some('ạ'),
        ('a', 0x00E2) => Some('â'),
        ('a', 0x00E0) => Some('ầ'),
        ('a', 0x00E1) => Some('ấ'),
        ('a', 0x00E5) => Some('ẩ'),
        ('a', 0x00E3) => Some('ẫ'),
        ('a', 0x00E4) => Some('ậ'),
        ('a', 0x00EA) => Some('ă'),
        ('a', 0x00E8) => Some('ằ'),
        ('a', 0x00E9) => Some('ắ'),
        ('a', 0x00FA) => Some('ẳ'),
        ('a', 0x00FC) => Some('ẵ'),
        ('a', 0x00EB) => Some('ặ'),

        ('A', 0x00D8) => Some('À'),
        ('A', 0x00D9) => Some('Á'),
        ('A', 0x00DB) => Some('Ả'),
        ('A', 0x00D5) => Some('Ã'),
        ('A', 0x00CF) => Some('Ạ'),
        ('A', 0x00C2) => Some('Â'),
        ('A', 0x00C0) => Some('Ầ'),
        ('A', 0x00C1) => Some('Ấ'),
        ('A', 0x00C5) => Some('Ẩ'),
        ('A', 0x00C3) => Some('Ẫ'),
        ('A', 0x00C4) => Some('Ậ'),
        ('A', 0x00CA) => Some('Ă'),
        ('A', 0x00C8) => Some('Ằ'),
        ('A', 0x00C9) => Some('Ắ'),
        ('A', 0x00DA) => Some('Ẳ'),
        ('A', 0x00DC) => Some('Ẵ'),
        ('A', 0x00CB) => Some('Ặ'),

        // e / E
        ('e', 0x00F8) => Some('è'),
        ('e', 0x00F9) => Some('é'),
        ('e', 0x00FB) => Some('ẻ'),
        ('e', 0x00F5) => Some('ẽ'),
        ('e', 0x00EF) => Some('ẹ'),
        ('e', 0x00E2) => Some('ê'),
        ('e', 0x00E0) => Some('ề'),
        ('e', 0x00E1) => Some('ế'),
        ('e', 0x00E5) => Some('ể'),
        ('e', 0x00E3) => Some('ễ'),
        ('e', 0x00E4) => Some('ệ'),

        ('E', 0x00D8) => Some('È'),
        ('E', 0x00D9) => Some('É'),
        ('E', 0x00DB) => Some('Ẻ'),
        ('E', 0x00D5) => Some('Ẽ'),
        ('E', 0x00CF) => Some('Ẹ'),
        ('E', 0x00C2) => Some('Ê'),
        ('E', 0x00C0) => Some('Ề'),
        ('E', 0x00C1) => Some('Ế'),
        ('E', 0x00C5) => Some('Ể'),
        ('E', 0x00C3) => Some('Ễ'),
        ('E', 0x00C4) => Some('Ệ'),

        // o / O
        ('o', 0x00F8) => Some('ò'),
        ('o', 0x00F9) => Some('ó'),
        ('o', 0x00FB) => Some('ỏ'),
        ('o', 0x00F5) => Some('õ'),
        ('o', 0x00EF) => Some('ọ'),
        ('o', 0x00E2) => Some('ô'),
        ('o', 0x00E0) => Some('ồ'),
        ('o', 0x00E1) => Some('ố'),
        ('o', 0x00E5) => Some('ổ'),
        ('o', 0x00E3) => Some('ỗ'),
        ('o', 0x00E4) => Some('ộ'),

        ('O', 0x00D8) => Some('Ò'),
        ('O', 0x00D9) => Some('Ó'),
        ('O', 0x00DB) => Some('Ỏ'),
        ('O', 0x00D5) => Some('Õ'),
        ('O', 0x00CF) => Some('Ọ'),
        ('O', 0x00C2) => Some('Ô'),
        ('O', 0x00C0) => Some('Ồ'),
        ('O', 0x00C1) => Some('Ố'),
        ('O', 0x00C5) => Some('Ổ'),
        ('O', 0x00C3) => Some('Ỗ'),
        ('O', 0x00C4) => Some('Ộ'),

        // ơ / Ơ (base 0xF4 / 0xD4 followed by tone mark)
        ('\u{00F4}', 0x00F8) => Some('ờ'),
        ('\u{00F4}', 0x00F9) => Some('ớ'),
        ('\u{00F4}', 0x00FB) => Some('ở'),
        ('\u{00F4}', 0x00F5) => Some('ỡ'),
        ('\u{00F4}', 0x00EF) => Some('ợ'),

        ('\u{00D4}', 0x00D8) => Some('Ờ'),
        ('\u{00D4}', 0x00D9) => Some('Ớ'),
        ('\u{00D4}', 0x00DB) => Some('Ở'),
        ('\u{00D4}', 0x00D5) => Some('Ỡ'),
        ('\u{00D4}', 0x00CF) => Some('Ợ'),

        // u / U
        ('u', 0x00F8) => Some('ù'),
        ('u', 0x00F9) => Some('ú'),
        ('u', 0x00FB) => Some('ủ'),
        ('u', 0x00F5) => Some('ũ'),
        ('u', 0x00EF) => Some('ụ'),

        ('U', 0x00D8) => Some('Ù'),
        ('U', 0x00D9) => Some('Ú'),
        ('U', 0x00DB) => Some('Ủ'),
        ('U', 0x00D5) => Some('Ũ'),
        ('U', 0x00CF) => Some('Ụ'),

        // ư / Ư (base 0xF6 / 0xD6 followed by tone mark)
        ('\u{00F6}', 0x00F8) => Some('ừ'),
        ('\u{00F6}', 0x00F9) => Some('ứ'),
        ('\u{00F6}', 0x00FB) => Some('ử'),
        ('\u{00F6}', 0x00F5) => Some('ữ'),
        ('\u{00F6}', 0x00EF) => Some('ự'),

        ('\u{00D6}', 0x00D8) => Some('Ừ'),
        ('\u{00D6}', 0x00D9) => Some('Ứ'),
        ('\u{00D6}', 0x00DB) => Some('Ử'),
        ('\u{00D6}', 0x00D5) => Some('Ữ'),
        ('\u{00D6}', 0x00CF) => Some('Ự'),

        _ => None,
    }
}
