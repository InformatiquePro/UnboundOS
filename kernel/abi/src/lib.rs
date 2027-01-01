// SPDX-License-Identifier: GPL-3.0-only

#![no_std]
mod status;
pub use status::Error;

pub mod app;
pub use app::{AppAllocator, AppHeader};
pub mod nwa;
pub use nwa::{NwaFault, NwaInfo};
mod lang;
pub use lang::Lang;
pub mod syscalls;
pub use syscalls::{CHARACTERS, Key, Rect};
mod theme_script;
pub use theme_script::{
    THEME_SCRIPT_ABI, ThemeDrawCommand, ThemeScriptContext, ThemeScriptInfo, theme_event,
    theme_primitive,
};
mod theme_launcher;
pub use theme_launcher::{
    THEME_COLOR_TRANSPARENT, THEME_LAUNCH_DISPLAYED, THEME_LAUNCH_NONE, THEME_LAUNCHER_ABI,
    THEME_LAUNCHER_AUTO, THEME_LAUNCHER_MAX_ITEMS, ThemeLauncherInfo, ThemeLauncherItem,
    launcher_animation, launcher_flag, launcher_item_flag,
};
pub const SCREEN_COPY: usize = 0x2400_1000;

pub const LIBRARY: u32 = 0x9008_0000;
pub const MATH_LIBRARY: u32 = 0x900C_0000;
pub const APP_FLASH: core::ops::Range<u32> = 0x9010_0000..SETTINGS;
/// Reserved slot for apps installed over the user USB protocol.
///
/// The built-in apps, including `home`, occupy the range before this address.
/// Keeping the USB install slot separate means a bad app transfer cannot
/// replace the program that is needed to recover and launch the calculator.
pub const USER_APP_FLASH: u32 = 0x9079_0000;
pub const SETTINGS: u32 = 0x9078_0000;
/// NWA records start after the built-in app image and stop before the settings
/// sector. The user-app slot follows settings, so neither pool can overlap it.
pub const NWA_START: u32 = 0x9034_0000;
/// Two alternating 128 KiB halves reserved for the persistent key/value store (Python scripts,
/// shared variables and app history). NWA ends before this area.
pub const PYTHON_STORE_START: u32 = 0x907C_0000;
pub const PYTHON_STORE_SIZE: u32 = 0x0004_0000;
pub const NWA_END: u32 = SETTINGS;
pub const STORE_KEYS: usize = 256;
pub const CLIPBOARD_SIZE: usize = 1024;
pub const PYTHON_QUOTA: usize = 96 * 1024;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ThemeInfo {
    pub address: u32,
    pub size: u32,
    pub name: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ThemePalette {
    pub colors: [u16; 9],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ThemeIcon {
    pub address: u32,
    pub length: u32,
    pub width: u16,
    pub height: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ThemeEffect {
    pub kind: u8,
    pub trigger: u8,
    pub count: u8,
    pub radius: u8,
    pub duration_ms: u16,
    pub color: u16,
}

pub mod setting {
    /// 0 = Sombre, 1 = Clair
    pub const THEME: u32 = 0;
    /// 0 = Radians, 1 = Degrés, 2 = Grad
    pub const ANGLE_UNIT: u32 = 1;
    /// 0 = Décimal, 1 = Scientifique, 2 = Ingénieur
    pub const DISPLAY_MODE: u32 = 2;
    /// Nombre de chiffres significatifs (1..=14, 0 = défaut 10)
    pub const PRECISION: u32 = 3;
    /// 0 = Naturelle, 1 = En ligne
    pub const INPUT_FORMAT: u32 = 4;
    /// 0 = Réel, 1 = Algébrique (a+bi), 2 = Exponentielle (r·e^iθ)
    pub const COMPLEX_FORMAT: u32 = 5;
    /// 0 = Grand, 1 = Petit
    pub const PYTHON_FONT: u32 = 6;
    /// A [`crate::Lang`]: 0 = Français, 1 = English, 2 = Nederlands. English until one is picked.
    pub const LANGUAGE: u32 = 7;
    /// Luminosité (1..=15, 0 = défaut 8)
    pub const BRIGHTNESS: u32 = 8;
    /// 0 = Désactivé, 1 = Activé (Mode examen démo)
    pub const EXAM_MODE: u32 = 9;
    /// Dernière heure réglée : (heures << 16) | (minutes << 8) | secondes
    pub const TIME: u32 = 10;
    /// Address of the active custom theme, or 0 for the built-in light/dark theme.
    pub const ACTIVE_THEME: u32 = 11;
    pub const COUNT: usize = 12;
}

crate::syscall_definitions!(app_calls);

#[cfg(target_arch = "arm")]
fn call(number: u32, [a0, a1, a2, a3]: [u32; 4]) -> Result<u64, Error> {
    let (status, low, high): (i32, u32, u32);
    unsafe {
        core::arch::asm!(
            "svc 0",
            in("r12") number,
            inlateout("r0") a0 => status,
            inlateout("r1") a1 => low,
            inlateout("r2") a2 => high,
            in("r3") a3,
        );
    }
    match status {
        0 => Ok(u64::from(low) | u64::from(high) << 32),
        error => Err(Error::from_code(error)),
    }
}

/// Host builds exist for pure engine tests; there is no calculator kernel to service calls.
#[cfg(not(target_arch = "arm"))]
fn call(_number: u32, _arguments: [u32; 4]) -> Result<u64, Error> {
    Err(Error::ENOSYS)
}
