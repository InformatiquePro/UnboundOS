// SPDX-License-Identifier: GPL-3.0-only

//! The small part of the OSPI writer that must keep running while external flash is unmapped.

use core::ptr::{read_volatile, write_volatile};

use n0120_hardware::{EXTERNAL_FLASH_END, EXTERNAL_FLASH_START};
use stm32h7::stm32h725::OCTOSPI1;

const PAGE_SIZE: usize = 256;
const SECTOR_SIZE: u32 = 0x1_0000;
const TIMEOUT: usize = 1_000_000;

#[derive(Clone, Copy)]
pub enum Error {
    Address,
    Busy,
    Flash,
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
pub fn erase_sector(address: u32) -> Result<(), Error> {
    if address < EXTERNAL_FLASH_START
        || address >= EXTERNAL_FLASH_END
        || !(address - EXTERNAL_FLASH_START).is_multiple_of(SECTOR_SIZE)
    {
        return Err(Error::Address);
    }

    let saved = save_controller()?;
    write_command(0x06, None, &[], 0x0000_0001)?;
    write_command(0xD8, Some(address - EXTERNAL_FLASH_START), &[], 0x0000_2101)?;
    wait_flash_ready()?;
    restore_controller(saved)
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
pub fn program(address: u32, data: &[u8]) -> Result<(), Error> {
    let end = address
        .checked_add(data.len() as u32)
        .ok_or(Error::Address)?;
    if data.is_empty() || address < EXTERNAL_FLASH_START || end > EXTERNAL_FLASH_END {
        return Err(Error::Address);
    }

    let mut offset = 0;
    while offset < data.len() {
        let current = address + offset as u32;
        let length = (data.len() - offset).min(PAGE_SIZE - current as usize % PAGE_SIZE);
        let saved = save_controller()?;
        write_command(0x06, None, &[], 0x0000_0001)?;
        write_command(
            0x32,
            Some(current - EXTERNAL_FLASH_START),
            &data[offset..offset + length],
            0x0300_2101,
        )?;
        wait_flash_ready()?;
        restore_controller(saved)?;
        offset += length;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Controller {
    cr: u32,
    dlr: u32,
    tcr: u32,
    ccr: u32,
    abr: u32,
    ir: u32,
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn save_controller() -> Result<Controller, Error> {
    let ospi = unsafe { &*OCTOSPI1::ptr() };
    if !ospi.cr().read().en().is_enabled() || !ospi.cr().read().fmode().is_memory_mapped() {
        return Err(Error::Busy);
    }
    let saved = Controller {
        cr: ospi.cr().read().bits(),
        dlr: ospi.dlr().read().bits(),
        tcr: ospi.tcr().read().bits(),
        ccr: ospi.ccr().read().bits(),
        abr: ospi.abr().read().bits(),
        ir: ospi.ir().read().bits(),
    };
    ospi.cr().modify(|_, w| w.abort().requested());
    wait_controller_idle()?;
    write_command(0xFF, None, &[], 0x0000_0001)?;
    Ok(saved)
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn restore_controller(saved: Controller) -> Result<(), Error> {
    let ospi = unsafe { &*OCTOSPI1::ptr() };
    ospi.cr().write(|w| w.en().enabled());
    ospi.fcr().write(|w| unsafe { w.bits(0x1F) });
    ospi.dlr().write(|w| unsafe { w.bits(saved.dlr) });
    ospi.tcr().write(|w| unsafe { w.bits(saved.tcr) });
    ospi.ccr().write(|w| unsafe { w.bits(saved.ccr) });
    ospi.abr().write(|w| unsafe { w.bits(saved.abr) });
    ospi.cr().write(|w| unsafe { w.bits(saved.cr) });
    ospi.ir().write(|w| unsafe { w.bits(saved.ir) });
    cortex_m::asm::dsb();
    cortex_m::asm::isb();
    Ok(())
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn write_command(
    instruction: u8,
    address: Option<u32>,
    data: &[u8],
    configuration: u32,
) -> Result<(), Error> {
    let ospi = unsafe { &*OCTOSPI1::ptr() };
    ospi.fcr().write(|w| unsafe { w.bits(0x1F) });
    ospi.cr().write(|w| w.en().enabled());
    ospi.dlr()
        .write(|w| unsafe { w.bits(data.len().saturating_sub(1) as u32) });
    ospi.tcr().write(|w| unsafe { w.bits(0) });
    ospi.ccr().write(|w| unsafe { w.bits(configuration) });
    ospi.ir().write(|w| unsafe { w.bits(instruction as u32) });
    if let Some(address) = address {
        ospi.ar().write(|w| unsafe { w.bits(address) });
    }
    for byte in data {
        unsafe { write_volatile(ospi.dr().as_ptr().cast::<u8>(), *byte) };
    }
    wait_transfer()
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn wait_transfer() -> Result<(), Error> {
    let ospi = unsafe { &*OCTOSPI1::ptr() };
    for _ in 0..TIMEOUT {
        let status = ospi.sr().read();
        if status.tef().bit_is_set() {
            return Err(Error::Flash);
        }
        if status.tcf().bit_is_set() {
            ospi.fcr().write(|w| unsafe { w.bits(0x1F) });
            return wait_controller_idle();
        }
    }
    Err(Error::Busy)
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn wait_controller_idle() -> Result<(), Error> {
    let ospi = unsafe { &*OCTOSPI1::ptr() };
    for _ in 0..TIMEOUT {
        if ospi.sr().read().busy().bit_is_clear() {
            return Ok(());
        }
    }
    Err(Error::Busy)
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn wait_flash_ready() -> Result<(), Error> {
    for _ in 0..TIMEOUT {
        let status = read_status()?;
        if status & 1 == 0 {
            return Ok(());
        }
    }
    Err(Error::Busy)
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn read_status() -> Result<u8, Error> {
    let ospi = unsafe { &*OCTOSPI1::ptr() };
    ospi.fcr().write(|w| unsafe { w.bits(0x1F) });
    ospi.cr()
        .write(|w| w.en().enabled().fmode().indirect_read());
    ospi.dlr().write(|w| unsafe { w.bits(0) });
    ospi.tcr().write(|w| unsafe { w.bits(0) });
    ospi.ccr().write(|w| unsafe { w.bits(0x0000_0101) });
    ospi.ir().write(|w| unsafe { w.bits(0x05) });
    wait_transfer()?;
    Ok(unsafe { read_volatile(ospi.dr().as_ptr().cast::<u8>()) })
}
