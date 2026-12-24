use alloc::string::String;

const MAX_EXPRESSION_LENGTH: usize = 180;

pub struct ExpressionEditor {
    text: String,
    cursor: usize,
}

impl ExpressionEditor {
    pub fn new() -> Self {
        Self {
            text: String::new(),
            cursor: 0,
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

    pub fn replace(&mut self, text: &str) {
        self.text = String::from(text);
        self.cursor = self.text.len();
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }

    pub fn move_left(&mut self) {
        self.cursor = previous_boundary(&self.text, self.cursor);
    }

    pub fn move_right(&mut self) {
        self.cursor = next_boundary(&self.text, self.cursor);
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

    pub fn insert(&mut self, value: &str) -> bool {
        if self.text.len().saturating_add(value.len()) > MAX_EXPRESSION_LENGTH {
            return false;
        }
        self.text.insert_str(self.cursor, value);
        self.cursor += value.len();
        true
    }

    pub fn insert_unit(&mut self, unit: &str) -> bool {
        let before = self.text[..self.cursor].chars().next_back();
        let separator = match before {
            Some(character) if character.is_ascii_alphabetic() || character == ')' => " * ",
            Some(character) if character.is_ascii_digit() => " ",
            _ => "",
        };
        let insertion_length = separator.len().saturating_add(unit.len());
        if self.text.len().saturating_add(insertion_length) > MAX_EXPRESSION_LENGTH {
            return false;
        }
        self.text.insert_str(self.cursor, separator);
        self.cursor += separator.len();
        self.text.insert_str(self.cursor, unit);
        self.cursor += unit.len();
        true
    }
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
