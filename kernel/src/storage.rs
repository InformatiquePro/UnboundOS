//! Shared sector allocator for NWA applications and themes.

use librecalc_abi::{NWA_END, NWA_START, SETTINGS};

pub const SECTOR_SIZE: u32 = 0x1_0000;
const NWA_MAGIC: u32 = u32::from_le_bytes(*b"UNWA");
const THEME_MAGIC: u32 = u32::from_le_bytes(*b"LCTH");
const THEME_HEADER_SIZE: u16 = 128;

fn word(address: u32, offset: u32) -> u32 {
    unsafe { ((address + offset) as *const u32).read_unaligned() }
}

pub fn in_storage(address: u32) -> bool {
    (NWA_START..SETTINGS).contains(&address) || (SETTINGS + SECTOR_SIZE..NWA_END).contains(&address)
}

pub fn next_sector(address: u32) -> Option<u32> {
    let next = address.checked_add(SECTOR_SIZE)?;
    if next == SETTINGS {
        Some(SETTINGS + SECTOR_SIZE)
    } else if next < NWA_END {
        Some(next)
    } else {
        None
    }
}

pub fn slot_size(total_size: u32) -> Option<u32> {
    total_size.checked_next_multiple_of(SECTOR_SIZE)
}

pub fn occupied_size(address: u32) -> Option<u32> {
    let magic = word(address, 0);
    let (version, size) = match magic {
        NWA_MAGIC => (word(address, 4), word(address, 8)),
        THEME_MAGIC => {
            let version = u32::from(unsafe { ((address + 4) as *const u16).read_unaligned() });
            let header_size = unsafe { ((address + 6) as *const u16).read_unaligned() };
            if header_size != THEME_HEADER_SIZE {
                return None;
            }
            (version, word(address, 12))
        }
        _ => return None,
    };
    let expected = if magic == NWA_MAGIC {
        version == 6
    } else {
        matches!(version, 1 | 2 | 3)
    };
    let end = address.checked_add(size)?;
    let structurally_valid = expected
        && size >= SECTOR_SIZE
        && size.is_multiple_of(SECTOR_SIZE)
        && in_storage(address)
        && end <= NWA_END
        && !(address < SETTINGS + SECTOR_SIZE && end > SETTINGS);
    if !structurally_valid {
        return None;
    }
    if magic == THEME_MAGIC && !valid_theme_checksum(address, size) {
        return None;
    }
    Some(size)
}

fn valid_theme_checksum(address: u32, reserved_size: u32) -> bool {
    let total_size = word(address, 8);
    let expected = word(address, 16);
    if total_size < u32::from(THEME_HEADER_SIZE)
        || total_size > reserved_size
        || slot_size(total_size) != Some(reserved_size)
    {
        return false;
    }
    let data = unsafe { core::slice::from_raw_parts(address as *const u8, total_size as usize) };
    let actual = data
        .iter()
        .enumerate()
        .fold(0x811c_9dc5, |hash, (index, &byte)| {
            let value = if (16..20).contains(&index) { 0 } else { byte };
            (hash ^ u32::from(value)).wrapping_mul(0x0100_0193)
        });
    actual == expected
}

fn overlaps(candidate: u32, end: u32) -> bool {
    let mut address = NWA_START;
    while in_storage(address) {
        if let Some(size) = occupied_size(address) {
            if address < end && address.saturating_add(size) > candidate {
                return true;
            }
        }
        address = match next_sector(address) {
            Some(next) => next,
            None => break,
        };
    }
    false
}

pub fn reserve(total_size: u32) -> Option<u32> {
    let needed = slot_size(total_size)?;
    for (start, end) in [(NWA_START, SETTINGS), (SETTINGS + SECTOR_SIZE, NWA_END)] {
        let mut address = start;
        while let Some(candidate_end) = address.checked_add(needed) {
            if candidate_end > end {
                break;
            }
            if !overlaps(address, candidate_end) {
                return Some(address);
            }
            address = address.checked_add(SECTOR_SIZE)?;
        }
    }
    None
}

pub fn record_start(target: u32) -> bool {
    let mut address = NWA_START;
    while in_storage(address) {
        if address == target {
            return occupied_size(address).is_some();
        }
        if let Some(size) = occupied_size(address) {
            address = address.saturating_add(size);
        } else {
            address = match next_sector(address) {
                Some(next) => next,
                None => break,
            };
        }
    }
    false
}

pub fn erase(mut address: u32, length: u32) -> Result<(), librecalc_abi::Error> {
    let end = address
        .checked_add(length)
        .ok_or(librecalc_abi::Error::EOVERFLOW)?;
    while address < end {
        crate::flash_update::erase_sector(address).map_err(|_| librecalc_abi::Error::EIO)?;
        if address.checked_add(SECTOR_SIZE) == Some(end) {
            break;
        }
        address = next_sector(address).ok_or(librecalc_abi::Error::EIO)?;
    }
    Ok(())
}
