// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

pub enum Text {
    String(&'static str),
    List(&'static [&'static str]),
    Lists(&'static [&'static [&'static str]]),
}

include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

fn key_hash(key: &str) -> u32 {
    key.bytes().fold(2_166_136_261, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}

#[librecalc_shared::shared("librecalc_i18n_lookup")]
pub fn lookup(lang: Lang, key: &str) -> Option<&'static Text> {
    let index = CATALOG
        .binary_search_by_key(&key_hash(key), |entry| entry.0)
        .ok()?;
    Some(&CATALOG[index].1[lang as usize])
}

impl Lang {
    pub fn current() -> Self {
        let value =
            librecalc_abi::setting(librecalc_abi::setting::LANGUAGE).unwrap_or(Self::En as u32);
        Self::ALL.get(value as usize).copied().unwrap_or(Self::En)
    }

    pub fn t(self, key: &str) -> &str {
        match lookup(self, key) {
            Some(Text::String(text)) => text,
            _ => key,
        }
    }

    pub fn list(self, key: &str) -> &'static [&'static str] {
        match lookup(self, key) {
            Some(Text::List(list)) => list,
            _ => panic!("expected a translation list: {key}"),
        }
    }

    pub fn lists(self, key: &str) -> &'static [&'static [&'static str]] {
        match lookup(self, key) {
            Some(Text::Lists(list)) => list,
            _ => panic!("expected translation lists: {key}"),
        }
    }
}
