//! Installed theme validation and read-only access for applications.

use core::{
    ptr::read_volatile,
    sync::atomic::{AtomicU32, Ordering},
};

use librecalc_abi::{
    Error, THEME_COLOR_TRANSPARENT, THEME_LAUNCHER_ABI, THEME_LAUNCHER_AUTO,
    THEME_LAUNCHER_MAX_ITEMS, ThemeEffect, ThemeIcon, ThemeInfo, ThemeLauncherInfo,
    ThemeLauncherItem, ThemePalette, ThemeScriptInfo, launcher_animation, launcher_flag,
    launcher_item_flag, setting,
};

use crate::{settings, storage};

const MAGIC: [u8; 4] = *b"LCTH";
const VERSION_1: u16 = 1;
const VERSION_2: u16 = 2;
const VERSION_3: u16 = 3;
const FLAG_RELOCATED: u16 = 1;
const HEADER_SIZE: u16 = 128;
const ICON_ENTRY_SIZE: u32 = 16;
const MAX_ICONS: u16 = 32;
const MAX_SIZE_V2: u32 = storage::SECTOR_SIZE;
const MAX_SIZE_V3: u32 = 0x10_0000;
const V3_META_MAGIC: [u8; 4] = *b"LCV3";
const V3_META_SIZE: u16 = 32;
const V3_ITEM_SIZE: u16 = 32;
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

#[repr(C)]
#[derive(Clone, Copy)]
struct V3Meta {
    magic: [u8; 4],
    abi: u16,
    header_size: u16,
    item_count: u16,
    item_size: u16,
    flags: u16,
    initial_focus: u16,
    script_offset: u32,
    script_length: u32,
    on_load: u16,
    on_frame: u16,
    on_click: u16,
    script_abi: u8,
    reserved: u8,
}

