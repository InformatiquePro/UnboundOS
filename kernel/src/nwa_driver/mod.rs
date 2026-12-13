// SPDX-License-Identifier: GPL-3.0-only
//! Split NWA loader shared by the kernel-facing compatibility facade.

use core::{mem::size_of, ptr::read_volatile};

use librecalc_abi::{Error, NWA_END, NWA_START, NwaInfo};

use crate::flash_update;

const SECTOR_SIZE: u32 = 0x1_0000;
const RECORD_SIZE: u32 = 0x100;
const RECORD_MAGIC: u32 = u32::from_le_bytes(*b"UNWA");
const RECORD_VERSION: u32 = 6;
const ELF_HEADER: usize = 52;
const SECTION_HEADER: usize = 40;
const SYMBOL: usize = 16;
const REL: usize = 8;
const SHT_PROGBITS: u32 = 1;
const SHT_SYMTAB: u32 = 2;
const SHT_STRTAB: u32 = 3;
const SHT_NOBITS: u32 = 8;
const SHT_REL: u32 = 9;
const SHF_WRITE: u32 = 1;
const SHF_ALLOC: u32 = 2;
const SHN_UNDEF: u16 = 0;
const R_ARM_ABS32: u8 = 2;
const R_ARM_REL32: u8 = 3;
const R_ARM_THM_CALL: u8 = 10;
const R_ARM_THM_JUMP24: u8 = 30;
const R_ARM_PREL31: u8 = 42;
const R_ARM_THM_MOVW_ABS_NC: u8 = 47;
const R_ARM_THM_MOVT_ABS: u8 = 48;
const STB_WEAK: u8 = 2;
const STT_FUNC: u8 = 2;
const NWA_RAM_BASE: u32 = 0x2402_7000;
const NWA_RAM_END: u32 = 0x2405_0000;
const NWA_SHIM_DATA_SIZE: u32 = 0x500;
const NWA_SHIM_DATA: u32 = NWA_RAM_END - NWA_SHIM_DATA_SIZE;
const NWA_EXTERNAL_DATA: u32 = NWA_SHIM_DATA + 0x200;
const NWA_EXTERNAL_DATA_SIZE: u32 = 0;
const FLASH_SECTOR_SIZE: usize = 0x1_0000;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EadkRect {
    pub(crate) x: u16,
    pub(crate) y: u16,
    pub(crate) width: u16,
    pub(crate) height: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Record {
    magic: u32,
    version: u32,
    slot_size: u32,
    payload_size: u32,
    entry: u32,
    ram_size: u32,
    data_size: u32,
    bss_size: u32,
    api_level: u32,
    name: [u8; 32],
    checksum: u32,
    reserved: [u32; 46],
}

const _: () = assert!(size_of::<Record>() == RECORD_SIZE as usize);

#[derive(Clone, Copy)]
struct Meta {
    entry: u32,
    ram_size: u32,
    data_size: u32,
    bss_size: u32,
    api_level: u32,
    name: [u8; 32],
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

fn section(bytes: &[u8], shoff: usize, shentsize: usize, index: usize) -> Option<[u32; 10]> {
    let offset = shoff.checked_add(index.checked_mul(shentsize)?)?;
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

fn string_at(table: &[u8], offset: usize) -> Option<&[u8]> {
    let tail = table.get(offset..)?;
    Some(&tail[..tail.iter().position(|&byte| byte == 0)?])
}

fn align_ram_offset(offset: u32, alignment: u32) -> Result<u32, Error> {
    let alignment = alignment.max(1);
    if !alignment.is_power_of_two() {
        return Err(Error::EABI);
    }
    offset
        .checked_add(alignment - 1)
        .map(|value| value & !(alignment - 1))
        .ok_or(Error::EOVERFLOW)
}

mod encoding;
mod format;
mod relocation;
mod runtime;
mod shims;
mod storage;

pub(crate) use runtime::{heap_end, runtime_base, runtime_capacity};
pub(crate) use shims::draw_string;
pub(crate) use storage::{delete, entry, finalize, launch, list, prepare, reserve};
