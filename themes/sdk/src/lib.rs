#![no_std]

pub use librecalc_abi::{
    Rect, ThemeDrawCommand, ThemeScriptContext as Context, theme_event as event,
    theme_primitive as primitive,
};

pub mod color {
    pub const BACKGROUND: usize = 0;
    pub const SURFACE: usize = 1;
    pub const TRACK: usize = 2;
    pub const TEXT: usize = 3;
    pub const SECONDARY: usize = 4;
    pub const ACCENT: usize = 5;
    pub const FOCUS: usize = 6;
    pub const RING: usize = 7;
    pub const FOCUS_TEXT: usize = 8;
}
