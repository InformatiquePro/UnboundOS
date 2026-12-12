//! ARM relocation decoding and NOR-sector reconstruction.

use super::format::{build_section_layout, elf_tables, symbol_address};
use super::*;

fn read_u32_at(bytes: &[u8], offset: usize) -> Result<u32, Error> {
    read_u32(bytes, offset).ok_or(Error::EABI)
}

fn write_u32_at(bytes: &mut [u8], offset: usize, value: u32) -> Result<(), Error> {
    bytes
        .get_mut(offset..offset + 4)
        .ok_or(Error::EABI)?
        .copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn branch_offset(word1: u16, word2: u16) -> i32 {
    let s = ((word1 >> 10) & 1) as i32;
    let j1 = ((word2 >> 13) & 1) as i32;
    let j2 = ((word2 >> 11) & 1) as i32;
    let i1 = (!(j1 ^ s) & 1) as i32;
    let i2 = (!(j2 ^ s) & 1) as i32;
    let value = (s << 24)
        | (i1 << 23)
        | (i2 << 22)
        | (((word1 & 0x03ff) as i32) << 12)
        | (((word2 & 0x07ff) as i32) << 1);
    if s != 0 { value | !0x01ff_ffff } else { value }
}

fn write_branch(bytes: &mut [u8], offset: usize, target: i32, call: bool) -> Result<(), Error> {
    if target & 1 != 0 || !(-0x0100_0000..=0x00ff_fffe).contains(&target) {
        return Err(Error::EOVERFLOW);
    }
    let word1 = u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or(Error::EABI)?
            .try_into()
            .unwrap(),
    );
    let word2 = u16::from_le_bytes(
        bytes
            .get(offset + 2..offset + 4)
            .ok_or(Error::EABI)?
            .try_into()
            .unwrap(),
    );
    let expected = if call { 0xd000 } else { 0x9000 };
    if word1 & 0xf800 != 0xf000 || word2 & 0xd000 != expected {
        return Err(Error::EABI);
    }
    let value = target as u32;
    let s = (value >> 24) & 1;
    let i1 = (value >> 23) & 1;
    let i2 = (value >> 22) & 1;
    let j1 = (!(i1 ^ s)) & 1;
    let j2 = (!(i2 ^ s)) & 1;
    let first = (word1 & 0xf800) | ((s as u16) << 10) | (((value >> 12) as u16) & 0x03ff);
    let second = (word2 & 0xd000)
        | ((j1 as u16) << 13)
        | ((j2 as u16) << 11)
        | (((value >> 1) as u16) & 0x07ff);
    bytes[offset..offset + 2].copy_from_slice(&first.to_le_bytes());
    bytes[offset + 2..offset + 4].copy_from_slice(&second.to_le_bytes());
    Ok(())
}

fn stage_sector(
    bytes: &[u8],
    payload_address: u32,
    sector_address: u32,
    buffer: &mut [u8],
) -> Result<(usize, usize), Error> {
    if buffer.len() != FLASH_SECTOR_SIZE {
        return Err(Error::EINVAL);
    }
    buffer.fill(0xff);
    let payload_end = payload_address
        .checked_add(bytes.len() as u32)
        .ok_or(Error::EOVERFLOW)?;
    let sector_end = sector_address
        .checked_add(FLASH_SECTOR_SIZE as u32)
        .ok_or(Error::EOVERFLOW)?;
    let start = payload_address.max(sector_address);
    let end = payload_end.min(sector_end);
    if start >= end {
        return Err(Error::EABI);
    }
    let source_start = (start - payload_address) as usize;
    let source_end = (end - payload_address) as usize;
    let destination = (start - sector_address) as usize;
    buffer[destination..destination + source_end - source_start]
        .copy_from_slice(bytes.get(source_start..source_end).ok_or(Error::EABI)?);
    Ok((
        payload_address.saturating_sub(sector_address) as usize,
        (end - sector_address) as usize,
    ))
}

const MAX_RELOCATION_SECTORS: usize = 256;

fn add_sector(
    sectors: &mut [u32; MAX_RELOCATION_SECTORS],
    count: &mut usize,
    sector: u32,
) -> Result<(), Error> {
    if sectors[..*count].contains(&sector) {
        return Ok(());
    }
    let slot = sectors.get_mut(*count).ok_or(Error::ENOMEM)?;
    *slot = sector;
    *count += 1;
    Ok(())
}

