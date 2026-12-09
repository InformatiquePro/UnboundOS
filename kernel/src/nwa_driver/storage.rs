//! NWA records, installation, enumeration, launch, and deletion.

use super::*;
use super::format::validate;
use super::relocation::relocate;
use super::runtime::prepare_runtime;

fn read_record(address: u32) -> Option<Record> {
    let record = unsafe { read_volatile(address as *const Record) };
    let end = address.checked_add(record.slot_size);
    let in_storage = end.is_some_and(|end| {
        (address >= NWA_START && end <= librecalc_abi::SETTINGS)
            || (address >= librecalc_abi::SETTINGS + SECTOR_SIZE && end <= NWA_END)
    });
    (record.magic == RECORD_MAGIC && record.version == RECORD_VERSION
        && record.slot_size >= SECTOR_SIZE && record.slot_size.is_multiple_of(SECTOR_SIZE)
        && record.payload_size.checked_add(RECORD_SIZE).is_some_and(|size| size <= record.slot_size)
        && in_storage).then_some(record)
}

fn next_sector(address: u32) -> Option<u32> {
    let next = address.checked_add(SECTOR_SIZE)?;
    if next == librecalc_abi::SETTINGS { Some(librecalc_abi::SETTINGS + SECTOR_SIZE) }
    else if next < NWA_END { Some(next) } else { None }
}

fn in_storage(address: u32) -> bool {
    (NWA_START..librecalc_abi::SETTINGS).contains(&address)
        || (librecalc_abi::SETTINGS + SECTOR_SIZE..NWA_END).contains(&address)
}

fn slot_size(payload_size: u32) -> Option<u32> {
    RECORD_SIZE.checked_add(payload_size)?.checked_next_multiple_of(SECTOR_SIZE)
}

fn overlaps_record(candidate: u32, end: u32) -> bool {
    let mut address = NWA_START;
    while in_storage(address) {
        if let Some(record) = read_record(address) {
            let record_end = address.saturating_add(record.slot_size);
            if address < end && record_end > candidate { return true; }
        }
        address = match next_sector(address) { Some(next) => next, None => break };
    }
    false
}

pub(crate) fn reserve(payload_size: u32) -> Option<u32> {
    let needed = slot_size(payload_size)?;
    for (range_start, range_end) in [
        (NWA_START, librecalc_abi::SETTINGS),
        (librecalc_abi::SETTINGS + SECTOR_SIZE, NWA_END),
    ] {
        let mut address = range_start;
        while let Some(end) = address.checked_add(needed) {
            if end > range_end { break; }
            if !overlaps_record(address, end) { return Some(address); }
            address = address.checked_add(SECTOR_SIZE)?;
        }
    }
    None
}

fn payload_bytes(address: u32, length: u32) -> &'static [u8] {
    unsafe { core::slice::from_raw_parts((address + RECORD_SIZE) as *const u8, length as usize) }
}

pub(crate) fn finalize(address: u32, length: u32) -> Result<(), Error> {
    let payload = payload_bytes(address, length);
    let meta = match validate(payload) {
        Ok(meta) => meta,
        Err(error) => { let _ = erase_range(address, slot_size(length).unwrap_or(SECTOR_SIZE)); return Err(error); }
    };
    if let Err(error) = relocate(address, payload) {
        let _ = erase_range(address, slot_size(length).unwrap_or(SECTOR_SIZE));
        return Err(error);
    }
    let slot_size = slot_size(length).ok_or(Error::EOVERFLOW)?;
    let record = Record { magic: RECORD_MAGIC, version: RECORD_VERSION, slot_size,
        payload_size: length, entry: meta.entry, ram_size: meta.ram_size,
        data_size: meta.data_size, bss_size: meta.bss_size, api_level: meta.api_level,
        name: meta.name, checksum: checksum(payload_bytes(address, length)), reserved: [u32::MAX; 46] };
    let raw = unsafe { core::slice::from_raw_parts((&record as *const Record).cast::<u8>(), size_of::<Record>()) };
    if flash_update::program(address, raw).is_err() {
        let _ = erase_range(address, slot_size);
        return Err(Error::EIO);
    }
    Ok(())
}

fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |hash, &byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

pub(crate) fn list(headers: &mut [NwaInfo]) -> u32 {
    let mut count = 0;
    let mut address = NWA_START;
    while in_storage(address) {
        if let Some(record) = read_record(address) {
            if checksum(payload_bytes(address, record.payload_size)) == record.checksum {
                if let Some(info) = headers.get_mut(count as usize) {
                    *info = NwaInfo { address, size: record.payload_size, ram_size: record.ram_size,
                        api_level: record.api_level, name: record.name };
                }
                count += 1;
            }
            address = address.saturating_add(record.slot_size);
        } else {
            address = match next_sector(address) { Some(next) => next, None => break };
        }
        if address == librecalc_abi::SETTINGS { address += SECTOR_SIZE; }
    }
    count
}

pub(crate) fn delete(owner: u32, address: u32) -> Result<(), Error> {
    if owner == 0 || !in_storage(address) { return Err(Error::EACCES); }
    let record = read_record(address).ok_or(Error::ENOENT)?;
    if crate::process::nwa_is_running(address) { return Err(Error::EBUSY); }
    erase_range(address, record.slot_size)
}

fn erase_range(mut address: u32, length: u32) -> Result<(), Error> {
    let end = address.checked_add(length).ok_or(Error::EOVERFLOW)?;
    while address < end {
        flash_update::erase_sector(address).map_err(|_| Error::EIO)?;
        address = next_sector(address).ok_or(Error::EIO)?;
    }
    Ok(())
}

pub(crate) fn launch(owner: u32, address: u32, next: &mut Option<usize>) -> Result<(), Error> {
    crate::process::clear_nwa_fault();
    let record = read_record(address).ok_or(Error::ENOENT)?;
    if checksum(payload_bytes(address, record.payload_size)) != record.checksum { return Err(Error::EIO); }
    *next = Some(crate::process::launch_nwa(owner, address, record.ram_size)?);
    Ok(())
}

pub(crate) fn prepare(owner: u32) -> Result<(), Error> {
    if crate::process::current().is_none_or(|(id, process)| id != owner || process.nwa_address == 0) {
        return Err(Error::EACCES);
    }
    let address = crate::process::nwa_current().ok_or(Error::ESRCH)?;
    let record = read_record(address).ok_or(Error::ENOENT)?;
    prepare_runtime(address, payload_bytes(address, record.payload_size))
}

pub(crate) fn entry(owner: u32) -> Result<u32, Error> {
    if crate::process::current().is_none_or(|(id, process)| id != owner || process.nwa_address == 0) {
        return Err(Error::EACCES);
    }
    let address = crate::process::nwa_current().ok_or(Error::ESRCH)?;
    let record = read_record(address).ok_or(Error::ENOENT)?;
    Ok((address + RECORD_SIZE + record.entry) | 1)
}
