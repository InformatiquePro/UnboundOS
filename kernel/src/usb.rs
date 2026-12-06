// SPDX-License-Identifier: GPL-3.0-only
//! UnboundOS vendor USB protocol. The bootloader keeps its own DFU interface.

use core::cell::RefCell;

use cortex_m::{interrupt::Mutex, peripheral::NVIC};
use n0120_hardware::{
    FAST_CPU_MHZ, USB_DEVICE_RELEASE, USB_PRODUCT, Usb, initialize_usb, serial_number, usb_powered,
};
use stm32h7::stm32h725::{Interrupt, interrupt};
use synopsys_usb_otg::UsbBus;
use usb_device::{
    UsbError,
    bus::{InterfaceNumber, UsbBus as UsbBusTrait, UsbBusAllocator},
    class::{ControlIn, UsbClass},
    control::{Recipient, RequestType},
    descriptor::DescriptorWriter,
    device::{StringDescriptors, UsbDevice, UsbDeviceBuilder, UsbDeviceState, UsbVidPid},
    endpoint::{EndpointAddress, EndpointIn, EndpointOut},
};

use crate::flash_update;

const GET_VER: u8 = 0x01;
const GET_OS: u8 = 0x02;
const GET_ABI: u8 = 0x03;
const GET_HARDWARE: u8 = 0x04;
const SEND_APP: u8 = 0x10;
const SEND_SCRIPT: u8 = 0x11;
const SEND_UPDATE: u8 = 0x12;

const STATUS_OK: u8 = 0;
const STATUS_INVALID: u8 = 1;
const STATUS_DENIED: u8 = 2;
const STATUS_UNSUPPORTED: u8 = 3;
const STATUS_IO: u8 = 4;
const MAX_PACKET: usize = 512;
const SECTOR_SIZE: u32 = 0x1_0000;
const USERLAND_START: u32 = 0x9008_0000;
const USERLAND_END: u32 = 0x903F_0000;
const APP_START: u32 = 0x9010_0000;
const STAGING_START: u32 = 0x9040_0000;
const STAGING_USERLAND: u32 = STAGING_START + 0x80000;
const STAGING_APP: u32 = 0x907F_0000;

struct Device {
    usb: UsbDevice<'static, UsbBus<Usb>>,
    class: Protocol<'static, UsbBus<Usb>>,
    computer: bool,
}

static DEVICE: Mutex<RefCell<Option<Device>>> = Mutex::new(RefCell::new(None));

pub fn init() {
    let allocator = cortex_m::singleton!(: UsbBusAllocator<UsbBus<Usb>> = initialize_usb(FAST_CPU_MHZ * 500_000)).unwrap();
    let serial = cortex_m::singleton!(: [u8; 16] = [0; 16]).unwrap();
    let class = Protocol::new(allocator);
    let usb = UsbDeviceBuilder::new(allocator, UsbVidPid(0x0483, 0xA291))
        .strings(&[StringDescriptors::default()
            .manufacturer("UnboundOS")
            .product(USB_PRODUCT)
            .serial_number(serial_number(serial))])
        .unwrap()
        .device_release(USB_DEVICE_RELEASE)
        .max_packet_size_0(64)
        .unwrap()
        .build();
    cortex_m::interrupt::free(|cs| {
        DEVICE.borrow(cs).replace(Some(Device {
            usb,
            class,
            computer: false,
        }))
    });
    unsafe { NVIC::unmask(Interrupt::OTG_HS) };
}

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
            device.usb.poll(&mut [&mut device.class]);
            device.computer |= matches!(
                device.usb.state(),
                UsbDeviceState::Addressed | UsbDeviceState::Configured
            );
        }
    });
}

struct Protocol<'a, B: UsbBusTrait> {
    interface: InterfaceNumber,
    in_ep: EndpointIn<'a, B>,
    out_ep: EndpointOut<'a, B>,
    packet: [u8; MAX_PACKET],
    response: [u8; 1],
    response_len: usize,
    command: Option<u8>,
    target: u32,
    address: u32,
    total: u32,
    remaining: u32,
    erased: Option<u32>,
    header_checked: bool,
}

