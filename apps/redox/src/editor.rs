use alloc::{format, string::String};

pub struct EquationEditor {
    text: String,
    cursor: usize,
}

impl EquationEditor {
    pub fn new(text: &str) -> Self {
        Self {
            text: String::from(text),
            cursor: text.len(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn display(&self) -> String {
        let mut output = self.text.clone();
        output.insert(self.cursor, '|');
        output
    }

    pub fn side_displays(&self) -> (String, String) {
        let separator = self
            .text
            .find("->")
            .map(|position| (position, 2))
            .or_else(|| self.text.find('=').map(|position| (position, 1)));
        let Some((position, length)) = separator else {
            return (self.display(), String::new());
        };
        let mut left = String::from(self.text[..position].trim());
        let mut right = String::from(self.text[position + length..].trim());
        if self.cursor <= position {
            let trimmed_start =
                self.text[..position].len() - self.text[..position].trim_start().len();
            let cursor = self.cursor.saturating_sub(trimmed_start).min(left.len());
            left.insert(cursor, '|');
        } else {
            let raw_right = &self.text[position + length..];
            let trimmed_start = raw_right.len() - raw_right.trim_start().len();
            let cursor = self
                .cursor
                .saturating_sub(position + length + trimmed_start)
                .min(right.len());
            right.insert(cursor, '|');
        }
        (left, right)
    }

    pub fn has_arrow(&self) -> bool {
        self.text.contains("->") || self.text.contains('=')
    }

    pub fn replace(&mut self, text: &str) {
        self.text = String::from(text);
        self.cursor = self.text.len();
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }

    pub fn move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor = previous_boundary(&self.text, self.cursor);
        }
    }

    pub fn move_right(&mut self) {
        if self.cursor < self.text.len() {
            self.cursor = next_boundary(&self.text, self.cursor);
        }
    }

    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let previous = previous_boundary(&self.text, self.cursor);
        self.text.drain(previous..self.cursor);
        self.cursor = previous;
        true
    }

    pub fn insert(&mut self, value: &str) {
        self.text.insert_str(self.cursor, value);
        self.cursor += value.len();
    }

    pub fn insert_token(&mut self, token: &str, glue: bool) {
        if token == "(" || token == ")" || glue {
            self.insert(token);
            return;
        }
        let before = self.text[..self.cursor].trim_end();
        let prefix = if !before.is_empty()
            && !before.ends_with('+')
            && !before.ends_with('>')
            && !before.ends_with('=')
            && !before.ends_with('(')
        {
            " + "
        } else if self.cursor > 0
            && !self.text[..self.cursor].ends_with(' ')
            && !self.text[..self.cursor].ends_with('(')
        {
            " "
        } else {
            ""
        };
        self.insert(prefix);
        self.insert(token);
    }

    pub fn insert_typed(&mut self, character: char) {
        let previous = self.text[..self.cursor].chars().next_back();
        let starts_symbol = previous.is_none_or(|value| {
            value.is_ascii_whitespace()
                || matches!(value, '+' | '(' | '[' | '>' | '=')
                || value.is_ascii_digit()
        });
        let character = if character.is_ascii_lowercase() && starts_symbol {
            character.to_ascii_uppercase()
        } else {
            character
        };
        self.insert(character.encode_utf8(&mut [0; 4]));
    }
}

pub fn format_species_part(symbol: &str, count: u8, charge: i8) -> String {
    let mut output = String::from(symbol);
    if count > 1 {
        output.push_str(&format!("{count}"));
    }
    let caret = count > 1 || !symbol.bytes().any(|byte| byte.is_ascii_lowercase());
    match charge {
        0 => {}
        1 => output.push('+'),
        -1 => output.push('-'),
        value if value > 1 && caret => output.push_str(&format!("^{value}+")),
        value if value > 1 => output.push_str(&format!("{value}+")),
        value if caret => output.push_str(&format!("^{}-", -value)),
        value => output.push_str(&format!("{}-", -value)),
    }
    output
}

fn previous_boundary(text: &str, cursor: usize) -> usize {
    text[..cursor]
        .char_indices()
        .next_back()
        .map_or(0, |(position, _)| position)
}

fn next_boundary(text: &str, cursor: usize) -> usize {
    text[cursor..]
        .char_indices()
        .nth(1)
        .map_or(text.len(), |(position, _)| cursor + position)
}
