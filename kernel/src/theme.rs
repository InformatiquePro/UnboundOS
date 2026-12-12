//! Installed theme validation and read-only access for applications.

use core::{
    ptr::read_volatile,
    sync::atomic::{AtomicU32, Ordering},
};

use librecalc_abi::{
    Error, ThemeEffect, ThemeIcon, ThemeInfo, ThemePalette, ThemeScriptInfo, setting,
};

use crate::{settings, storage};

const MAGIC: [u8; 4] = *b"LCTH";
const VERSION_1: u16 = 1;
const VERSION_2: u16 = 2;
const FLAG_RELOCATED: u16 = 1;
const HEADER_SIZE: u16 = 128;
const ICON_ENTRY_SIZE: u32 = 16;
const MAX_ICONS: u16 = 32;
const MAX_SIZE: u32 = storage::SECTOR_SIZE;
static VALIDATED_ACTIVE: AtomicU32 = AtomicU32::new(0);

#[repr(C)]
#[derive(Clone, Copy)]
struct Header {
    magic: [u8; 4],
    version: u16,
    header_size: u16,
    total_size: u32,
    slot_size: u32,
    checksum: u32,
    icon_count: u16,
    flags: u16,
    name: [u8; 32],
    author: [u8; 32],
    colors: [u16; 9],
    padding: [u8; 6],
    extension: [u8; 16],
}

const _: () = assert!(core::mem::size_of::<Header>() == HEADER_SIZE as usize);

fn bytes(address: u32, length: u32) -> &'static [u8] {
    unsafe { core::slice::from_raw_parts(address as *const u8, length as usize) }
}

fn header(address: u32, installed: bool) -> Option<Header> {
    let header_end = address.checked_add(u32::from(HEADER_SIZE))?;
    if !address.is_multiple_of(storage::SECTOR_SIZE)
        || !storage::in_storage(address)
        || !storage::in_storage(header_end - 1)
    {
        return None;
    }
    let value = unsafe { read_volatile(address as *const Header) };
    let end = address.checked_add(value.slot_size)?;
    let table_end = u32::from(value.header_size)
        .checked_add(u32::from(value.icon_count).checked_mul(ICON_ENTRY_SIZE)?)?;
    let flags = match (value.version, installed) {
        (VERSION_1, _) => 0,
        (VERSION_2, false) => 0,
        (VERSION_2, true) => FLAG_RELOCATED,
        _ => return None,
    };
    (value.magic == MAGIC
        && value.header_size == HEADER_SIZE
        && value.icon_count <= MAX_ICONS
        && value.flags == flags
        && value.total_size >= table_end
        && value.total_size <= MAX_SIZE
        && value.total_size <= value.slot_size
        && storage::slot_size(value.total_size) == Some(value.slot_size)
        && end <= librecalc_abi::NWA_END
        && !(address < librecalc_abi::SETTINGS + storage::SECTOR_SIZE
            && end > librecalc_abi::SETTINGS))
        .then_some(value)
}

fn descriptor(value: &Header) -> crate::theme_script::Descriptor {
    let raw = value.extension;
    crate::theme_script::Descriptor {
        offset: u32::from_le_bytes(raw[0..4].try_into().unwrap()),
        length: u32::from_le_bytes(raw[4..8].try_into().unwrap()),
        on_load: u16::from_le_bytes(raw[8..10].try_into().unwrap()),
        on_frame: u16::from_le_bytes(raw[10..12].try_into().unwrap()),
        on_click: u16::from_le_bytes(raw[12..14].try_into().unwrap()),
        abi: raw[14],
        reserved: raw[15],
    }
}

