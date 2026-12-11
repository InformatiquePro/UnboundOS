use alloc::string::String;

pub fn normalize_input(raw: &str) -> String {
    let mut normalized = String::with_capacity(raw.len());
    let mut superscript_run = false;

    for character in raw.chars() {
        if let Some(ascii) = superscript_digit(character) {
            if !superscript_run && !normalized.ends_with('^') {
                normalized.push('^');
            }
            normalized.push(ascii);
            superscript_run = true;
            continue;
        }
        superscript_run = false;

        match character {
            '×' | '·' | '⋅' => normalized.push('*'),
            '÷' => normalized.push('/'),
            '−' | '–' | '—' => normalized.push('-'),
            '→' => normalized.push_str("->"),
            'µ' | 'μ' => normalized.push('u'),
            '°' => normalized.push_str("deg"),
            ',' => normalized.push('.'),
            '\u{00a0}' | '\u{2009}' | '\u{202f}' => normalized.push(' '),
            other => normalized.push(other),
        }
    }
    normalized
}

fn superscript_digit(character: char) -> Option<char> {
    match character {
        '⁰' => Some('0'),
        '¹' => Some('1'),
        '²' => Some('2'),
        '³' => Some('3'),
        '⁴' => Some('4'),
        '⁵' => Some('5'),
        '⁶' => Some('6'),
        '⁷' => Some('7'),
        '⁸' => Some('8'),
        '⁹' => Some('9'),
        '⁻' => Some('-'),
        '⁺' => Some('+'),
        _ => None,
    }
}