fn collect_relocation_sectors(
    bytes: &[u8],
    shoff: usize,
    shentsize: usize,
    shnum: usize,
    payload_address: u32,
) -> Result<([u32; MAX_RELOCATION_SECTORS], usize), Error> {
    let mut targets = [0u32; MAX_RELOCATION_SECTORS];
    let mut target_count = 0;
    for index in 0..shnum {
        let relocation = section(bytes, shoff, shentsize, index).ok_or(Error::EABI)?;
        if relocation[1] != SHT_REL {
            continue;
        }
        let target_index = relocation[7] as usize;
        let target = section(bytes, shoff, shentsize, target_index).ok_or(Error::EABI)?;
        let start = relocation[4] as usize;
        let end = start
            .checked_add(relocation[5] as usize)
            .ok_or(Error::EOVERFLOW)?;
        for rel in (start..end).step_by(REL) {
            let offset = read_u32_at(bytes, rel)? as usize;
            let target_offset = (target[4] as usize)
                .checked_add(offset)
                .ok_or(Error::EOVERFLOW)?;
            if offset
                .checked_add(4)
                .is_none_or(|value| value > target[5] as usize)
                || target_offset
                    .checked_add(4)
                    .is_none_or(|value| value > bytes.len())
            {
                return Err(Error::EABI);
            }
            if target_offset > 0x00ff_ffff {
                return Err(Error::EOVERFLOW);
            }
            let target_address = payload_address
                .checked_add(target_offset as u32)
                .ok_or(Error::EOVERFLOW)?;
            add_sector(
                &mut targets,
                &mut target_count,
                target_address & !(FLASH_SECTOR_SIZE as u32 - 1),
            )?;
        }
    }
    Ok((targets, target_count))
}