fn payload_valid(address: u32, value: &Header) -> bool {
    let table_end = u32::from(value.header_size) + u32::from(value.icon_count) * ICON_ENTRY_SIZE;
    let mut data_end = table_end;
    for index in 0..u32::from(value.icon_count) {
        let entry = address + u32::from(HEADER_SIZE) + index * ICON_ENTRY_SIZE;
        let raw = bytes(entry, ICON_ENTRY_SIZE);
        let key = u32::from_le_bytes(raw[0..4].try_into().unwrap());
        let offset = u32::from_le_bytes(raw[4..8].try_into().unwrap());
        let width = u16::from_le_bytes(raw[8..10].try_into().unwrap());
        let height = u16::from_le_bytes(raw[10..12].try_into().unwrap());
        let length = u32::from_le_bytes(raw[12..16].try_into().unwrap());
        let Some(expected) = u32::from(width)
            .checked_mul(u32::from(height))
            .and_then(|pixels| pixels.checked_mul(2))
        else {
            return false;
        };
        let Some(end) = offset.checked_add(length) else {
            return false;
        };
        if key == 0
            || width == 0
            || height == 0
            || length != expected
            || offset < table_end
            || end > value.total_size
        {
            return false;
        }
        data_end = data_end.max(end);
    }
    if value.version == VERSION_2 {
        let script = descriptor(value);
        if script.length != 0 && script.offset < data_end {
            return false;
        }
        return crate::theme_script::validate(bytes(address, value.total_size), script).is_ok();
    }
    let effect = value.extension;
    let kind = effect[0];
    let trigger = effect[1];
    let count = effect[2];
    let radius = effect[3];
    let duration = u16::from_le_bytes([effect[4], effect[5]]);
    kind <= 1
        && trigger <= 3
        && count <= 12
        && radius <= 48
        && (kind == 0
            || (trigger != 0 && count != 0 && radius >= 2 && (80..=1200).contains(&duration)))
}

fn checksum(address: u32, length: u32) -> u32 {
    bytes(address, length)
        .iter()
        .enumerate()
        .fold(0x811c_9dc5, |hash, (index, &byte)| {
            let value = if (16..20).contains(&index) { 0 } else { byte };
            (hash ^ u32::from(value)).wrapping_mul(0x0100_0193)
        })
}

fn valid_record(address: u32) -> Option<Header> {
    let value = header(address, true)?;
    (checksum(address, value.total_size) == value.checksum && payload_valid(address, &value))
        .then_some(value)
}

fn raw_record(address: u32) -> Option<Header> {
    let value = header(address, false)?;
    (checksum(address, value.total_size) == value.checksum && payload_valid(address, &value))
        .then_some(value)
}

fn valid(address: u32) -> Option<Header> {
    let value = valid_record(address)?;
    storage::record_start(address).then_some(value)
}

