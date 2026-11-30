// SPDX-License-Identifier: GPL-3.0-only

use core::{
    mem::{MaybeUninit, size_of},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use n0120_hardware::{
    EXTERNAL_FLASH_END, EXTERNAL_FLASH_START, FAST_CPU_MHZ, Key, erase_external_flash,
    initialize_spi, initialize_usb, program_external_flash, read_keyboard,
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
        if program_external_flash::<false>(address, data).is_err() {
            return Err(DFUMemError::Prog);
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

        if erase_external_flash::<false>(address).is_err() {
            LAST_ERASE_ERR.store(1, Ordering::Relaxed);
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

pub fn run_usb_transfer() -> u32 {
    BYTES_TRANSFERRED.store(0, Ordering::Relaxed);
    LAST_ERASE_ERR.store(0, Ordering::Relaxed);
    let spi_ready = initialize_spi().is_ok();
    run_with_allocator(|| initialize_usb(FAST_CPU_MHZ * 500_000), spi_ready)
}