fn has_incoming_dependency(
    bytes: &[u8],
    shoff: usize,
    shentsize: usize,
    shnum: usize,
    candidate: u32,
    payload_address: u32,
    targets: &[u32; MAX_RELOCATION_SECTORS],
    target_count: usize,
    remaining: &[bool; MAX_RELOCATION_SECTORS],
) -> Result<bool, Error> {
    for index in 0..shnum {
        let relocation = section(bytes, shoff, shentsize, index).ok_or(Error::EABI)?;
        if relocation[1] != SHT_REL || relocation[5] == 0 {
            continue;
        }
        let metadata_start = payload_address
            .checked_add(relocation[4])
            .ok_or(Error::EOVERFLOW)?;
        let metadata_end = metadata_start
            .checked_add(relocation[5])
            .ok_or(Error::EOVERFLOW)?;
        let metadata_first = metadata_start & !(FLASH_SECTOR_SIZE as u32 - 1);
        let metadata_last = (metadata_end - 1) & !(FLASH_SECTOR_SIZE as u32 - 1);
        if candidate < metadata_first || candidate > metadata_last {
            continue;
        }

        let target = section(bytes, shoff, shentsize, relocation[7] as usize).ok_or(Error::EABI)?;
        let start = relocation[4] as usize;
        let end = start
            .checked_add(relocation[5] as usize)
            .ok_or(Error::EOVERFLOW)?;
        for rel in (start..end).step_by(REL) {
            let target_offset = (target[4] as usize)
                .checked_add(read_u32_at(bytes, rel)? as usize)
                .ok_or(Error::EOVERFLOW)?;
            let target_sector = payload_address
                .checked_add(target_offset as u32)
                .ok_or(Error::EOVERFLOW)?
                & !(FLASH_SECTOR_SIZE as u32 - 1);
            if target_sector != candidate
                && targets[..target_count]
                    .iter()
                    .enumerate()
                    .any(|(target_index, &known)| remaining[target_index] && known == target_sector)
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn apply_sector_relocations(
    bytes: &[u8],
    shoff: usize,
    shentsize: usize,
    shnum: usize,
    bases: &[u32; MAX_SECTIONS],
    payload_address: u32,
    sector_address: u32,
    buffer: &mut [u8],
) -> Result<(), Error> {
    let sector_end = sector_address + FLASH_SECTOR_SIZE as u32;
    for index in 0..shnum {
        let relocation = section(bytes, shoff, shentsize, index).ok_or(Error::EABI)?;
        if relocation[1] != SHT_REL {
            continue;
        }
        let target_index = relocation[7] as usize;
        let target = section(bytes, shoff, shentsize, target_index).ok_or(Error::EABI)?;
        let symbols =
            section(bytes, shoff, shentsize, relocation[6] as usize).ok_or(Error::EABI)?;
        let start = relocation[4] as usize;
        let end = start
            .checked_add(relocation[5] as usize)
            .ok_or(Error::EOVERFLOW)?;
        for rel in (start..end).step_by(REL) {
            let target_offset = (target[4] as usize)
                .checked_add(read_u32_at(bytes, rel)? as usize)
                .ok_or(Error::EOVERFLOW)?;
            let physical = payload_address
                .checked_add(target_offset as u32)
                .ok_or(Error::EOVERFLOW)?;
            if physical < sector_address || physical + 4 > sector_end {
                continue;
            }
            let info = read_u32_at(bytes, rel + 4)?;
            let kind = (info & 0xff) as u8;
            let symbol_index = (info >> 8) as usize;
            let symbol_offset = (symbols[4] as usize)
                .checked_add(symbol_index.checked_mul(SYMBOL).ok_or(Error::EOVERFLOW)?)
                .ok_or(Error::EOVERFLOW)?;
            let raw = bytes
                .get(symbol_offset..symbol_offset + SYMBOL)
                .ok_or(Error::EABI)?;
            let symbol = symbol_address(bytes, raw, bases)?;
            let place = bases[target_index]
                .checked_add(read_u32_at(bytes, rel)?)
                .ok_or(Error::EOVERFLOW)?;
            let value = match kind {
                R_ARM_ABS32 => symbol,
                R_ARM_REL32 | R_ARM_PREL31 => symbol.wrapping_sub(place),
                R_ARM_THM_CALL | R_ARM_THM_JUMP24 => (symbol & !1).wrapping_sub(place),
                _ => return Err(Error::ENOTSUP),
            };
            let offset = (physical - sector_address) as usize;
            match kind {
                R_ARM_ABS32 | R_ARM_REL32 => write_u32_at(
                    buffer,
                    offset,
                    value.wrapping_add(read_u32_at(buffer, offset)?),
                )?,
                R_ARM_PREL31 => write_u32_at(
                    buffer,
                    offset,
                    value.wrapping_add(read_u32_at(buffer, offset)?) & 0x7fff_ffff,
                )?,
                R_ARM_THM_CALL | R_ARM_THM_JUMP24 => {
                    let first = u16::from_le_bytes(
                        buffer
                            .get(offset..offset + 2)
                            .ok_or(Error::EABI)?
                            .try_into()
                            .unwrap(),
                    );
                    let second = u16::from_le_bytes(
                        buffer
                            .get(offset + 2..offset + 4)
                            .ok_or(Error::EABI)?
                            .try_into()
                            .unwrap(),
                    );
                    let target = value.wrapping_add(branch_offset(first, second) as u32);
                    write_branch(buffer, offset, target as i32, kind == R_ARM_THM_CALL)?;
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(())
}

pub(super) fn relocate(address: u32, bytes: &[u8]) -> Result<(), Error> {
    let (shoff, shentsize, shnum) = elf_tables(bytes)?;
    let mut bases = [0u32; MAX_SECTIONS];
    let payload_address = address.checked_add(RECORD_SIZE).ok_or(Error::EOVERFLOW)?;
    build_section_layout(bytes, shoff, shentsize, shnum, &mut bases, payload_address)?;
    let (targets, target_count) =
        collect_relocation_sectors(bytes, shoff, shentsize, shnum, payload_address)?;
    if target_count == 0 {
        return Ok(());
    }
    let buffer_address = crate::process::alloc(0, FLASH_SECTOR_SIZE, true)?;
    let buffer =
        unsafe { core::slice::from_raw_parts_mut(buffer_address as *mut u8, FLASH_SECTOR_SIZE) };
    let mut remaining = [false; MAX_RELOCATION_SECTORS];
    remaining[..target_count].fill(true);
    let result = (|| {
        for _ in 0..target_count {
            let mut selected = None;
            for index in 0..target_count {
                if remaining[index]
                    && !has_incoming_dependency(
                        bytes,
                        shoff,
                        shentsize,
                        shnum,
                        targets[index],
                        payload_address,
                        &targets,
                        target_count,
                        &remaining,
                    )?
                {
                    selected = Some(index);
                    break;
                }
            }
            let index = selected.ok_or(Error::EABI)?;
            let sector_address = targets[index];
            let (program_start, program_end) =
                stage_sector(bytes, payload_address, sector_address, buffer)?;
            apply_sector_relocations(
                bytes,
                shoff,
                shentsize,
                shnum,
                &bases,
                payload_address,
                sector_address,
                buffer,
            )?;
            flash_update::erase_sector(sector_address).map_err(|_| Error::EIO)?;
            flash_update::program(
                sector_address + program_start as u32,
                &buffer[program_start..program_end],
            )
            .map_err(|_| Error::EIO)?;
            remaining[index] = false;
        }
        Ok(())
    })();
    let _ = crate::memory::free(0, buffer_address);
    result
}
