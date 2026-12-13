//! ELF/NWA format validation, section layout, and symbol resolution.

use super::*;

fn supported_symbol(name: &[u8]) -> bool {
    matches!(
        name,
        b"eadk_display_draw_string"
            | b"eadk_display_push_rect"
            | b"eadk_display_push_rect_uniform"
            | b"eadk_display_pull_rect"
            | b"eadk_display_wait_for_vblank"
            | b"eadk_event_get"
            | b"eadk_keyboard_scan"
            | b"eadk_random"
            | b"eadk_timing_millis"
            | b"eadk_timing_usleep"
            | b"eadk_timing_msleep"
            | b"eadk_external_data"
            | b"eadk_external_data_size"
            | b"_sbrk"
            | b"_heap_start"
            | b"_heap_end"
            | b"_data_section_start_ram"
            | b"_data_section_end_ram"
            | b"_bss_section_start_ram"
            | b"_bss_section_end_ram"
    )
}

pub(super) fn validate(bytes: &[u8]) -> Result<Meta, Error> {
    if bytes.len() < ELF_HEADER
        || bytes.get(..4) != Some(b"\x7fELF")
        || bytes[4] != 1
        || bytes[5] != 1
        || read_u16(bytes, 16) != Some(1)
        || read_u16(bytes, 18) != Some(40)
        || read_u32(bytes, 28) != Some(0)
        || read_u16(bytes, 40) != Some(ELF_HEADER as u16)
        || read_u16(bytes, 46) != Some(SECTION_HEADER as u16)
    {
        return Err(Error::EABI);
    }

    let (shoff, shentsize, shnum) = elf_tables(bytes)?;
    let shstrndx = read_u16(bytes, 50).ok_or(Error::EABI)? as usize;
    if shstrndx >= shnum {
        return Err(Error::EABI);
    }
    let shstr = section(bytes, shoff, shentsize, shstrndx).ok_or(Error::EABI)?;
    if shstr[1] == SHT_NOBITS {
        return Err(Error::EABI);
    }
    let shstr_start = shstr[4] as usize;
    let shstr_end = shstr_start
        .checked_add(shstr[5] as usize)
        .ok_or(Error::EOVERFLOW)?;
    let section_strings = bytes.get(shstr_start..shstr_end).ok_or(Error::EABI)?;
    let mut symbol_section = None;
    let mut string_section = None;
    let mut writable_size = 0u32;
    let mut bss_size = 0u32;
    let mut name = [0; 32];
    let mut api_level = 0;
    for index in 0..shnum {
        let sh = section(bytes, shoff, shentsize, index).ok_or(Error::EABI)?;
        let kind = sh[1];
        let offset = sh[4] as usize;
        let size = sh[5] as usize;
        let end = offset.checked_add(size).ok_or(Error::EOVERFLOW)?;
        if kind != SHT_NOBITS && end > bytes.len() {
            return Err(Error::EABI);
        }
        let section_name = string_at(section_strings, sh[0] as usize).ok_or(Error::EABI)?;
        if section_name == b".rodata.eadk_app_name" && kind != SHT_NOBITS {
            let app_name =
                string_at(bytes.get(offset..end).ok_or(Error::EABI)?, 0).ok_or(Error::EABI)?;
            let length = app_name.len().min(name.len() - 1);
            name[..length].copy_from_slice(&app_name[..length]);
        }
        if section_name == b".rodata.eadk_api_level" && kind != SHT_NOBITS {
            api_level = read_u32(bytes, offset).ok_or(Error::EABI)?;
        }
        if kind == SHT_SYMTAB {
            if sh[9] < SYMBOL as u32 || !size.is_multiple_of(SYMBOL) {
                return Err(Error::EABI);
            }
            symbol_section = Some(sh);
        } else if kind == SHT_STRTAB {
            string_section.get_or_insert(sh);
        } else if kind == SHT_REL {
            if sh[9] < REL as u32 || !size.is_multiple_of(REL) || sh[7] as usize >= shnum {
                return Err(Error::EABI);
            }
            let target = section(bytes, shoff, shentsize, sh[7] as usize).ok_or(Error::EABI)?;
            if target[2] & SHF_ALLOC != 0 {
                for entry in bytes.get(offset..end).ok_or(Error::EABI)?.chunks_exact(REL) {
                    let kind = read_u32(entry, 4).ok_or(Error::EABI)? as u8;
                    if !matches!(
                        kind,
                        R_ARM_ABS32
                            | R_ARM_REL32
                            | R_ARM_THM_CALL
                            | R_ARM_THM_JUMP24
                            | R_ARM_PREL31
                            | R_ARM_THM_MOVW_ABS_NC
                            | R_ARM_THM_MOVT_ABS
                    ) {
                        return Err(Error::ENOTSUP);
                    }
                }
            }
        }
        if sh[2] & SHF_WRITE != 0 {
            writable_size = align_ram_offset(writable_size, sh[8])?;
            writable_size = writable_size.checked_add(sh[5]).ok_or(Error::EOVERFLOW)?;
            if kind == SHT_NOBITS {
                bss_size = bss_size.checked_add(sh[5]).ok_or(Error::EOVERFLOW)?;
            }
        }
    }
    if writable_size > NWA_SHIM_DATA - NWA_RAM_BASE {
        return Err(Error::ENOMEM);
    }
    let sym = symbol_section.ok_or(Error::EABI)?;
    let strings = section(bytes, shoff, shentsize, sym[6] as usize)
        .or(string_section)
        .ok_or(Error::EABI)?;
    let sym_string_bytes = bytes
        .get(strings[4] as usize..(strings[4] + strings[5]) as usize)
        .ok_or(Error::EABI)?;
    let symbols = bytes
        .get(sym[4] as usize..(sym[4] + sym[5]) as usize)
        .ok_or(Error::EABI)?;
    let mut entry = None;
    for raw in symbols.chunks_exact(SYMBOL) {
        let name_offset = read_u32(raw, 0).ok_or(Error::EABI)? as usize;
        let value = read_u32(raw, 4).ok_or(Error::EABI)?;
        let section_index = read_u16(raw, 14).ok_or(Error::EABI)?;
        let symbol_name = string_at(sym_string_bytes, name_offset).ok_or(Error::EABI)?;
        if (symbol_name == b"main" || symbol_name == b"eadk_main") && section_index != SHN_UNDEF {
            entry = Some((section_index as usize, value));
        }
        if symbol_name == b"eadk_app_name" && section_index != SHN_UNDEF {
            let sh = section(bytes, shoff, shentsize, section_index as usize).ok_or(Error::EABI)?;
            let start = (sh[4] as usize)
                .checked_add(value as usize)
                .ok_or(Error::EOVERFLOW)?;
            let app_name = string_at(bytes, start).ok_or(Error::EABI)?;
            let length = app_name.len().min(name.len() - 1);
            name[..length].copy_from_slice(&app_name[..length]);
        }
        if symbol_name == b"eadk_api_level" && section_index != SHN_UNDEF {
            let sh = section(bytes, shoff, shentsize, section_index as usize).ok_or(Error::EABI)?;
            api_level = read_u32(
                bytes,
                (sh[4] as usize)
                    .checked_add(value as usize)
                    .ok_or(Error::EOVERFLOW)?,
            )
            .ok_or(Error::EABI)?;
        }
        if section_index == SHN_UNDEF && !symbol_name.is_empty() {
            let binding = raw[12] >> 4;
            if binding != STB_WEAK && !supported_symbol(symbol_name) {
                return Err(Error::ENOSYS);
            }
        }
    }
    let (entry_section, entry_value) = entry.ok_or(Error::EABI)?;
    let entry_section_header =
        section(bytes, shoff, shentsize, entry_section).ok_or(Error::EABI)?;
    let entry = entry_section_header[4]
        .checked_add(entry_value)
        .ok_or(Error::EOVERFLOW)?;
    if name[0] == 0 {
        return Err(Error::EABI);
    }
    Ok(Meta {
        entry,
        ram_size: writable_size,
        data_size: writable_size - bss_size,
        bss_size,
        api_level,
        name,
    })
}

