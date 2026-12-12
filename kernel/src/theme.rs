//! Installed theme validation and read-only access for applications.

use core::{
    ptr::read_volatile,
    sync::atomic::{AtomicU32, Ordering},
};

use librecalc_abi::{Error, ThemeEffect, ThemeIcon, ThemeInfo, ThemePalette, setting};

use crate::{settings, storage};

const MAGIC: [u8; 4] = *b"LCTH";
const VERSION: u16 = 1;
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
    effect: [u8; 16],
}

const _: () = assert!(core::mem::size_of::<Header>() == HEADER_SIZE as usize);

fn bytes(address: u32, length: u32) -> &'static [u8] {
    unsafe { core::slice::from_raw_parts(address as *const u8, length as usize) }
}

fn header(address: u32) -> Option<Header> {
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
    (value.magic == MAGIC
        && value.version == VERSION
        && value.header_size == HEADER_SIZE
        && value.icon_count <= MAX_ICONS
        && value.flags == 0
        && value.total_size >= table_end
        && value.total_size <= MAX_SIZE
        && value.total_size <= value.slot_size
        && storage::slot_size(value.total_size) == Some(value.slot_size)
        && end <= librecalc_abi::NWA_END
        && !(address < librecalc_abi::SETTINGS + storage::SECTOR_SIZE
            && end > librecalc_abi::SETTINGS))
        .then_some(value)
}

fn payload_valid(address: u32, value: &Header) -> bool {
    let table_end = u32::from(value.header_size) + u32::from(value.icon_count) * ICON_ENTRY_SIZE;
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
    }
    let effect = value.effect;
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
    let value = header(address)?;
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
        return header(address).map(|value| (address, value));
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
    let result = valid(address).filter(|header| header.total_size == length);
    if result.is_none() {
        let _ = storage::erase(
            address,
            storage::slot_size(length).unwrap_or(storage::SECTOR_SIZE),
        );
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
    let raw = value.effect;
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
