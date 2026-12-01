// SPDX-License-Identifier: GPL-3.0-only
//! USB: the calculator shows up as DFU mode's device, locked, and tells a computer from a charger.

use core::cell::RefCell;
use cortex_m::{interrupt::Mutex, peripheral::NVIC};
use n0120_hardware::{
    FAST_CPU_MHZ, USB_DEVICE_RELEASE, USB_PRODUCT, Usb, initialize_usb, serial_number,
    usb_powered,
};
use stm32h7::stm32h725::{Interrupt, interrupt};
use synopsys_usb_otg::UsbBus;
use usb_device::{
    bus::UsbBusAllocator,
    device::{StringDescriptors, UsbDevice, UsbDeviceBuilder, UsbDeviceState, UsbVidPid},
};
use usbd_dfu::{DFUClass, DFUManifestationError, DFUMemError, DFUMemIO};

struct Device {
    usb: UsbDevice<'static, UsbBus<Usb>>,
    dfu: DFUClass<UsbBus<Usb>, Locked>,
    /// A host gave us an address since USB power last came on; a charger never does.
    computer: bool,
}

static DEVICE: Mutex<RefCell<Option<Device>>> = Mutex::new(RefCell::new(None));

pub fn init() {
    let allocator = cortex_m::singleton!(: UsbBusAllocator<UsbBus<Usb>> = initialize_usb(FAST_CPU_MHZ * 500_000))
        .unwrap();
    let serial = cortex_m::singleton!(: [u8; 16] = [0; 16]).unwrap();
    let dfu = DFUClass::new(allocator, Locked);
    let usb = UsbDeviceBuilder::new(allocator, UsbVidPid(0x0483, 0xA291))
        .strings(&[StringDescriptors::default()
            .manufacturer("NumCrack")
            .product(USB_PRODUCT)
            .serial_number(serial_number(serial))])
        .unwrap()
        .device_release(USB_DEVICE_RELEASE)
        .max_packet_size_0(64)
        .unwrap()
        .build();
    let device = Device {
        usb,
        dfu,
        computer: false,
    };
    cortex_m::interrupt::free(|cs| DEVICE.borrow(cs).replace(Some(device)));
    unsafe { NVIC::unmask(Interrupt::OTG_HS) };
}

/// Whether a computer is plugged in.
pub fn computer() -> bool {
    cortex_m::interrupt::free(|cs| {
        let mut device = DEVICE.borrow(cs).borrow_mut();
        let Some(device) = device.as_mut() else {
            return false;
        };
        device.computer &= usb_powered();
        device.computer
    })
}

#[interrupt]
fn OTG_HS() {
    cortex_m::interrupt::free(|cs| {
        if let Some(device) = DEVICE.borrow(cs).borrow_mut().as_mut() {
            device.usb.poll(&mut [&mut device.dfu]);
            let state = device.usb.state();
            device.computer |= matches!(state, UsbDeviceState::Addressed | UsbDeviceState::Configured);
        }
    });
}

/// DFU mode's interface with upload and download turned off: the computer sees the same device
/// as DFU mode, but nothing can be read or flashed while LibreCalc runs.
struct Locked;

impl DFUMemIO for Locked {
    const INITIAL_ADDRESS_POINTER: u32 = 0x9000_0000;
    const MEM_INFO_STRING: &'static str =
        "@Flash/0x08000000/04*128Kg/0x90000000/08*004Kg,01*032Kg,127*064Kg";
    const HAS_DOWNLOAD: bool = false;
    const HAS_UPLOAD: bool = false;
    const PROGRAM_TIME_MS: u32 = 1;
    const ERASE_TIME_MS: u32 = 1;
    const FULL_ERASE_TIME_MS: u32 = 1;

    fn read(&mut self, _: u32, _: usize) -> Result<&[u8], DFUMemError> {
        Err(DFUMemError::Address)
    }
    fn store_write_buffer(&mut self, _: &[u8]) -> Result<(), ()> {
        Err(())
    }
    fn program(&mut self, _: u32, _: usize) -> Result<(), DFUMemError> {
        Err(DFUMemError::Address)
    }
    fn erase(&mut self, _: u32) -> Result<(), DFUMemError> {
        Err(DFUMemError::Address)
    }
    fn erase_all(&mut self) -> Result<(), DFUMemError> {
        Err(DFUMemError::Address)
    }
    fn manifestation(&mut self) -> Result<(), DFUManifestationError> {
        Err(DFUManifestationError::Unknown)
    }
}
