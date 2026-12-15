use crate::Rect;

pub const THEME_LAUNCHER_ABI: u16 = 1;
pub const THEME_LAUNCHER_MAX_ITEMS: usize = 64;
pub const THEME_LAUNCHER_AUTO: u8 = 0xff;

pub mod launcher_flag {
    pub const STATUS_BAR: u16 = 1 << 0;
}

pub mod launcher_item_flag {
    pub const SHOW_ICON: u16 = 1 << 0;
    pub const SHOW_LABEL: u16 = 1 << 1;
    pub const CONTENT_ROW: u16 = 1 << 2;
    pub const HIGHLIGHT: u16 = 1 << 3;
}

pub mod launcher_animation {
    pub const NONE: u8 = 0;
    pub const SCALE: u8 = 1;
    pub const LIFT: u8 = 2;
}

pub const THEME_COLOR_TRANSPARENT: u8 = 0xff;
pub const THEME_LAUNCH_DISPLAYED: u32 = 0;
pub const THEME_LAUNCH_NONE: u32 = u32::MAX;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ThemeLauncherInfo {
    pub theme_address: u32,
    pub items_address: u32,
    pub item_count: u16,
    pub flags: u16,
    pub initial_focus: u16,
    pub reserved: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ThemeLauncherItem {
    pub app_hash: u32,
    pub launch_hash: u32,
    pub rect: Rect,
    pub neighbors: [u8; 4],
    pub flags: u16,
    pub background: u8,
    pub text_color: u8,
    pub radius: u8,
    pub icon_size: u8,
    pub font: u8,
    pub animation: u8,
    pub animation_ms: u16,
    pub animation_amount: u8,
    pub reserved: u8,
}

const _: () = assert!(core::mem::size_of::<ThemeLauncherInfo>() == 16);
const _: () = assert!(core::mem::size_of::<ThemeLauncherItem>() == 32);
