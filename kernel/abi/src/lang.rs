// SPDX-License-Identifier: GPL-3.0-only
//! The interface language, stored in [`crate::setting::LANGUAGE`].
//!
//! The text itself is in languages/<code>.json, which tools/i18n.rs turns into a `Strings` struct
//! per crate when building: `strings::get()` gives the current language's.
//!
//! To add a language: add it at the end of [`Lang`] and [`Lang::ALL`], give it a name in
//! [`Lang::native_name`], add its JSON file, and add its code to `LANGUAGES` in tools/i18n.rs.

use crate::setting;

/// The values are stored in the settings: new languages go at the end, never in between.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Lang {
    Fr = 0,
    En = 1,
    Nl = 2,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Fr, Lang::En, Lang::Nl];
    pub const COUNT: usize = Self::ALL.len();

    /// The saved language: English if none was picked (the kernel's default for the setting),
    /// or if it is one this firmware doesn't know (saved by a newer one).
    pub fn current() -> Self {
        crate::setting(setting::LANGUAGE).map_or(Lang::En, Self::from_u32)
    }

    pub fn from_u32(value: u32) -> Self {
        Self::ALL.get(value as usize).copied().unwrap_or(Lang::En)
    }

    pub fn save(self) -> Result<(), crate::Error> {
        crate::set_setting(setting::LANGUAGE, self as u32)
    }

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::COUNT]
    }

    /// The language's name in itself, for the language picker.
    pub const fn native_name(self) -> &'static str {
        match self {
            Lang::Fr => "Français",
            Lang::En => "English",
            Lang::Nl => "Nederlands",
        }
    }

    /// This language's entry of a table with one entry per language, in [`Lang`] order.
    pub fn pick<T: ?Sized>(self, table: &[&'static T; Self::COUNT]) -> &'static T {
        table[self.index()]
    }
}