pub(super) fn elf_tables(bytes: &[u8]) -> Result<(usize, usize, usize), Error> {
    let shoff = read_u32(bytes, 32).ok_or(Error::EABI)? as usize;
    let shentsize = read_u16(bytes, 46).ok_or(Error::EABI)? as usize;
    let shnum = read_u16(bytes, 48).ok_or(Error::EABI)? as usize;
    if shentsize < SECTION_HEADER || shnum == 0 {
        return Err(Error::EABI);
    }
    shoff
        .checked_add(shentsize.checked_mul(shnum).ok_or(Error::EOVERFLOW)?)
        .filter(|&end| end <= bytes.len())
        .map(|_| (shoff, shentsize, shnum))
        .ok_or(Error::EABI)
}

pub(super) fn build_section_layout(
    bytes: &[u8],
    shoff: usize,
    shentsize: usize,
    shnum: usize,
    bases: &mut [u32],
    payload_base: u32,
) -> Result<(), Error> {
    if bases.len() < shnum {
        return Err(Error::ENOMEM);
    }
    let mut ram_offset = 0u32;
    for (index, base) in bases.iter_mut().enumerate().take(shnum) {
        let sh = section(bytes, shoff, shentsize, index).ok_or(Error::EABI)?;
        if sh[1] == SHT_NOBITS && sh[5] != 0 && sh[2] & SHF_WRITE == 0 {
            return Err(Error::EABI);
        }
        if sh[2] & SHF_WRITE != 0 {
            ram_offset = align_ram_offset(ram_offset, sh[8])?;
            *base = NWA_RAM_BASE
                .checked_add(ram_offset)
                .ok_or(Error::EOVERFLOW)?;
            ram_offset = ram_offset.checked_add(sh[5]).ok_or(Error::EOVERFLOW)?;
        } else if sh[1] == SHT_PROGBITS || sh[5] != 0 {
            *base = payload_base.checked_add(sh[4]).ok_or(Error::EOVERFLOW)?;
        }
    }
    if ram_offset > NWA_SHIM_DATA - NWA_RAM_BASE {
        return Err(Error::ENOMEM);
    }
    Ok(())
}