const _: () = assert!(core::mem::size_of::<Header>() == HEADER_SIZE as usize);
const _: () = assert!(core::mem::size_of::<V3Meta>() == V3_META_SIZE as usize);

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
        (VERSION_2 | VERSION_3, false) => 0,
        (VERSION_2 | VERSION_3, true) => FLAG_RELOCATED,
        _ => return None,
    };
    let maximum = if value.version == VERSION_3 {
        MAX_SIZE_V3
    } else {
        MAX_SIZE_V2
    };
    (value.magic == MAGIC
        && value.header_size == HEADER_SIZE
        && value.icon_count <= MAX_ICONS
        && value.flags == flags
        && value.total_size >= table_end
        && value.total_size <= maximum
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

fn v3_meta(address: u32, value: &Header) -> Option<(u32, V3Meta)> {
    let raw = value.extension;
    let offset = u32::from_le_bytes(raw[0..4].try_into().ok()?);
    let length = u32::from_le_bytes(raw[4..8].try_into().ok()?);
    let abi = u16::from_le_bytes(raw[8..10].try_into().ok()?);
    let reserved = u16::from_le_bytes(raw[10..12].try_into().ok()?);
    let reserved2 = u32::from_le_bytes(raw[12..16].try_into().ok()?);
    let end = offset.checked_add(length)?;
    if abi != THEME_LAUNCHER_ABI
        || reserved != 0
        || reserved2 != 0
        || !offset.is_multiple_of(4)
        || end > value.total_size
    {
        return None;
    }
    let meta = unsafe { (address.checked_add(offset)? as *const V3Meta).read_unaligned() };
    let expected = u32::from(V3_META_SIZE)
        .checked_add(u32::from(meta.item_count).checked_mul(u32::from(V3_ITEM_SIZE))?)?;
    (meta.magic == V3_META_MAGIC
        && meta.abi == THEME_LAUNCHER_ABI
        && meta.header_size == V3_META_SIZE
        && meta.item_size == V3_ITEM_SIZE
        && usize::from(meta.item_count) <= THEME_LAUNCHER_MAX_ITEMS
        && meta.item_count != 0
        && meta.initial_focus < meta.item_count
        && meta.flags & !launcher_flag::STATUS_BAR == 0
        && meta.reserved == 0
        && length == expected)
        .then_some((offset, meta))
}

fn v3_descriptor(address: u32, value: &Header) -> Option<crate::theme_script::Descriptor> {
    let (_, meta) = v3_meta(address, value)?;
    Some(crate::theme_script::Descriptor {
        offset: meta.script_offset,
        length: meta.script_length,
        on_load: meta.on_load,
        on_frame: meta.on_frame,
        on_click: meta.on_click,
        abi: meta.script_abi,
        reserved: meta.reserved,
    })
}

fn script_descriptor(address: u32, value: &Header) -> Option<crate::theme_script::Descriptor> {
    match value.version {
        VERSION_2 => Some(descriptor(value)),
        VERSION_3 => v3_descriptor(address, value),
        _ => None,
    }
}

fn launcher_item(address: u32, meta_offset: u32, index: u16) -> Option<ThemeLauncherItem> {
    let offset = meta_offset
        .checked_add(u32::from(V3_META_SIZE))?
        .checked_add(u32::from(index).checked_mul(u32::from(V3_ITEM_SIZE))?)?;
    Some(unsafe { (address.checked_add(offset)? as *const ThemeLauncherItem).read_unaligned() })
}

fn launcher_item_valid(item: &ThemeLauncherItem, count: u16) -> bool {
    let known_flags = launcher_item_flag::SHOW_ICON
        | launcher_item_flag::SHOW_LABEL
        | launcher_item_flag::CONTENT_ROW
        | launcher_item_flag::HIGHLIGHT;
    let rect = item.rect;
    let inside = rect.x >= 0
        && rect.y >= 0
        && rect.width > 0
        && rect.height > 0
        && i32::from(rect.x) + i32::from(rect.width) <= 320
        && i32::from(rect.y) + i32::from(rect.height) <= 240;
    let neighbors = item
        .neighbors
        .iter()
        .all(|&neighbor| neighbor == THEME_LAUNCHER_AUTO || u16::from(neighbor) < count);
    let colors =
        (item.background == THEME_COLOR_TRANSPARENT || item.background < 9) && item.text_color < 9;
    let animation = matches!(
        item.animation,
        launcher_animation::NONE | launcher_animation::SCALE | launcher_animation::LIFT
    ) && item.animation_ms <= 1000
        && item.animation_amount <= 24
        && (item.animation == launcher_animation::NONE
            || (item.animation_ms != 0 && item.animation_amount != 0));
    inside
        && neighbors
        && colors
        && item.flags & !known_flags == 0
        && item.flags & (launcher_item_flag::SHOW_ICON | launcher_item_flag::SHOW_LABEL) != 0
        && item.radius <= 64
        && (8..=64).contains(&item.icon_size)
        && item.font <= 2
        && animation
        && item.reserved == 0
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
    if matches!(value.version, VERSION_2 | VERSION_3) {
        let Some(script) = script_descriptor(address, value) else {
            return false;
        };
        if value.version == VERSION_3 {
            let Some((meta_offset, meta)) = v3_meta(address, value) else {
                return false;
            };
            let meta_end = meta_offset
                + u32::from(V3_META_SIZE)
                + u32::from(meta.item_count) * u32::from(V3_ITEM_SIZE);
            let script_crosses_sector = script.length != 0
                && script
                    .offset
                    .checked_add(script.length - 1)
                    .is_none_or(|last| {
                        script.offset / storage::SECTOR_SIZE != last / storage::SECTOR_SIZE
                    });
            if meta_offset < data_end
                || (0..meta.item_count).any(|index| {
                    launcher_item(address, meta_offset, index)
                        .is_none_or(|item| !launcher_item_valid(&item, meta.item_count))
                })
                || (script.length != 0
                    && (script.offset < meta_end
                        || script.length > storage::SECTOR_SIZE
                        || script_crosses_sector))
            {
                return false;
            }
        }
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
    (length <= MAX_SIZE_V3)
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
    if matches!(value.version, VERSION_2 | VERSION_3) {
        let Some(script) = script_descriptor(address, &value) else {
            let _ = storage::erase(address, value.slot_size);
            return Err(Error::EABI);
        };
        if crate::theme_script::install(address, value.total_size, script).is_err() {
            let _ = storage::erase(address, value.slot_size);
            return Err(Error::EABI);
        }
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
    if !matches!(value.version, VERSION_2 | VERSION_3) {
        return Err(Error::ENOENT);
    }
    let script = script_descriptor(address, &value).ok_or(Error::EABI)?;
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

pub(crate) fn launcher(output: &mut ThemeLauncherInfo) -> Result<u32, Error> {
    let (address, value) = active().ok_or(Error::ENOENT)?;
    if value.version != VERSION_3 {
        return Err(Error::ENOENT);
    }
    let (offset, meta) = v3_meta(address, &value).ok_or(Error::EABI)?;
    *output = ThemeLauncherInfo {
        theme_address: address,
        items_address: address + offset + u32::from(V3_META_SIZE),
        item_count: meta.item_count,
        flags: meta.flags,
        initial_focus: meta.initial_focus,
        reserved: 0,
    };
    Ok(address)
}
