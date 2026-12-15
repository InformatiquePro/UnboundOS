//! Validation and one-time relocation for native theme scripts.

use librecalc_abi::Error;

use crate::{flash_update, memory, process};

pub const ABI_VERSION: u8 = 1;
pub const NO_HOOK: u16 = 0xffff;

const ELF_HEADER: usize = 52;
const SECTION_HEADER: usize = 40;
const SYMBOL: usize = 16;
const REL: usize = 8;
const SHT_SYMTAB: u32 = 2;
const SHT_NOBITS: u32 = 8;
const SHT_REL: u32 = 9;
const SHF_WRITE: u32 = 1;
const SHF_EXECINSTR: u32 = 4;
const SHN_UNDEF: u16 = 0;
const SHN_ABS: u16 = 0xfff1;
const STB_WEAK: u8 = 2;
const STT_FUNC: u8 = 2;
const R_ARM_ABS32: u8 = 2;
const R_ARM_REL32: u8 = 3;
const R_ARM_THM_CALL: u8 = 10;
const R_ARM_THM_JUMP24: u8 = 30;
const R_ARM_PREL31: u8 = 42;
const MAX_SECTIONS: usize = 128;

#[derive(Clone, Copy)]
pub struct Descriptor {
    pub offset: u32,
    pub length: u32,
    pub on_load: u16,
    pub on_frame: u16,
    pub on_click: u16,
    pub abi: u8,
    pub reserved: u8,
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) -> Result<(), Error> {
    bytes
        .get_mut(offset..offset + 4)
        .ok_or(Error::EABI)?
        .copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn section(bytes: &[u8], table: usize, stride: usize, index: usize) -> Option<[u32; 10]> {
    let offset = table.checked_add(index.checked_mul(stride)?)?;
    let raw = bytes.get(offset..offset + SECTION_HEADER)?;
    Some([
        read_u32(raw, 0)?,
        read_u32(raw, 4)?,
        read_u32(raw, 8)?,
        read_u32(raw, 12)?,
        read_u32(raw, 16)?,
        read_u32(raw, 20)?,
        read_u32(raw, 24)?,
        read_u32(raw, 28)?,
        read_u32(raw, 32)?,
        read_u32(raw, 36)?,
    ])
}

fn tables(bytes: &[u8]) -> Result<(usize, usize, usize), Error> {
    if bytes.len() < ELF_HEADER
        || bytes.get(..6) != Some(b"\x7fELF\x01\x01")
        || read_u16(bytes, 16) != Some(1)
        || read_u16(bytes, 18) != Some(40)
        || read_u16(bytes, 40) != Some(ELF_HEADER as u16)
    {
        return Err(Error::EABI);
    }
    let table = read_u32(bytes, 32).ok_or(Error::EABI)? as usize;
    let stride = read_u16(bytes, 46).ok_or(Error::EABI)? as usize;
    let count = read_u16(bytes, 48).ok_or(Error::EABI)? as usize;
    let end = table
        .checked_add(stride.checked_mul(count).ok_or(Error::EOVERFLOW)?)
        .ok_or(Error::EOVERFLOW)?;
    if stride < SECTION_HEADER || count == 0 || count > MAX_SECTIONS || end > bytes.len() {
        return Err(Error::EABI);
    }
    Ok((table, stride, count))
}

fn hook_valid(bytes: &[u8], table: usize, stride: usize, count: usize, hook: u16) -> bool {
    hook == NO_HOOK
        || (0..count).any(|index| {
            let Some(section) = section(bytes, table, stride, index) else {
                return false;
            };
            let start = section[4];
            let Some(end) = start.checked_add(section[5]) else {
                return false;
            };
            section[2] & SHF_EXECINSTR != 0 && (start..end).contains(&u32::from(hook))
        })
}

pub fn validate(bundle: &[u8], descriptor: Descriptor) -> Result<(), Error> {
    let hooks = [descriptor.on_load, descriptor.on_frame, descriptor.on_click];
    if descriptor.abi != ABI_VERSION || descriptor.reserved != 0 {
        return Err(Error::EABI);
    }
    if descriptor.length == 0 {
        return (descriptor.offset == 0 && hooks.iter().all(|&hook| hook == NO_HOOK))
            .then_some(())
            .ok_or(Error::EABI);
    }
    let start = descriptor.offset as usize;
    let end = start
        .checked_add(descriptor.length as usize)
        .ok_or(Error::EOVERFLOW)?;
    if !descriptor.offset.is_multiple_of(4)
        || hooks.iter().all(|&hook| hook == NO_HOOK)
        || end > bundle.len()
    {
        return Err(Error::EABI);
    }
    let script = &bundle[start..end];
    let (table, stride, count) = tables(script)?;
    for index in 0..count {
        let current = section(script, table, stride, index).ok_or(Error::EABI)?;
        let offset = current[4] as usize;
        let size = current[5] as usize;
        let section_end = offset.checked_add(size).ok_or(Error::EOVERFLOW)?;
        if current[1] != SHT_NOBITS && section_end > script.len() {
            return Err(Error::EABI);
        }
        if current[2] & SHF_WRITE != 0 && size != 0 {
            return Err(Error::EACCES);
        }
    }
    for index in 0..count {
        let current = section(script, table, stride, index).ok_or(Error::EABI)?;
        let offset = current[4] as usize;
        let size = current[5] as usize;
        let section_end = offset.checked_add(size).ok_or(Error::EOVERFLOW)?;
        if current[1] == SHT_REL {
            if current[9] != REL as u32
                || !size.is_multiple_of(current[9] as usize)
                || current[6] as usize >= count
                || current[7] as usize >= count
            {
                return Err(Error::EABI);
            }
            let symbols = section(script, table, stride, current[6] as usize).ok_or(Error::EABI)?;
            let target = section(script, table, stride, current[7] as usize).ok_or(Error::EABI)?;
            if symbols[1] != SHT_SYMTAB
                || symbols[9] != SYMBOL as u32
                || !symbols[5].is_multiple_of(SYMBOL as u32)
            {
                return Err(Error::EABI);
            }
            for position in (offset..section_end).step_by(current[9] as usize) {
                let relocation = read_u32(script, position).ok_or(Error::EABI)?;
                let info = read_u32(script, position + 4).ok_or(Error::EABI)?;
                let kind = info as u8;
                if !matches!(
                    kind,
                    R_ARM_ABS32 | R_ARM_REL32 | R_ARM_THM_CALL | R_ARM_THM_JUMP24 | R_ARM_PREL31
                ) {
                    return Err(Error::ENOTSUP);
                }
                if relocation.checked_add(4).is_none_or(|end| end > target[5])
                    || info >> 8 >= symbols[5] / SYMBOL as u32
                {
                    return Err(Error::EABI);
                }
            }
        }
    }
    hooks
        .iter()
        .all(|&hook| hook_valid(script, table, stride, count, hook))
        .then_some(())
        .ok_or(Error::EABI)
}

fn branch_offset(first: u16, second: u16) -> i32 {
    let sign = ((first >> 10) & 1) as i32;
    let j1 = ((second >> 13) & 1) as i32;
    let j2 = ((second >> 11) & 1) as i32;
    let i1 = (!(j1 ^ sign) & 1) as i32;
    let i2 = (!(j2 ^ sign) & 1) as i32;
    let value = sign << 24
        | i1 << 23
        | i2 << 22
        | i32::from(first & 0x03ff) << 12
        | i32::from(second & 0x07ff) << 1;
    if sign != 0 {
        value | !0x01ff_ffff
    } else {
        value
    }
}

fn write_branch(bytes: &mut [u8], offset: usize, target: i32, call: bool) -> Result<(), Error> {
    if target & 1 != 0 || !(-0x0100_0000..=0x00ff_fffe).contains(&target) {
        return Err(Error::EOVERFLOW);
    }
    let first = read_u16(bytes, offset).ok_or(Error::EABI)?;
    let second = read_u16(bytes, offset + 2).ok_or(Error::EABI)?;
    let expected = if call { 0xd000 } else { 0x9000 };
    if first & 0xf800 != 0xf000 || second & 0xd000 != expected {
        return Err(Error::EABI);
    }
    let value = target as u32;
    let sign = value >> 24 & 1;
    let i1 = value >> 23 & 1;
    let i2 = value >> 22 & 1;
    let j1 = !(i1 ^ sign) & 1;
    let j2 = !(i2 ^ sign) & 1;
    let first = first & 0xf800 | (sign as u16) << 10 | (value >> 12) as u16 & 0x03ff;
    let second =
        second & 0xd000 | (j1 as u16) << 13 | (j2 as u16) << 11 | (value >> 1) as u16 & 0x07ff;
    bytes[offset..offset + 2].copy_from_slice(&first.to_le_bytes());
    bytes[offset + 2..offset + 4].copy_from_slice(&second.to_le_bytes());
    Ok(())
}

fn symbol_address(
    script: &[u8],
    raw: &[u8],
    table: usize,
    stride: usize,
    count: usize,
    base: u32,
) -> Result<u32, Error> {
    let value = read_u32(raw, 4).ok_or(Error::EABI)?;
    let info = *raw.get(12).ok_or(Error::EABI)?;
    let section_index = read_u16(raw, 14).ok_or(Error::EABI)?;
    if section_index == SHN_UNDEF {
        return (info >> 4 == STB_WEAK).then_some(0).ok_or(Error::ENOSYS);
    }
    if section_index == SHN_ABS {
        return Ok(value);
    }
    let target = section(script, table, stride, section_index as usize)
        .filter(|_| usize::from(section_index) < count)
        .ok_or(Error::EABI)?;
    let address = base
        .checked_add(target[4])
        .and_then(|address| address.checked_add(value))
        .ok_or(Error::EOVERFLOW)?;
    Ok(if info & 0x0f == STT_FUNC {
        address | 1
    } else {
        address
    })
}

fn relocate_script(script: &mut [u8], base: u32) -> Result<(), Error> {
    let (table, stride, count) = tables(script)?;
    for index in 0..count {
        let relocation = section(script, table, stride, index).ok_or(Error::EABI)?;
        if relocation[1] != SHT_REL {
            continue;
        }
        let target = section(script, table, stride, relocation[7] as usize).ok_or(Error::EABI)?;
        let symbols = section(script, table, stride, relocation[6] as usize).ok_or(Error::EABI)?;
        let start = relocation[4] as usize;
        let end = start
            .checked_add(relocation[5] as usize)
            .ok_or(Error::EOVERFLOW)?;
        for position in (start..end).step_by(relocation[9] as usize) {
            let target_offset = (target[4] as usize)
                .checked_add(read_u32(script, position).ok_or(Error::EABI)? as usize)
                .ok_or(Error::EOVERFLOW)?;
            let info = read_u32(script, position + 4).ok_or(Error::EABI)?;
            let symbol_offset = (symbols[4] as usize)
                .checked_add((info >> 8) as usize * SYMBOL)
                .ok_or(Error::EOVERFLOW)?;
            let raw: [u8; SYMBOL] = script
                .get(symbol_offset..symbol_offset + SYMBOL)
                .ok_or(Error::EABI)?
                .try_into()
                .map_err(|_| Error::EABI)?;
            let symbol = symbol_address(script, &raw, table, stride, count, base)?;
            let place = base
                .checked_add(target[4])
                .and_then(|address| address.checked_add(read_u32(script, position)?))
                .ok_or(Error::EOVERFLOW)?;
            let kind = info as u8;
            let relative = symbol.wrapping_sub(place);
            match kind {
                R_ARM_ABS32 => {
                    let value =
                        symbol.wrapping_add(read_u32(script, target_offset).ok_or(Error::EABI)?);
                    write_u32(script, target_offset, value)?;
                }
                R_ARM_REL32 => {
                    let value =
                        relative.wrapping_add(read_u32(script, target_offset).ok_or(Error::EABI)?);
                    write_u32(script, target_offset, value)?;
                }
                R_ARM_PREL31 => {
                    let value = relative
                        .wrapping_add(read_u32(script, target_offset).ok_or(Error::EABI)?)
                        & 0x7fff_ffff;
                    write_u32(script, target_offset, value)?;
                }
                R_ARM_THM_CALL | R_ARM_THM_JUMP24 => {
                    let first = read_u16(script, target_offset).ok_or(Error::EABI)?;
                    let second = read_u16(script, target_offset + 2).ok_or(Error::EABI)?;
                    let target = (symbol & !1)
                        .wrapping_sub(place)
                        .wrapping_add(branch_offset(first, second) as u32);
                    write_branch(script, target_offset, target as i32, kind == R_ARM_THM_CALL)?;
                }
                _ => return Err(Error::ENOTSUP),
            }
        }
    }
    Ok(())
}

fn projected_checksum(address: u32, total_size: u32, sector_offset: u32, sector: &[u8]) -> u32 {
    let flags = 1u16.to_le_bytes();
    (0..total_size).fold(0x811c_9dc5, |hash, index| {
        let value = match index {
            16..=19 => 0,
            22 => flags[0],
            23 => flags[1],
            _ if (sector_offset..sector_offset + crate::storage::SECTOR_SIZE).contains(&index) => {
                sector[(index - sector_offset) as usize]
            }
            _ => unsafe { ((address + index) as *const u8).read_volatile() },
        };
        (hash ^ u32::from(value)).wrapping_mul(0x0100_0193)
    })
}

fn load_sector(address: u32, sector: &mut [u8]) {
    unsafe {
        core::ptr::copy_nonoverlapping(address as *const u8, sector.as_mut_ptr(), sector.len());
    }
}

fn write_sector(address: u32, sector: &[u8]) -> Result<(), Error> {
    flash_update::erase_sector(address).map_err(|_| Error::EIO)?;
    flash_update::program(address, sector).map_err(|_| Error::EIO)
}

pub fn install(address: u32, total_size: u32, descriptor: Descriptor) -> Result<(), Error> {
    let bundle = unsafe { core::slice::from_raw_parts(address as *const u8, total_size as usize) };
    validate(bundle, descriptor)?;
    let allocation = process::alloc(0, crate::storage::SECTOR_SIZE as usize, true)?;
    let sector = unsafe {
        core::slice::from_raw_parts_mut(allocation as *mut u8, crate::storage::SECTOR_SIZE as usize)
    };
    let result = (|| {
        let script_sector =
            descriptor.offset / crate::storage::SECTOR_SIZE * crate::storage::SECTOR_SIZE;
        load_sector(address + script_sector, sector);
        if descriptor.length != 0 {
            let start = (descriptor.offset - script_sector) as usize;
            let end = start
                .checked_add(descriptor.length as usize)
                .ok_or(Error::EOVERFLOW)?;
            if end > sector.len() {
                return Err(Error::EOVERFLOW);
            }
            relocate_script(
                &mut sector[start..end],
                address
                    .checked_add(descriptor.offset)
                    .ok_or(Error::EOVERFLOW)?,
            )?;
        }
        if script_sector != 0 && descriptor.length != 0 {
            write_sector(address + script_sector, sector)?;
            load_sector(address, sector);
        }
        sector[22..24].copy_from_slice(&1u16.to_le_bytes());
        sector[16..20].fill(0);
        let value = projected_checksum(address, total_size, 0, sector);
        sector[16..20].copy_from_slice(&value.to_le_bytes());
        write_sector(address, sector)
    })();
    let _ = memory::free(0, allocation);
    result
}