pub(super) fn symbol_address(bytes: &[u8], raw: &[u8], bases: &[u32]) -> Result<u32, Error> {
    let value = read_u32(raw, 4).ok_or(Error::EABI)?;
    let binding = raw[12] >> 4;
    let symbol_type = raw[12] & 0x0f;
    let section_index = read_u16(raw, 14).ok_or(Error::EABI)?;
    if section_index == SHN_UNDEF {
        let name_offset = read_u32(raw, 0).ok_or(Error::EABI)? as usize;
        let (shoff, shentsize, shnum) = elf_tables(bytes)?;
        let sym = (0..shnum)
            .find_map(|index| {
                section(bytes, shoff, shentsize, index).filter(|sh| sh[1] == SHT_SYMTAB)
            })
            .ok_or(Error::EABI)?;
        let strings = section(bytes, shoff, shentsize, sym[6] as usize).ok_or(Error::EABI)?;
        let table = bytes
            .get(strings[4] as usize..(strings[4] + strings[5]) as usize)
            .ok_or(Error::EABI)?;
        let name = string_at(table, name_offset).ok_or(Error::EABI)?;
        return match super::shims::shim_address(name) {
            Some(address) => Ok(if symbol_type == STT_FUNC {
                address | 1
            } else {
                address
            }),
            None if binding == STB_WEAK && symbol_type != STT_FUNC => Ok(0),
            None => Err(Error::ENOSYS),
        };
    }
    if section_index == 0xfff1 {
        return Ok(if symbol_type == STT_FUNC {
            value | 1
        } else {
            value
        });
    }
    let base = *bases.get(section_index as usize).ok_or(Error::EABI)?;
    let address = base.checked_add(value).ok_or(Error::EOVERFLOW)?;
    Ok(if symbol_type == STT_FUNC {
        address | 1
    } else {
        address
    })
}
