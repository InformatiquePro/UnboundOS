//! NWA RAM layout and data/BSS initialization.

use super::format::{build_section_layout, elf_tables};
use super::shims::prepare_stdio;
use super::*;

pub(super) fn prepare_runtime(address: u32, bytes: &[u8]) -> Result<(), Error> {
    let (shoff, shentsize, shnum) = elf_tables(bytes)?;
    let mut bases = [0u32; MAX_SECTIONS];
    build_section_layout(
        bytes,
        shoff,
        shentsize,
        shnum,
        &mut bases,
        address.checked_add(RECORD_SIZE).ok_or(Error::EOVERFLOW)?,
    )?;
    for index in 0..shnum {
        let sh = section(bytes, shoff, shentsize, index).ok_or(Error::EABI)?;
        if sh[2] & SHF_WRITE == 0 || sh[5] == 0 {
            continue;
        }
        let destination = bases[index] as *mut u8;
        if sh[1] == SHT_NOBITS {
            unsafe {
                core::ptr::write_bytes(destination, 0, sh[5] as usize);
            }
        } else {
            let source = (address + RECORD_SIZE + sh[4]) as *const u8;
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
