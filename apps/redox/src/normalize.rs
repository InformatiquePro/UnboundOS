use alloc::string::String;

pub fn normalize_input(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut in_superscript = false;

    for character in input.trim().chars() {
        if let Some(digit) = superscript_digit(character) {
            if !in_superscript {
                output.push('^');
                in_superscript = true;
            }
            output.push(digit);
            continue;
        }
        if let Some(digit) = subscript_digit(character) {
            in_superscript = false;
            output.push(digit);
            continue;
        }
        match character {
            '⁺' => {
                if !in_superscript {
                    output.push('^');
                }
                output.push('+');
            }
            '⁻' => {
                if !in_superscript {
                    output.push('^');
                }
                output.push('-');
            }
            '→' | '⟶' | '⇒' => output.push_str("->"),
            '−' | '–' | '—' => output.push('-'),
            '＋' => output.push('+'),
            '·' | '⋅' => output.push('.'),
            _ => output.push(character),
        }
        in_superscript = false;
    }
    output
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
        _ => None,
    }
}

fn subscript_digit(character: char) -> Option<char> {
    match character {
        '₀' => Some('0'),
        '₁' => Some('1'),
        '₂' => Some('2'),
        '₃' => Some('3'),
        '₄' => Some('4'),
        '₅' => Some('5'),
        '₆' => Some('6'),
        '₇' => Some('7'),
        '₈' => Some('8'),
        '₉' => Some('9'),
        _ => None,
    }
}