fn hash(name: &[u8]) -> u32 {
    name.iter().fold(0x811c_9dc5, |value, &byte| {
        (value ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

fn active() -> Option<(u32, Header)> {
    let address = settings::get(setting::ACTIVE_THEME);
    if address == 0 {
        VALIDATED_ACTIVE.store(0, Ordering::Relaxed);
        return None;
    }
    if VALIDATED_ACTIVE.load(Ordering::Relaxed) == address {
        return header(address, true).map(|value| (address, value));
    }
    let value = valid(address)?;
    VALIDATED_ACTIVE.store(address, Ordering::Relaxed);
    Some((address, value))
}

pub(crate) fn reserve(length: u32) -> Option<u32> {
    (length <= MAX_SIZE)
        .then(|| storage::reserve(length))
        .flatten()
}

pub(crate) fn finalize(address: u32, length: u32) -> Result<(), Error> {
    let Some(value) = raw_record(address).filter(|header| header.total_size == length) else {
        let _ = storage::erase(
            address,
            storage::slot_size(length).unwrap_or(storage::SECTOR_SIZE),
        );
        return Err(Error::EABI);
    };
    if value.version == VERSION_2
        && crate::theme_script::install(address, value.total_size, descriptor(&value)).is_err()
    {
        let _ = storage::erase(address, value.slot_size);
        return Err(Error::EABI);
    }
    if valid(address).is_none() {
        let _ = storage::erase(address, value.slot_size);
        return Err(Error::EABI);
    }
    Ok(())
}

pub(crate) fn list(output: &mut [ThemeInfo]) -> u32 {
    let mut count = 0;
    let mut address = librecalc_abi::NWA_START;
    while storage::in_storage(address) {
        if let Some(value) = valid_record(address) {
            if let Some(info) = output.get_mut(count as usize) {
                *info = ThemeInfo {
                    address,
                    size: value.total_size,
                    name: value.name,
                };
            }
            count += 1;
            address = address.saturating_add(value.slot_size);
        } else if let Some(size) = storage::occupied_size(address) {
            address = address.saturating_add(size);
        } else {
            address = match storage::next_sector(address) {
                Some(next) => next,
                None => break,
            };
        }
    }
    count
}

pub(crate) fn select(owner: u32, address: u32) -> Result<(), Error> {
    if owner == 0 {
        return Err(Error::EACCES);
    }
    if address != 0 && valid(address).is_none() {
        return Err(Error::EINVAL);
    }
    settings::set(setting::ACTIVE_THEME, address)?;
    VALIDATED_ACTIVE.store(address, Ordering::Relaxed);
    Ok(())
}

pub(crate) fn delete(owner: u32, address: u32) -> Result<(), Error> {
    if owner == 0 {
        return Err(Error::EACCES);
    }
    let value = valid(address).ok_or(Error::ENOENT)?;
    if settings::get(setting::ACTIVE_THEME) == address {
        settings::set(setting::ACTIVE_THEME, 0)?;
        VALIDATED_ACTIVE.store(0, Ordering::Relaxed);
    }
    storage::erase(address, value.slot_size)
}

pub(crate) fn palette(output: &mut ThemePalette) -> Result<u32, Error> {
    let (address, value) = active().ok_or(Error::ENOENT)?;
    output.colors = value.colors;
    Ok(address)
}

pub(crate) fn icon(name: &[u8], output: &mut ThemeIcon) -> Result<u32, Error> {
    let (address, value) = active().ok_or(Error::ENOENT)?;
    let wanted = hash(name);
    for index in 0..u32::from(value.icon_count) {
        let entry = address + u32::from(HEADER_SIZE) + index * ICON_ENTRY_SIZE;
        let raw = bytes(entry, ICON_ENTRY_SIZE);
        let key = u32::from_le_bytes(raw[0..4].try_into().unwrap());
        if key != wanted {
            continue;
        }
        let offset = u32::from_le_bytes(raw[4..8].try_into().unwrap());
        let width = u16::from_le_bytes(raw[8..10].try_into().unwrap());
        let height = u16::from_le_bytes(raw[10..12].try_into().unwrap());
        let length = u32::from_le_bytes(raw[12..16].try_into().unwrap());
        let end = offset.checked_add(length).ok_or(Error::EOVERFLOW)?;
        if width == 0
            || height == 0
            || length != u32::from(width) * u32::from(height) * 2
            || end > value.total_size
        {
            return Err(Error::EABI);
        }
        *output = ThemeIcon {
            address: address + offset,
            length,
            width,
            height,
        };
        return Ok(address);
    }
    Err(Error::ENOENT)
}

pub(crate) fn effect(output: &mut ThemeEffect) -> Result<u32, Error> {
    let (address, value) = active().ok_or(Error::ENOENT)?;
    if value.version != VERSION_1 {
        return Err(Error::ENOENT);
    }
    let raw = value.extension;
    let effect = ThemeEffect {
        kind: raw[0],
        trigger: raw[1],
        count: raw[2].min(12),
        radius: raw[3].min(48),
        duration_ms: u16::from_le_bytes([raw[4], raw[5]]).clamp(80, 1200),
        color: u16::from_le_bytes([raw[6], raw[7]]),
    };
    if effect.kind > 1 || effect.trigger > 3 {
        return Err(Error::EABI);
    }
    *output = effect;
    Ok(address)
}

pub(crate) fn script(output: &mut ThemeScriptInfo) -> Result<u32, Error> {
    let (address, value) = active().ok_or(Error::ENOENT)?;
    if value.version != VERSION_2 {
        return Err(Error::ENOENT);
    }
    let script = descriptor(&value);
    if script.length == 0 {
        return Err(Error::ENOENT);
    }
    let base = address.checked_add(script.offset).ok_or(Error::EOVERFLOW)?;
    let entry = |offset: u16| {
        (offset != crate::theme_script::NO_HOOK)
            .then(|| base + u32::from(offset) | 1)
            .unwrap_or(0)
    };
    *output = ThemeScriptInfo {
        theme_address: address,
        on_load: entry(script.on_load),
        on_frame: entry(script.on_frame),
        on_click: entry(script.on_click),
    };
    Ok(address)
}
