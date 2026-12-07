// SPDX-License-Identifier: GPL-3.0-only

//! The small part of the OSPI writer that must keep running while external flash is unmapped.

use core::ptr::{read_volatile, write_volatile};

use cortex_m::peripheral::{DCB, DWT};
use n0120_hardware::{EXTERNAL_FLASH_END, EXTERNAL_FLASH_START, FAST_CPU_MHZ};
use stm32h7::stm32h725::OCTOSPI1;

const PAGE_SIZE: usize = 256;
const SECTOR_SIZE: u32 = 0x1_0000;
const TIMEOUT: usize = 1_000_000;
// Fallback for a silicon/clock state where DWT does not advance. It is a
// stalled-counter guard, not a limit on normal Flash busy time: sector erase
// may legitimately need much longer than a page program.
const DWT_STALL_LIMIT: usize = 1024;

#[derive(Clone, Copy)]
pub enum Error {
    Address,
    ControllerBusy,
    Transfer,
    FlashBusy,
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

    let mut saved = Controller {
        cr: 0,
        dlr: 0,
        tcr: 0,
        ccr: 0,
        abr: 0,
        ir: 0,
    };
    save_controller(&mut saved)?;
    // Keep this as a direct RAM call. Once save_controller() has sent the
    // flash reset command, even compiler-generated memcpy helpers in XIP
    // Flash are unsafe to call.
    let result = erase_sector_inner(address - EXTERNAL_FLASH_START);
    let restored = restore_controller(&saved);
    if let Err(error) = result {
        let _ = restored;
        return Err(error);
    }
    restored?;
    invalidate_cache(address, SECTOR_SIZE as usize);
    Ok(())
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn erase_sector_inner(offset: u32) -> Result<(), Error> {
    clear_block_protection()?;
    write_enable()?;
    write_command(0xD8, Some(offset), &[], 0x0000_2101)?;
    check_accepted()?;
    wait_flash_ready()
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
        // The source is normally the USB page buffer in internal RAM, but
        // stage it explicitly before unmapping OSPI. This also keeps this
        // routine safe if a caller later supplies a slice from external
        // Flash.
        let mut page = [0u8; PAGE_SIZE];
        for (target, source) in page[..length]
            .iter_mut()
            .zip(&data[offset..offset + length])
        {
            *target = unsafe { read_volatile(source) };
        }
        let mut saved = Controller {
            cr: 0,
            dlr: 0,
            tcr: 0,
            ccr: 0,
            abr: 0,
            ir: 0,
        };
        save_controller(&mut saved)?;
        // See erase_sector(): this helper must not capture the Controller or
        // cause a memcpy after the XIP mapping has been disabled.
        let result = program_page(
            current - EXTERNAL_FLASH_START,
            &page[..length],
        );
        let restored = restore_controller(&saved);
        if let Err(error) = result {
            let _ = restored;
            return Err(error);
        }
        restored?;
        invalidate_cache(current, length);
        offset += length;
    }
    Ok(())
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn program_page(offset: u32, data: &[u8]) -> Result<(), Error> {
    clear_block_protection()?;
    write_enable()?;
    // Keep the same two-command sequence as the working bootloader DFU
    // writer. The calculator's flash/controller combination accepts this
    // compatibility sequence before the normal Quad Page Program command.
    write_command(0x33, Some(offset), data, 0x0300_2301)?;
    write_command(0x32, Some(offset), data, 0x0300_2101)?;
    check_accepted()?;
    wait_flash_ready()
}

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
fn save_controller(saved: &mut Controller) -> Result<(), Error> {
    let ospi = unsafe { &*OCTOSPI1::ptr() };
    if !ospi.cr().read().en().is_enabled() || !ospi.cr().read().fmode().is_memory_mapped() {
        return Err(Error::ControllerBusy);
    }
    saved.cr = ospi.cr().read().bits();
    saved.dlr = ospi.dlr().read().bits();
    saved.tcr = ospi.tcr().read().bits();
    saved.ccr = ospi.ccr().read().bits();
    saved.abr = ospi.abr().read().bits();
    saved.ir = ospi.ir().read().bits();
    ospi.cr().modify(|_, w| w.abort().requested());
    wait_controller_idle()?;
    write_command(0xFF, None, &[], 0x0000_0001)?;
    Ok(())
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn restore_controller(saved: &Controller) -> Result<(), Error> {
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
            return Err(Error::Transfer);
        }
        if status.tcf().bit_is_set() {
            ospi.fcr().write(|w| unsafe { w.bits(0x1F) });
            return wait_controller_idle();
        }
        cortex_m::asm::nop();
    }
    Err(Error::Transfer)
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn wait_controller_idle() -> Result<(), Error> {
    let ospi = unsafe { &*OCTOSPI1::ptr() };
    for _ in 0..TIMEOUT {
        if ospi.sr().read().busy().bit_is_clear() {
            return Ok(());
        }
        cortex_m::asm::nop();
    }
    Err(Error::ControllerBusy)
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn wait_flash_ready() -> Result<(), Error> {
    // Bound the complete erase/program wait, not just each individual OSPI
    // status transaction. This mirrors the bootloader's five-second limit.
    unsafe {
        (*DCB::PTR).demcr.modify(|value| value | 1 << 24);
        DWT::unlock();
        (*DWT::PTR).ctrl.modify(|value| value | 1);
    }
    let start = DWT::cycle_count();
    let timeout = FAST_CPU_MHZ * 5_000_000;
    let mut last_cycle = start;
    let mut stalled = 0;
    loop {
        let status = read_status(0x05)?;
        if status & 1 == 0 {
            return Ok(());
        }
        let now = DWT::cycle_count();
        if now == last_cycle {
            stalled += 1;
        } else {
            last_cycle = now;
            stalled = 0;
        }
        if stalled >= DWT_STALL_LIMIT {
            return Err(Error::FlashBusy);
        }
        if now.wrapping_sub(start) >= timeout {
            return Err(Error::FlashBusy);
        }
    }
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn write_enable() -> Result<(), Error> {
    write_command(0x06, None, &[], 0x0000_0001)?;
    if read_status(0x05)? & 2 == 0 {
        return Err(Error::Flash);
    }
    Ok(())
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn check_accepted() -> Result<(), Error> {
    if read_status(0x05)? & 3 == 2 {
        return Err(Error::Flash);
    }
    Ok(())
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn clear_block_protection() -> Result<(), Error> {
    let status1 = read_status(0x05)?;
    let status2 = read_status(0x35)?;
    if status1 & 0x7C == 0 && status2 & 0x40 == 0 {
        return Ok(());
    }
    write_enable()?;
    write_command(0x01, None, &[0, status2 & !0x41], 0x0100_0001)?;
    wait_flash_ready()
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn read_status(instruction: u8) -> Result<u8, Error> {
    let ospi = unsafe { &*OCTOSPI1::ptr() };
    ospi.fcr().write(|w| unsafe { w.bits(0x1F) });
    ospi.cr()
        .write(|w| w.en().enabled().fmode().indirect_read());
    ospi.dlr().write(|w| unsafe { w.bits(0) });
    ospi.tcr().write(|w| unsafe { w.bits(0) });
    // Status reads have an instruction phase followed by one data byte;
    // there is no address phase.  0x0000_0101 selected ADMODE instead of
    // DMODE and made OCTOSPI report TEF on every status read.
    ospi.ccr().write(|w| unsafe { w.bits(0x0100_0001) });
    ospi.ir().write(|w| unsafe { w.bits(instruction as u32) });
    // Read DR before clearing TCF/FCR. This is the order used by the
    // bootloader's working read_byte_command implementation.
    for _ in 0..TIMEOUT {
        let status = ospi.sr().read();
        if status.tef().bit_is_set() {
            return Err(Error::Transfer);
        }
        if status.tcf().bit_is_set() {
            let value = unsafe { read_volatile(ospi.dr().as_ptr().cast::<u8>()) };
            ospi.fcr().write(|w| unsafe { w.bits(0x1F) });
            wait_controller_idle()?;
            return Ok(value);
        }
        cortex_m::asm::nop();
    }
    Err(Error::Transfer)
}

#[inline(never)]
#[unsafe(link_section = ".ram_code")]
fn invalidate_cache(address: u32, length: usize) {
    cortex_m::asm::dsb();
    let cache = unsafe { read_volatile(0xE000_ED14 as *const u32) };
    if cache & (1 << 16) != 0 {
        for line in (address as usize & !31..address as usize + length).step_by(32) {
            unsafe { write_volatile(0xE000_EF5C as *mut u32, line as u32) };
        }
    }
    if cache & (1 << 17) != 0 {
        unsafe { write_volatile(0xE000_EF50 as *mut u32, 0) };
    }
    cortex_m::asm::dsb();
    cortex_m::asm::isb();
}
