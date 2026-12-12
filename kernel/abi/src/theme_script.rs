use crate::Rect;

pub const THEME_SCRIPT_ABI: u16 = 1;
pub const THEME_SCRIPT_COMMANDS: usize = 48;
pub const THEME_SCRIPT_STATE_WORDS: usize = 32;

pub mod theme_event {
    pub const LOAD: u16 = 1 << 0;
    pub const FRAME: u16 = 1 << 1;
    pub const CLICK: u16 = 1 << 2;
    pub const FOCUS_CHANGED: u16 = 1 << 3;
    pub const CLICK_OK: u16 = 1 << 4;
    pub const CLICK_EXE: u16 = 1 << 5;
}

pub mod theme_primitive {
    pub const PIXEL: u8 = 1;
    pub const RECT: u8 = 2;
    pub const OUTLINE: u8 = 3;
    pub const LINE: u8 = 4;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ThemeScriptInfo {
    pub theme_address: u32,
    pub on_load: u32,
    pub on_frame: u32,
    pub on_click: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct ThemeDrawCommand {
    pub kind: u8,
    pub alpha: u8,
    pub radius: u8,
    pub reserved: u8,
    pub color: u16,
    pub x: i16,
    pub y: i16,
    pub width: i16,
    pub height: i16,
    pub x2: i16,
    pub y2: i16,
}

#[repr(C)]
pub struct ThemeScriptContext {
    pub abi_version: u16,
    pub events: u16,
    pub now_ms: u32,
    pub delta_ms: u32,
    pub frame: u32,
    pub focus: u32,
    pub focus_rect: Rect,
    pub colors: [u16; 9],
    pub random_seed: u32,
    pub repaint_after_ms: u16,
    pub command_count: u8,
    pub reserved: u8,
    pub state: [u32; THEME_SCRIPT_STATE_WORDS],
    pub commands: [ThemeDrawCommand; THEME_SCRIPT_COMMANDS],
}

impl Default for ThemeScriptContext {
    fn default() -> Self {
        Self {
            abi_version: THEME_SCRIPT_ABI,
            events: 0,
            now_ms: 0,
            delta_ms: 0,
            frame: 0,
            focus: 0,
            focus_rect: Rect::default(),
            colors: [0; 9],
            random_seed: 0x6d2b_79f5,
            repaint_after_ms: 0,
            command_count: 0,
            reserved: 0,
            state: [0; THEME_SCRIPT_STATE_WORDS],
            commands: [ThemeDrawCommand::default(); THEME_SCRIPT_COMMANDS],
        }
    }
}

impl ThemeScriptContext {
    pub fn request_frame(&mut self, milliseconds: u16) {
        let milliseconds = milliseconds.max(1);
        if self.repaint_after_ms == 0 || milliseconds < self.repaint_after_ms {
            self.repaint_after_ms = milliseconds;
        }
    }

    pub fn random(&mut self) -> u32 {
        let mut value = self.random_seed;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.random_seed = value;
        value
    }

    pub fn pixel(&mut self, x: i16, y: i16, color: u16, alpha: u8) {
        self.push(ThemeDrawCommand {
            kind: theme_primitive::PIXEL,
            alpha,
            color,
            x,
            y,
            width: 1,
            height: 1,
            ..ThemeDrawCommand::default()
        });
    }

    pub fn rect(&mut self, rect: Rect, color: u16, alpha: u8, radius: u8) {
        self.push(ThemeDrawCommand {
            kind: theme_primitive::RECT,
            alpha,
            radius,
            color,
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            ..ThemeDrawCommand::default()
        });
    }

    pub fn outline(&mut self, rect: Rect, color: u16, alpha: u8, radius: u8) {
        self.push(ThemeDrawCommand {
            kind: theme_primitive::OUTLINE,
            alpha,
            radius,
            color,
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            ..ThemeDrawCommand::default()
        });
    }

    pub fn line(&mut self, from: (i16, i16), to: (i16, i16), color: u16, alpha: u8) {
        self.push(ThemeDrawCommand {
            kind: theme_primitive::LINE,
            alpha,
            color,
            x: from.0,
            y: from.1,
            x2: to.0,
            y2: to.1,
            ..ThemeDrawCommand::default()
        });
    }

    fn push(&mut self, command: ThemeDrawCommand) {
        let index = usize::from(self.command_count);
        if let Some(slot) = self.commands.get_mut(index) {
            *slot = command;
            self.command_count += 1;
        }
    }
}
