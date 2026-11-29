// SPDX-License-Identifier: GPL-3.0-only

use core::{
    mem::{MaybeUninit, size_of},
    ptr::{read_volatile, write_volatile},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use n0120_hardware::{
    EXTERNAL_FLASH_END, EXTERNAL_FLASH_START, FAST_CPU_MHZ, Key, initialize_spi, initialize_usb,
    read_keyboard,
};
use usb_device::{
    bus::{UsbBus, UsbBusAllocator},
    device::{StringDescriptors, UsbDeviceBuilder, UsbVidPid},
};
use usbd_dfu::{DFUClass, DFUManifestationError, DFUMemError, DFUMemIO};

static BYTES_TRANSFERRED: AtomicU32 = AtomicU32::new(0);
static LAST_ERASE_ERR: AtomicU32 = AtomicU32::new(0);
static USB_INITIALIZED: AtomicBool = AtomicBool::new(false);
static mut USB_ALLOC_STORAGE: MaybeUninit<[u64; 256]> = MaybeUninit::uninit();
static mut USB_ALLOC_TEMPLATE: MaybeUninit<[u64; 256]> = MaybeUninit::uninit();

// Registres OCTOSPI1 (STM32H725) pour exécution 100 % en RAM (.data)
const OCTOSPI1_BASE: u32 = 0x5200_5000;
const OSPI_CR: *mut u32 = OCTOSPI1_BASE as *mut u32;
const OSPI_DLR: *mut u32 = (OCTOSPI1_BASE + 0x10) as *mut u32;
const OSPI_AR: *mut u32 = (OCTOSPI1_BASE + 0x18) as *mut u32;
const OSPI_DR: *mut u8 = (OCTOSPI1_BASE + 0x20) as *mut u8;
const OSPI_SR: *const u32 = (OCTOSPI1_BASE + 0x20) as *const u32;
const OSPI_FCR: *mut u32 = (OCTOSPI1_BASE + 0x24) as *mut u32;
const OSPI_CCR: *mut u32 = (OCTOSPI1_BASE + 0x100) as *mut u32;
const OSPI_TCR: *mut u32 = (OCTOSPI1_BASE + 0x108) as *mut u32;
const OSPI_IR: *mut u32 = (OCTOSPI1_BASE + 0x110) as *mut u32;
const OSPI_ABR: *mut u32 = (OCTOSPI1_BASE + 0x120) as *mut u32;

#[unsafe(link_section = ".data")]
#[inline(never)]
unsafe fn ram_wait_idle() -> bool {
    unsafe {
        for _ in 0..1_000_000 {
            if (read_volatile(OSPI_SR) & (1 << 5)) == 0 {
                return true;
            }
            core::arch::asm!("nop");
        }
        false
    }
}

#[unsafe(link_section = ".data")]
#[inline(never)]
unsafe fn ram_wait_transfer() -> bool {
    unsafe {
        for _ in 0..1_000_000 {
            let sr = read_volatile(OSPI_SR);
            if (sr & (1 << 0)) != 0 {
                return false; // TEF
            }
            if (sr & (1 << 1)) != 0 {
                return true; // TCF
            }
            core::arch::asm!("nop");
        }
        false
    }
}

#[unsafe(link_section = ".data")]
#[inline(never)]
unsafe fn ram_write_cmd(
    instruction: u8,
    address: Option<u32>,
    data: &[u8],
    configuration: u32,
) -> bool {
    unsafe {
        write_volatile(OSPI_FCR, 0x1F);
        write_volatile(OSPI_CR, 1); // EN=1, FMODE=00 (indirect write)
        write_volatile(OSPI_DLR, data.len().saturating_sub(1) as u32);
        write_volatile(OSPI_TCR, 0);
        write_volatile(OSPI_CCR, configuration);
        write_volatile(OSPI_IR, instruction as u32);
        if let Some(addr) = address {
            write_volatile(OSPI_AR, addr);
        }
        let mut i = 0;
        while i < data.len() {
            write_volatile(OSPI_DR, data[i]);
            i += 1;
        }
        if !ram_wait_transfer() {
            return false;
        }
        write_volatile(OSPI_FCR, 0x1F);
        ram_wait_idle()
    }
}

#[unsafe(link_section = ".data")]
#[inline(never)]
unsafe fn ram_read_status(instruction: u8) -> Option<u8> {
    unsafe {
        write_volatile(OSPI_FCR, 0x1F);
        write_volatile(OSPI_CR, 1 | (1 << 28)); // EN=1, FMODE=01 (indirect read)
        write_volatile(OSPI_DLR, 0);
        write_volatile(OSPI_TCR, 0);
        write_volatile(OSPI_CCR, 0x0100_0001); // IMODE=1, DMODE=1
        write_volatile(OSPI_IR, instruction as u32);
        if !ram_wait_transfer() {
            return None;
        }
        let val = read_volatile(OSPI_DR);
        write_volatile(OSPI_FCR, 0x1F);
        if !ram_wait_idle() {
            return None;
        }
        Some(val)
    }
}

#[unsafe(link_section = ".data")]
#[inline(never)]
unsafe fn ram_wait_flash_ready() -> bool {
    unsafe {
        for _ in 0..80_000_000u32 {
            match ram_read_status(0x05) {
                Some(s) if (s & 1) == 0 => return true,
                Some(_) => {}
                None => return false,
            }
        }
        false
    }
}

#[unsafe(link_section = ".data")]
#[inline(never)]
unsafe fn ram_write_enable() -> bool {
    unsafe {
        if !ram_write_cmd(0x06, None, &[], 0x0000_0001) {
            return false;
        }
        match ram_read_status(0x05) {
            Some(s) => (s & 2) != 0,
            None => false,
        }
    }
}

#[unsafe(link_section = ".data")]
#[inline(never)]
unsafe fn ram_flash_transaction<F: FnOnce() -> u32>(address: u32, length: usize, op: F) -> u32 {
    unsafe {
        let cr = read_volatile(OSPI_CR);
        if (cr & 1) == 0 || ((cr >> 28) & 3) != 3 {
            return 10;
        }

        // Vérifie que l'alimentation de la Flash (PB11) est bien haute
        let gpiob_moder = 0x5802_0400 as *mut u32;
        let gpiob_bsrr = 0x5802_0418 as *mut u32;
        if ((read_volatile(gpiob_moder) >> 22) & 3) != 1 {
            write_volatile(gpiob_bsrr, 1 << 11);
            let m = read_volatile(gpiob_moder);
            write_volatile(gpiob_moder, (m & !(3 << 22)) | (1 << 22));
            for _ in 0..300_000 {
                core::arch::asm!("nop");
            }
        }

        let primask: u32;
        core::arch::asm!("mrs {}, PRIMASK", "cpsid i", out(reg) primask);

        let saved_cr = cr;
        let saved_dlr = read_volatile(OSPI_DLR);
        let saved_tcr = read_volatile(OSPI_TCR);
        let saved_ccr = read_volatile(OSPI_CCR);
        let saved_abr = read_volatile(OSPI_ABR);
        let saved_ir = read_volatile(OSPI_IR);

        // 1. Quitte le mode Memory-Mapped
        write_volatile(OSPI_CR, saved_cr | (1 << 1)); // ABORT=1
        let code = if !ram_wait_idle() {
            11
        } else {
            write_volatile(OSPI_CR, 1);
            if !ram_write_cmd(0xFF, None, &[], 0x0000_0001) {
                12
            } else {
                for _ in 0..1000 {
                    core::arch::asm!("nop");
                }
                op()
            }
        };

        // 2. Restaure exactement le mode Memory-Mapped
        write_volatile(OSPI_CR, read_volatile(OSPI_CR) | (1 << 1)); // ABORT=1
        let _ = ram_wait_idle();
        write_volatile(OSPI_CR, 1);
        write_volatile(OSPI_FCR, 0x1F);
        write_volatile(OSPI_DLR, saved_dlr);
        write_volatile(OSPI_TCR, saved_tcr);
        write_volatile(OSPI_CCR, saved_ccr);
        write_volatile(OSPI_ABR, saved_abr);
        write_volatile(OSPI_CR, saved_cr);
        write_volatile(OSPI_IR, saved_ir);

        // 3. Invalide le D-Cache (DCIMVAC = 0xE000_EF5C) et le I-Cache (ICIALLU = 0xE000_EF50)
        core::arch::asm!("dsb sy");
        let cache = read_volatile(0xE000_ED14 as *const u32);
        if (cache & (1 << 16)) != 0 {
            let mut line = address & !31;
            let end = address + length as u32;
            while line < end {
                write_volatile(0xE000_EF5C as *mut u32, line);
                line += 32;
            }
        }
        if (cache & (1 << 17)) != 0 {
            write_volatile(0xE000_EF50 as *mut u32, 0);
        }
        core::arch::asm!("dsb sy", "isb sy");

        if (primask & 1) == 0 {
            core::arch::asm!("cpsie i");
        }
        code
    }
}

#[unsafe(link_section = ".data")]
#[inline(never)]
fn ram_erase_sector(address: u32) -> u32 {
    let Some(offset) = address.checked_sub(EXTERNAL_FLASH_START) else {
        return 1;
    };
    if offset >= EXTERNAL_FLASH_END - EXTERNAL_FLASH_START {
        return 2;
    }
    let (instruction, length) = if offset < 0x8000 && (offset & 0xFFF) == 0 {
        (0x20, 0x1000)
    } else if offset == 0x8000 {
        (0x52, 0x8000)
    } else if offset >= 0x1_0000 && (offset & 0xFFFF) == 0 {
        (0xD8, 0x1_0000)
    } else {
        return 3;
    };

    unsafe {
        ram_flash_transaction(address, length, || {
            let Some(s1) = ram_read_status(0x05) else {
                return 20;
            };
            let Some(s2) = ram_read_status(0x35) else {
                return 21;
            };
            if (s1 & 0x7C) != 0 || (s2 & 0x40) != 0 {
                if !ram_write_enable() {
                    return 22;
                }
                if !ram_write_cmd(0x01, None, &[0, s2 & !0x41], 0x0100_0001) {
                    return 23;
                }
                if !ram_wait_flash_ready() {
                    return 24;
                }
            }

            if !ram_write_enable() {
                return 25;
            }
            if !ram_write_cmd(instruction, Some(offset), &[], 0x0000_2101) {
                return 26;
            }
            if !ram_wait_flash_ready() {
                return 27;
            }
            0
        })
    }
}

#[unsafe(link_section = ".data")]
#[inline(never)]
fn ram_program_page(address: u32, data: &[u8]) -> bool {
    let Some(offset) = address.checked_sub(EXTERNAL_FLASH_START) else {
        return false;
    };
    if data.is_empty()
        || data.len() > 256
        || offset + (data.len() as u32) > EXTERNAL_FLASH_END - EXTERNAL_FLASH_START
        {
            return false;
        }

        let mut page = [0u8; 256];
    let mut i = 0;
    while i < data.len() {
        page[i] = data[i];
        i += 1;
    }
    let slice = &page[..data.len()];

    unsafe {
        ram_flash_transaction(address, data.len(), || {
            if !ram_write_enable() {
                return 30;
            }
            let _ = ram_write_cmd(0x33, Some(offset), slice, 0x0300_2301);
            if !ram_write_cmd(0x32, Some(offset), slice, 0x0300_2101) {
                return 31;
            }
            if !ram_wait_flash_ready() {
                return 32;
            }
            0
        }) == 0
    }
}

struct ExternalFlashDfu {
    spi_ready: bool,
    buffer: [u8; 256],
    stored: usize,
}

impl DFUMemIO for ExternalFlashDfu {
    const INITIAL_ADDRESS_POINTER: u32 = EXTERNAL_FLASH_START;
    const MEM_INFO_STRING: &'static str =
    "@ExternalFlash/0x90000000/08*004Kg,01*032Kg,127*064Kg";
const TRANSFER_SIZE: u16 = 256;
const PROGRAM_TIME_MS: u32 = 20;
const ERASE_TIME_MS: u32 = 600;
const FULL_ERASE_TIME_MS: u32 = 600;

fn read(&mut self, address: u32, length: usize) -> Result<&[u8], DFUMemError> {
    if !self.spi_ready {
        return Err(DFUMemError::Address);
    }
    let end = address
    .checked_add(length as u32)
    .ok_or(DFUMemError::Address)?;
    if !(EXTERNAL_FLASH_START..EXTERNAL_FLASH_END).contains(&address)
        || end > EXTERNAL_FLASH_END
        {
            return Err(DFUMemError::Address);
        }
        Ok(unsafe { core::slice::from_raw_parts(address as *const u8, length) })
}

fn store_write_buffer(&mut self, source: &[u8]) -> Result<(), ()> {
    if source.len() > self.buffer.len() {
        return Err(());
    }
    self.buffer[..source.len()].copy_from_slice(source);
    self.stored = source.len();
    Ok(())
}

fn program(&mut self, address: u32, length: usize) -> Result<(), DFUMemError> {
    if !self.spi_ready || length != self.stored || length == 0 {
        return Err(DFUMemError::Write);
    }
    let end = address
    .checked_add(length as u32)
    .ok_or(DFUMemError::Address)?;
    if !(EXTERNAL_FLASH_START..EXTERNAL_FLASH_END).contains(&address)
        || end > EXTERNAL_FLASH_END
        {
            return Err(DFUMemError::Address);
        }

        let data = &self.buffer[..length];
    if !ram_program_page(address, data) {
        return Err(DFUMemError::Prog);
    }

    let programmed = unsafe { core::slice::from_raw_parts(address as *const u8, length) };
    if programmed != data {
        return Err(DFUMemError::Verify);
    }

    BYTES_TRANSFERRED.fetch_add(length as u32, Ordering::Relaxed);
    self.stored = 0;
    Ok(())
}

fn erase(&mut self, address: u32) -> Result<(), DFUMemError> {
    if !self.spi_ready {
        LAST_ERASE_ERR.store(99, Ordering::Relaxed);
        return Err(DFUMemError::Erase);
    }
    if !(EXTERNAL_FLASH_START..EXTERNAL_FLASH_END).contains(&address) {
        LAST_ERASE_ERR.store(98, Ordering::Relaxed);
        return Err(DFUMemError::Address);
    }

    let code = ram_erase_sector(address);
    if code != 0 {
        LAST_ERASE_ERR.store(code, Ordering::Relaxed);
        return Err(DFUMemError::Erase);
    }

    let start = unsafe { core::slice::from_raw_parts(address as *const u8, 16) };
    if !start.iter().all(|byte| *byte == 0xFF) {
        LAST_ERASE_ERR.store(40, Ordering::Relaxed);
        return Err(DFUMemError::Erase);
    }
    Ok(())
}

fn erase_all(&mut self) -> Result<(), DFUMemError> {
    Err(DFUMemError::Erase)
}

fn manifestation(&mut self) -> Result<(), DFUManifestationError> {
    Ok(())
}
}

fn run_with_allocator<B: UsbBus + 'static>(
    init: impl FnOnce() -> UsbBusAllocator<B>,
                                           spi_ready: bool,
) -> u32 {
    const {
        assert!(size_of::<UsbBusAllocator<B>>() <= size_of::<[u64; 256]>());
    }

    let allocator: &'static UsbBusAllocator<B> = unsafe {
        let storage = (&raw mut USB_ALLOC_STORAGE).cast::<UsbBusAllocator<B>>();
        let template = (&raw mut USB_ALLOC_TEMPLATE).cast::<UsbBusAllocator<B>>();
        if !USB_INITIALIZED.swap(true, Ordering::SeqCst) {
            template.write(init());
        }
        core::ptr::copy_nonoverlapping(template, storage, 1);
        &*storage
    };

    let mut class = DFUClass::new(
        allocator,
        ExternalFlashDfu {
            spi_ready,
            buffer: [0; 256],
            stored: 0,
        },
    );

    let mut device = UsbDeviceBuilder::new(allocator, UsbVidPid(0x0483, 0xA291))
    .strings(&[StringDescriptors::default()
    .manufacturer("LibreCalc and Contributors")
    .product("LibreCalc External DFU")])
    .unwrap()
    .max_packet_size_0(64)
    .unwrap()
    .build();

    let otg_dctl = 0x4004_0804 as *mut u32;
    unsafe {
        let val = core::ptr::read_volatile(otg_dctl);
        core::ptr::write_volatile(otg_dctl, val & !(1 << 1));
    }

    let mut wait_release = true;
    let mut counter: u32 = 0;

    loop {
        device.poll(&mut [&mut class]);

        counter = counter.wrapping_add(1);
        if (counter & 0x3FF) == 0 {
            crate::svc::update_exam_led();

            let keys = read_keyboard();
            if wait_release {
                if !Key::OK.is_pressed(keys) && !Key::EXE.is_pressed(keys) {
                    wait_release = false;
                }
            } else if Key::Back.is_pressed(keys) || Key::Home.is_pressed(keys) {
                break;
            }
        }
    }

    unsafe {
        let val = core::ptr::read_volatile(otg_dctl);
        core::ptr::write_volatile(otg_dctl, val | (1 << 1));
    }

    core::mem::forget(device);
    core::mem::forget(class);
    let transferred = BYTES_TRANSFERRED.load(Ordering::Relaxed);
    if transferred == 0 {
        let err = LAST_ERASE_ERR.load(Ordering::Relaxed);
        if err != 0 {
            return 0xE000_0000 | err;
        }
    }
    transferred
}

/// Lance la session USB DFU sur la Flash externe jusqu'à l'appui sur Back ou Home.
/// Retourne le nombre d'octets écrits (ou `0xE000_0000 | code` en cas d'erreur d'effacement).
pub fn run_usb_transfer() -> u32 {
    BYTES_TRANSFERRED.store(0, Ordering::Relaxed);
    LAST_ERASE_ERR.store(0, Ordering::Relaxed);
    let spi_ready = initialize_spi().is_ok();
    run_with_allocator(|| initialize_usb(FAST_CPU_MHZ * 500_000), spi_ready)
}
