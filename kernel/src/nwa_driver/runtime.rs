//! NWA RAM layout and data/BSS initialization.

use super::format::elf_tables;
use super::shims::prepare_stdio;
use super::*;

pub(super) fn prepare_runtime(address: u32, bytes: &[u8]) -> Result<(), Error> {
    let (shoff, shentsize, shnum) = elf_tables(bytes)?;
    let mut ram_offset = 0u32;
    for index in 0..shnum {
        let sh = section(bytes, shoff, shentsize, index).ok_or(Error::EABI)?;
        if sh[2] & SHF_WRITE == 0 {
            continue;
        }
        ram_offset = align_ram_offset(ram_offset, sh[8])?;
        let destination = NWA_RAM_BASE
            .checked_add(ram_offset)
            .ok_or(Error::EOVERFLOW)? as *mut u8;
        ram_offset = ram_offset.checked_add(sh[5]).ok_or(Error::EOVERFLOW)?;
        if ram_offset > NWA_SHIM_DATA - NWA_RAM_BASE {
            return Err(Error::ENOMEM);
        }
        if sh[5] == 0 {
            continue;
        } else if sh[1] == SHT_NOBITS {
            unsafe {
                core::ptr::write_bytes(destination, 0, sh[5] as usize);
            }
        } else {
            let source = address
                .checked_add(RECORD_SIZE)
                .and_then(|base| base.checked_add(sh[4]))
                .ok_or(Error::EOVERFLOW)? as *const u8;
            unsafe {
                core::ptr::copy_nonoverlapping(source, destination, sh[5] as usize);
            }
        }
    }
    prepare_stdio();
    Ok(())
}

pub(crate) fn runtime_base() -> u32 {
    NWA_RAM_BASE
}

pub(crate) fn runtime_capacity() -> u32 {
    NWA_RAM_END - NWA_RAM_BASE
}

pub(crate) fn heap_end() -> u32 {
    NWA_SHIM_DATA
}