impl<B: UsbBusTrait> Protocol<'_, B> {
    fn new(alloc: &UsbBusAllocator<B>) -> Protocol<'_, B> {
        Protocol {
            interface: alloc.interface(),
            in_ep: alloc.bulk(512),
            out_ep: alloc.bulk(512),
            packet: [0; MAX_PACKET],
            response: [0; 1],
            response_len: 0,
            command: None,
            target: 0,
            address: 0,
            total: 0,
            remaining: 0,
            erased: None,
            header_checked: false,
        }
    }

    fn status(&mut self, status: u8) {
        self.response[0] = status;
        self.response_len = 1;
    }

    fn get(request: u8) -> Option<&'static [u8]> {
        match request {
            GET_VER => Some(env!("CARGO_PKG_VERSION").as_bytes()),
            GET_OS => Some(b"UnboundOS"),
            GET_ABI => Some(b"1.0-Unbound"),
            GET_HARDWARE => Some(b"Numworks N0120"),
            _ => None,
        }
    }

    fn begin(&mut self, packet: &[u8]) -> Result<usize, u8> {
        if packet.len() < 9 || self.command.is_some() {
            return Err(STATUS_INVALID);
        }
        let command = packet[0];
        let address = u32::from_le_bytes(packet[1..5].try_into().unwrap());
        let length = u32::from_le_bytes(packet[5..9].try_into().unwrap());
        let end = address.checked_add(length).ok_or(STATUS_INVALID)?;
        if length == 0 {
            return Err(STATUS_INVALID);
        }
        match command {
            SEND_APP
                if address >= APP_START
                    && end <= address + SECTOR_SIZE
                    && address.is_multiple_of(SECTOR_SIZE) => {}
            SEND_UPDATE
                if address >= USERLAND_START
                    && end <= USERLAND_END
                    && address.is_multiple_of(SECTOR_SIZE)
                    && length.is_multiple_of(SECTOR_SIZE) => {}
            SEND_SCRIPT => return Err(STATUS_UNSUPPORTED),
            _ => return Err(STATUS_DENIED),
        }
        if command == SEND_APP && length != SECTOR_SIZE {
            return Err(STATUS_INVALID);
        }
        self.command = Some(command);
        self.target = address;
        self.address = match command {
            SEND_APP => STAGING_APP,
            SEND_UPDATE => STAGING_USERLAND + (address - USERLAND_START),
            _ => unreachable!(),
        };
        self.total = length;
        self.remaining = length;
        self.erased = None;
        self.header_checked = false;
        Ok(9)
    }

    fn receive(&mut self, packet: &[u8]) {
        let (command, data) = match self.command {
            Some(command) => (command, packet),
            None => match self.begin(packet) {
                Ok(offset) => (packet[0], &packet[offset..]),
                Err(status) => {
                    self.status(status);
                    return;
                }
            },
        };
        if data.is_empty() || data.len() as u32 > self.remaining {
            self.command = None;
            self.status(STATUS_INVALID);
            return;
        }
        if command == SEND_APP && !self.header_checked {
            let valid = data.len() >= 40
                && &data[..4] == b"LCAP"
                && u32::from_le_bytes(data[4..8].try_into().unwrap()) == 2;
            if !valid {
                self.command = None;
                self.status(STATUS_INVALID);
                return;
            }
            self.header_checked = true;
        }
        let sector = self.address & !(SECTOR_SIZE - 1);
        if self.erased != Some(sector) {
            if self.erased.is_none() && flash_update::erase_sector(STAGING_START).is_err() {
                self.command = None;
                self.status(STATUS_IO);
                return;
            }
            if flash_update::erase_sector(sector).is_err() {
                self.command = None;
                self.status(STATUS_IO);
                return;
            }
            self.erased = Some(sector);
        }
        if flash_update::program(self.address, data).is_err() {
            self.command = None;
            self.status(STATUS_IO);
            return;
        }
        self.address += data.len() as u32;
        self.remaining -= data.len() as u32;
        if self.remaining == 0 {
            let marker = [
                b'U',
                b'B',
                b'U',
                b'P',
                if command == SEND_APP { 1 } else { 2 },
                0,
                0,
                0,
                self.target as u8,
                (self.target >> 8) as u8,
                (self.target >> 16) as u8,
                (self.target >> 24) as u8,
                self.total as u8,
                (self.total >> 8) as u8,
                (self.total >> 16) as u8,
                (self.total >> 24) as u8,
            ];
            if flash_update::program(STAGING_START, &marker).is_err() {
                self.command = None;
                self.status(STATUS_IO);
                return;
            }
            self.command = None;
            self.status(STATUS_OK);
        }
    }
}

impl<B: UsbBusTrait> UsbClass<B> for Protocol<'_, B> {
    fn get_configuration_descriptors(
        &self,
        writer: &mut DescriptorWriter,
    ) -> usb_device::Result<()> {
        writer.interface(self.interface, 0xFF, 0, 0)?;
        writer.endpoint(&self.in_ep)?;
        writer.endpoint(&self.out_ep)
    }

    fn control_in(&mut self, xfer: ControlIn<B>) {
        let request = *xfer.request();
        if request.request_type != RequestType::Vendor || request.recipient != Recipient::Device {
            return;
        }
        let Some(value) = Self::get(request.request) else {
            let _ = xfer.reject();
            return;
        };
        let _ = xfer.accept_with(value);
    }

    fn poll(&mut self) {
        if self.response_len != 0 {
            match self.in_ep.write(&self.response[..self.response_len]) {
                Ok(_) => self.response_len = 0,
                Err(UsbError::WouldBlock) => return,
                Err(_) => self.response_len = 0,
            }
        }
        match self.out_ep.read(&mut self.packet) {
            Ok(length) => {
                let mut packet = [0; MAX_PACKET];
                packet[..length].copy_from_slice(&self.packet[..length]);
                self.receive(&packet[..length]);
            }
            Err(UsbError::WouldBlock) => {}
            Err(_) => self.status(STATUS_INVALID),
        }
    }

    fn reset(&mut self) {
        self.command = None;
        self.remaining = 0;
        self.response_len = 0;
    }

    fn endpoint_out(&mut self, addr: EndpointAddress) {
        if addr == self.out_ep.address() {}
    }
}
