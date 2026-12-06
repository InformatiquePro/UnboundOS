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

const STATUS_OK: u8 = 0;
const STATUS_INVALID: u8 = 1;
const STATUS_DENIED: u8 = 2;
const STATUS_UNSUPPORTED: u8 = 3;
const STATUS_IO: u8 = 4;
const STATUS_RECEIVED: u8 = 5;
// The H725 is using its internal Full-Speed PHY (HS peripheral, FS bus).
// Bulk endpoints on a Full-Speed bus are limited to 64 bytes.
const MAX_PACKET: usize = 64;
const SECTOR_SIZE: u32 = 0x1_0000;
const APP_START: u32 = 0x9010_0000;

struct Device {
    usb: UsbDevice<'static, UsbBus<Usb>>,
    class: Protocol<'static, UsbBus<Usb>>,
    computer: bool,
}

static DEVICE: Mutex<RefCell<Option<Device>>> = Mutex::new(RefCell::new(None));
static WORK: Mutex<RefCell<Option<Packet>>> = Mutex::new(RefCell::new(None));
static TRANSFER: Mutex<RefCell<Transfer>> = Mutex::new(RefCell::new(Transfer::new()));
static RESPONSE: Mutex<RefCell<Option<u8>>> = Mutex::new(RefCell::new(None));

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
            // usb-device only calls UsbClass::poll() when the hardware poll
            // reports an endpoint event. A software-pended OTG_HS interrupt
            // can have no such event, even though RESPONSE is ready, so poll
            // the vendor protocol explicitly as well.
            device.class.poll();
            device.computer |= matches!(
                device.usb.state(),
                UsbDeviceState::Addressed | UsbDeviceState::Configured
            );
        }
    });
}

#[unsafe(link_section = ".ram_code")]
pub fn service() {
    let response_pending = cortex_m::interrupt::free(|cs| RESPONSE.borrow(cs).borrow().is_some());
    if response_pending {
        return;
    }
    let packet = cortex_m::interrupt::free(|cs| WORK.borrow(cs).borrow_mut().take());
    if let Some(packet) = packet {
        // The OSPI memory map is temporarily disabled while programming. The
        // USB ISR itself lives in that map, so it must not preempt this block.
        // Unlike before, only this one queued packet is handled here; normal
        // thread context is restored immediately afterwards.
        cortex_m::interrupt::free(|_| process_packet(&packet));
    }
}

struct Protocol<'a, B: UsbBusTrait> {
    interface: InterfaceNumber,
    in_ep: EndpointIn<'a, B>,
    out_ep: EndpointOut<'a, B>,
    packet: [u8; MAX_PACKET],
    response: [u8; 1],
    response_len: usize,
}

impl<B: UsbBusTrait> Protocol<'_, B> {
    fn new(alloc: &UsbBusAllocator<B>) -> Protocol<'_, B> {
        Protocol {
            interface: alloc.interface(),
            in_ep: alloc.bulk(MAX_PACKET as u16),
            out_ep: alloc.bulk(MAX_PACKET as u16),
            packet: [0; MAX_PACKET],
            response: [0; 1],
            response_len: 0,
        }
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
}

struct Packet {
    data: [u8; MAX_PACKET],
    length: usize,
}

struct Transfer {
    command: Option<u8>,
    address: u32,
    remaining: u32,
    erased: Option<u32>,
    header_checked: bool,
}

impl Transfer {
    const fn new() -> Self {
        Self {
            command: None,
            address: 0,
            remaining: 0,
            erased: None,
            header_checked: false,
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
            SEND_SCRIPT => return Err(STATUS_UNSUPPORTED),
            _ => return Err(STATUS_DENIED),
        }
        if command == SEND_APP && length != SECTOR_SIZE {
            return Err(STATUS_INVALID);
        }
        self.command = Some(command);
        self.address = address;
        self.remaining = length;
        self.erased = None;
        self.header_checked = false;
        Ok(9)
    }
}

fn status(status: u8) {
    cortex_m::interrupt::free(|cs| RESPONSE.borrow(cs).replace(Some(status)));
    NVIC::pend(Interrupt::OTG_HS);
}

#[unsafe(link_section = ".ram_code")]
fn process_packet(packet: &Packet) {
    let Ok((command, offset)) = cortex_m::interrupt::free(|cs| {
        let mut transfer = TRANSFER.borrow(cs).borrow_mut();
        match transfer.command {
            Some(command) => Ok((command, 0)),
            None => transfer
                .begin(&packet.data[..packet.length])
                .map(|offset| (packet.data[0], offset)),
        }
    })
    .map_err(|error| {
        status(error);
    }) else {
        return;
    };
    let data = &packet.data[offset..packet.length];
    let remaining = cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow().remaining);
    if data.is_empty() || data.len() as u32 > remaining {
        fail_transfer(STATUS_INVALID);
        return;
    }
    let plan = cortex_m::interrupt::free(|cs| {
        let mut transfer = TRANSFER.borrow(cs).borrow_mut();
        if command == SEND_APP && !transfer.header_checked {
            let valid = data.len() >= 40
                && &data[..4] == b"LCAP"
                && u32::from_le_bytes(data[4..8].try_into().unwrap()) == 2;
            if !valid {
                return Err(STATUS_INVALID);
            }
            transfer.header_checked = true;
        }
        Ok((
            transfer.address,
            transfer.address & !(SECTOR_SIZE - 1),
            transfer.erased != Some(transfer.address & !(SECTOR_SIZE - 1)),
        ))
    });
    let Ok((address, sector, erase_sector)) = plan else {
        fail_transfer(STATUS_INVALID);
        return;
    };
    if erase_sector && flash_update::erase_sector(sector).is_err() {
        fail_transfer(STATUS_IO);
        return;
    }
    if erase_sector {
        cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow_mut().erased = Some(sector));
    }
    if flash_update::program(address, data).is_err() {
        fail_transfer(STATUS_IO);
        return;
    }
    let complete = cortex_m::interrupt::free(|cs| {
        let mut transfer = TRANSFER.borrow(cs).borrow_mut();
        transfer.address += data.len() as u32;
        transfer.remaining -= data.len() as u32;
        if transfer.remaining != 0 {
            return None;
        }
        Some(())
    });
    if complete.is_some() {
        cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow_mut().command = None);
    }
    status(STATUS_OK);
}

#[unsafe(link_section = ".ram_code")]
fn fail_transfer(error: u8) {
    cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow_mut().command = None);
    status(error);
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
        if self.response_len == 0 {
            if let Some(response) = cortex_m::interrupt::free(|cs| RESPONSE.borrow(cs).borrow_mut().take()) {
                self.response[0] = response;
                self.response_len = 1;
            }
        }
        if self.response_len != 0 {
            match self.in_ep.write(&self.response[..self.response_len]) {
                Ok(_) => self.response_len = 0,
                Err(UsbError::WouldBlock) => return,
                Err(_) => self.response_len = 0,
            }
        }
        let work_pending = cortex_m::interrupt::free(|cs| WORK.borrow(cs).borrow().is_some());
        if work_pending {
            return;
        }
        match self.out_ep.read(&mut self.packet) {
            Ok(length) => {
                let mut packet = Packet { data: [0; MAX_PACKET], length };
                packet.data[..length].copy_from_slice(&self.packet[..length]);
                cortex_m::interrupt::free(|cs| {
                    WORK.borrow(cs).replace(Some(packet));
                    RESPONSE.borrow(cs).replace(Some(STATUS_RECEIVED));
                });
            }
            Err(UsbError::WouldBlock) => {}
        Err(_) => status(STATUS_INVALID),
        }
    }

    fn reset(&mut self) {
        cortex_m::interrupt::free(|cs| {
            TRANSFER.borrow(cs).replace(Transfer::new());
            WORK.borrow(cs).replace(None);
            RESPONSE.borrow(cs).replace(None);
        });
        self.response_len = 0;
    }

    fn endpoint_out(&mut self, addr: EndpointAddress) {
        if addr == self.out_ep.address() {}
    }
}
