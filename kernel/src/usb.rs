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
const GET_TRANSFER_BLOCK: u8 = 0x05;
const SEND_APP: u8 = 0x10;
const SEND_SCRIPT: u8 = 0x11;
const SEND_NWA: u8 = 0x12;
const SEND_NWA_PLACE: u8 = 0x13;
const SEND_FILES: u8 = 0x14;
const SEND_APP_FAST: u8 = 0x15;
const SEND_FILES_FAST: u8 = 0x16;
const INIT_THEME: u8 = 0x17;
const SEND_THEME: u8 = 0x18;
const SEND_THEME_FAST: u8 = 0x19;

const STATUS_OK: u8 = 0;
const STATUS_INVALID: u8 = 1;
const STATUS_DENIED: u8 = 2;
const STATUS_UNSUPPORTED: u8 = 3;
const STATUS_RECEIVED: u8 = 5;
const STATUS_ERASE_ADDRESS: u8 = 6;
const STATUS_ERASE_CONTROLLER: u8 = 7;
const STATUS_ERASE_TRANSFER: u8 = 8;
const STATUS_ERASE_FLASH_BUSY: u8 = 9;
const STATUS_ERASE_COMMAND: u8 = 10;
const STATUS_PROGRAM_ADDRESS: u8 = 11;
const STATUS_PROGRAM_CONTROLLER: u8 = 12;
const STATUS_PROGRAM_TRANSFER: u8 = 13;
const STATUS_PROGRAM_FLASH_BUSY: u8 = 14;
const STATUS_PROGRAM_COMMAND: u8 = 15;
const STATUS_NWA_STORAGE: u8 = 16;
const STATUS_NWA_INVALID: u8 = 17;
const STATUS_NWA_UNSUPPORTED: u8 = 18;
const STATUS_NWA_MEMORY: u8 = 19;
const STATUS_NWA_FLASH: u8 = 20;
const STATUS_NWA_OVERFLOW: u8 = 21;
const STATUS_NWA_PLACE: u8 = 22;
const STATUS_THEME_PLACE: u8 = 23;
const STATUS_THEME_STORAGE: u8 = 24;
const STATUS_THEME_INVALID: u8 = 25;
const STATUS_SCRIPT_INVALID: u8 = 26;
const STATUS_SCRIPT_STORAGE: u8 = 27;
// The H725 is using its internal Full-Speed PHY (HS peripheral, FS bus).
// Bulk endpoints on a Full-Speed bus are limited to 64 bytes.
const MAX_PACKET: usize = 64;
const TRANSFER_BLOCK: usize = 256;
const PAGE_SIZE: usize = 256;
const SECTOR_SIZE: u32 = 0x1_0000;
const NWA_RECORD_SIZE: u32 = 0x100;
const APP_START: u32 = librecalc_abi::USER_APP_FLASH;

struct Device {
    usb: UsbDevice<'static, UsbBus<Usb>>,
    class: Protocol<'static, UsbBus<Usb>>,
    computer: bool,
}

static DEVICE: Mutex<RefCell<Option<Device>>> = Mutex::new(RefCell::new(None));
static WORK: Mutex<RefCell<Option<Packet>>> = Mutex::new(RefCell::new(None));
static TRANSFER: Mutex<RefCell<Transfer>> = Mutex::new(RefCell::new(Transfer::new()));
static NWA_RESERVATION: Mutex<RefCell<Option<NwaReservation>>> = Mutex::new(RefCell::new(None));
static THEME_RESERVATION: Mutex<RefCell<Option<ThemeReservation>>> = Mutex::new(RefCell::new(None));
static RESPONSE: Mutex<RefCell<Option<Response>>> = Mutex::new(RefCell::new(None));
static SCRIPT_DATA: Mutex<RefCell<[u8; 32 * 1024 + 64]>> =
    Mutex::new(RefCell::new([0; 32 * 1024 + 64]));

pub fn init() {
    let allocator = cortex_m::singleton!(: UsbBusAllocator<UsbBus<Usb>> = initialize_usb(FAST_CPU_MHZ * 500_000)).unwrap();
    let serial = cortex_m::singleton!(: [u8; 16] = [0; 16]).unwrap();
    let class = Protocol::new(allocator);
    let usb = UsbDeviceBuilder::new(allocator, UsbVidPid(0x0483, 0xA292))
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
        // process_packet may have just restored the OSPI memory map and queued
        // the final status. Flush it from normal context as well as from the
        // interrupt path: a software-pended USB interrupt is not guaranteed to
        // produce a usb-device bus event that would call Protocol::poll().
        cortex_m::interrupt::free(|cs| {
            if let Some(device) = DEVICE.borrow(cs).borrow_mut().as_mut() {
                device.class.poll();
            }
        });
    }
}

struct Protocol<'a, B: UsbBusTrait> {
    interface: InterfaceNumber,
    in_ep: EndpointIn<'a, B>,
    out_ep: EndpointOut<'a, B>,
    usb_packet: [u8; MAX_PACKET],
    block: [u8; TRANSFER_BLOCK],
    block_len: usize,
    fast_remaining: Option<usize>,
    response: [u8; 5],
    response_len: usize,
}

impl<B: UsbBusTrait> Protocol<'_, B> {
    fn new(alloc: &UsbBusAllocator<B>) -> Protocol<'_, B> {
        Protocol {
            interface: alloc.interface(),
            in_ep: alloc.bulk(MAX_PACKET as u16),
            out_ep: alloc.bulk(MAX_PACKET as u16),
            usb_packet: [0; MAX_PACKET],
            block: [0; TRANSFER_BLOCK],
            block_len: 0,
            fast_remaining: None,
            response: [0; 5],
            response_len: 0,
        }
    }

    fn get(request: u8) -> Option<&'static [u8]> {
        match request {
            GET_VER => Some(env!("CARGO_PKG_VERSION").as_bytes()),
            GET_OS => Some(b"UnboundOS"),
            GET_ABI => Some(b"1.5-Unbound"),
            GET_HARDWARE => Some(b"NW N0120"),
            GET_TRANSFER_BLOCK => Some(b"256"),
            _ => None,
        }
    }

    fn queue_legacy_packet(&self, length: usize) {
        let mut packet = Packet {
            data: [0; TRANSFER_BLOCK],
            length,
        };
        packet.data[..length].copy_from_slice(&self.usb_packet[..length]);
        cortex_m::interrupt::free(|cs| {
            WORK.borrow(cs).replace(Some(packet));
            RESPONSE
                .borrow(cs)
                .replace(Some(Response::status(STATUS_RECEIVED)));
        });
    }

    fn begin_fast_block(&mut self, length: usize) {
        let payload_length = (length >= 9)
            .then(|| u32::from_le_bytes(self.usb_packet[5..9].try_into().unwrap()) as usize);
        self.fast_remaining = Some(
            payload_length
                .and_then(|payload| payload.checked_add(9))
                .unwrap_or(length),
        );
    }

    fn append_fast_packet(&mut self, length: usize) {
        let end = self.block_len + length;
        if end > TRANSFER_BLOCK {
            self.block_len = 0;
            self.fast_remaining = None;
            status(STATUS_INVALID);
            return;
        }
        self.block[self.block_len..end].copy_from_slice(&self.usb_packet[..length]);
        self.block_len = end;
        let remaining = self.fast_remaining.as_mut().unwrap();
        *remaining = remaining.saturating_sub(length);
        if self.block_len < TRANSFER_BLOCK && *remaining != 0 && length == MAX_PACKET {
            return;
        }

        let mut packet = Packet {
            data: [0; TRANSFER_BLOCK],
            length: self.block_len,
        };
        packet.data[..self.block_len].copy_from_slice(&self.block[..self.block_len]);
        cortex_m::interrupt::free(|cs| WORK.borrow(cs).replace(Some(packet)));
        self.block_len = 0;
        if *remaining == 0 {
            self.fast_remaining = None;
        }
    }
}

struct Packet {
    data: [u8; TRANSFER_BLOCK],
    length: usize,
}

#[derive(Clone, Copy)]
struct NwaReservation {
    slot: u32,
    length: u32,
}

#[derive(Clone, Copy)]
struct ThemeReservation {
    slot: u32,
    length: u32,
}

#[derive(Clone, Copy)]
struct Response {
    data: [u8; 5],
    length: usize,
}

impl Response {
    const fn status(status: u8) -> Self {
        Self {
            data: [status, 0, 0, 0, 0],
            length: 1,
        }
    }

    const fn placement(status: u8, slot: u32) -> Self {
        let address = slot.to_le_bytes();
        Self {
            data: [status, address[0], address[1], address[2], address[3]],
            length: 5,
        }
    }
}

struct Transfer {
    command: Option<u8>,
    address: u32,
    remaining: u32,
    erased: Option<u32>,
    header_checked: bool,
    page: [u8; PAGE_SIZE],
    page_len: usize,
    nwa_slot: Option<u32>,
    theme_slot: Option<u32>,
}

impl Transfer {
    const fn new() -> Self {
        Self {
            command: None,
            address: 0,
            remaining: 0,
            erased: None,
            header_checked: false,
            page: [0; PAGE_SIZE],
            page_len: 0,
            nwa_slot: None,
            theme_slot: None,
        }
    }

    fn begin(
        &mut self,
        packet: &[u8],
        nwa_reservation: &mut Option<NwaReservation>,
        theme_reservation: &mut Option<ThemeReservation>,
    ) -> Result<usize, u8> {
        if packet.len() < 9 || self.command.is_some() {
            return Err(STATUS_INVALID);
        }
        let command = match packet[0] {
            SEND_APP_FAST => SEND_APP,
            SEND_FILES_FAST => SEND_FILES,
            SEND_THEME_FAST => SEND_THEME,
            command => command,
        };
        let address = u32::from_le_bytes(packet[1..5].try_into().unwrap());
        let length = u32::from_le_bytes(packet[5..9].try_into().unwrap());
        let end = address.checked_add(length).ok_or(STATUS_INVALID)?;
        if length == 0 {
            return Err(STATUS_INVALID);
        }
        match command {
            SEND_APP
                if address == APP_START
                    && end <= address + SECTOR_SIZE
                    && address.is_multiple_of(SECTOR_SIZE) => {}
            // The web flasher allows a 40-character basename plus the `.py` suffix.
            SEND_SCRIPT if address == 0 && length <= (32 * 1024 + 44) as u32 => {
                self.command = Some(command);
                self.address = 0;
                self.remaining = length;
                self.erased = None;
                self.header_checked = true;
                self.page_len = 0;
                self.nwa_slot = None;
                self.theme_slot = None;
                return Ok(9);
            }
            SEND_NWA_PLACE if address == 0 => {
                if nwa_reservation.is_some()
                    || theme_reservation.is_some()
                    || length > librecalc_abi::NWA_END - librecalc_abi::NWA_START
                {
                    return Err(STATUS_NWA_STORAGE);
                }
                let slot = crate::nwa::reserve(length).ok_or(STATUS_NWA_STORAGE)?;
                *nwa_reservation = Some(NwaReservation { slot, length });
                self.command = Some(command);
                self.address = slot;
                self.remaining = 0;
                self.erased = None;
                self.header_checked = true;
                self.page_len = 0;
                self.nwa_slot = Some(slot);
                self.theme_slot = None;
                return Ok(9);
            }
            SEND_FILES
                if nwa_reservation.is_some_and(|reserved| {
                    reserved.slot == address && reserved.length == length
                }) =>
            {
                self.nwa_slot = Some(address);
                self.address = address + NWA_RECORD_SIZE;
            }
            INIT_THEME if address == 0 => {
                if nwa_reservation.is_some()
                    || theme_reservation.is_some()
                    || length > librecalc_abi::NWA_END - librecalc_abi::NWA_START
                {
                    return Err(STATUS_THEME_STORAGE);
                }
                let slot = crate::theme::reserve(length).ok_or(STATUS_THEME_STORAGE)?;
                *theme_reservation = Some(ThemeReservation { slot, length });
                self.command = Some(command);
                self.address = slot;
                self.remaining = 0;
                self.erased = None;
                self.header_checked = true;
                self.page_len = 0;
                self.nwa_slot = None;
                self.theme_slot = Some(slot);
                return Ok(9);
            }
            SEND_THEME
                if theme_reservation.is_some_and(|reserved| {
                    reserved.slot == address && reserved.length == length
                }) =>
            {
                self.theme_slot = Some(address);
                self.address = address;
            }
            SEND_NWA
                if address == 0 && length <= librecalc_abi::NWA_END - librecalc_abi::NWA_START =>
            {
                if nwa_reservation.is_some() || theme_reservation.is_some() {
                    return Err(STATUS_NWA_STORAGE);
                }
                let slot = crate::nwa::reserve(length).ok_or(STATUS_NWA_STORAGE)?;
                self.nwa_slot = Some(slot);
                self.address = slot + NWA_RECORD_SIZE;
            }
            _ => return Err(STATUS_DENIED),
        }
        if command == SEND_APP && length != SECTOR_SIZE {
            return Err(STATUS_INVALID);
        }
        self.command = Some(command);
        if !matches!(command, SEND_NWA | SEND_FILES | SEND_THEME) {
            self.address = address;
        }
        self.remaining = length;
        self.erased = None;
        self.header_checked = false;
        self.page_len = 0;
        if !matches!(command, SEND_NWA | SEND_FILES) {
            self.nwa_slot = None;
        }
        if command != SEND_THEME {
            self.theme_slot = None;
        }
        if command == SEND_NWA {
            // reserve() above filled this field; keep it only for this transfer.
            self.nwa_slot = Some(self.address - NWA_RECORD_SIZE);
        }
        Ok(9)
    }
}

fn status(status: u8) {
    cortex_m::interrupt::free(|cs| RESPONSE.borrow(cs).replace(Some(Response::status(status))));
    NVIC::pend(Interrupt::OTG_HS);
}

fn placement_status(code: u8, slot: u32) {
    cortex_m::interrupt::free(|cs| {
        RESPONSE
            .borrow(cs)
            .replace(Some(Response::placement(code, slot)))
    });
    NVIC::pend(Interrupt::OTG_HS);
}

#[unsafe(link_section = ".ram_code")]
fn process_packet(packet: &Packet) {
    let Ok(offset) = cortex_m::interrupt::free(|cs| {
        let mut transfer = TRANSFER.borrow(cs).borrow_mut();
        let mut nwa = NWA_RESERVATION.borrow(cs).borrow_mut();
        let mut theme = THEME_RESERVATION.borrow(cs).borrow_mut();
        match transfer.command {
            Some(_) => Ok(0),
            None => transfer.begin(&packet.data[..packet.length], &mut nwa, &mut theme),
        }
    })
    .map_err(|error| {
        status(error);
    }) else {
        return;
    };
    let placement = cortex_m::interrupt::free(|cs| {
        let transfer = TRANSFER.borrow(cs).borrow();
        let code = match transfer.command {
            Some(SEND_NWA_PLACE) => Some(STATUS_NWA_PLACE),
            Some(INIT_THEME) => Some(STATUS_THEME_PLACE),
            _ => None,
        };
        (code, transfer.nwa_slot.or(transfer.theme_slot))
    });
    if let Some(code) = placement.0 {
        if packet.length != offset {
            fail_transfer(STATUS_INVALID);
            return;
        }
        cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow_mut().command = None);
        if let Some(slot) = placement.1 {
            placement_status(code, slot);
        } else {
            fail_transfer(if code == STATUS_THEME_PLACE {
                STATUS_THEME_STORAGE
            } else {
                STATUS_NWA_STORAGE
            });
        }
        return;
    }
    let data = &packet.data[offset..packet.length];
    let remaining = cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow().remaining);
    if data.is_empty() || data.len() as u32 > remaining {
        fail_transfer(STATUS_INVALID);
        return;
    }
    if cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow().command == Some(SEND_SCRIPT)) {
        let done = cortex_m::interrupt::free(|cs| {
            let mut transfer = TRANSFER.borrow(cs).borrow_mut();
            let at = transfer.address as usize;
            let end = at.saturating_add(data.len());
            if end > 32 * 1024 + 64 {
                return Err(STATUS_SCRIPT_INVALID);
            }
            SCRIPT_DATA.borrow(cs).borrow_mut()[at..end].copy_from_slice(data);
            transfer.address = end as u32;
            transfer.remaining -= data.len() as u32;
            Ok(transfer.remaining == 0)
        });
        let Ok(done) = done else {
            fail_transfer(STATUS_SCRIPT_INVALID);
            return;
        };
        if done {
            if finish_script().is_err() {
                fail_transfer(STATUS_SCRIPT_STORAGE);
                return;
            }
            cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow_mut().command = None);
        }
        status(STATUS_OK);
        return;
    }
    let header_valid = cortex_m::interrupt::free(|cs| {
        let mut transfer = TRANSFER.borrow(cs).borrow_mut();
        if !transfer.header_checked {
            let valid = match transfer.command {
                Some(SEND_APP) => {
                    data.len() >= 40
                        && &data[..4] == b"LCAP"
                        && u32::from_le_bytes(data[4..8].try_into().unwrap()) == 2
                }
                Some(SEND_NWA | SEND_FILES) => {
                    data.len() >= 52
                        && &data[..4] == b"\x7fELF"
                        && data[4] == 1
                        && data[5] == 1
                        && u16::from_le_bytes(data[16..18].try_into().unwrap()) == 1
                        && u16::from_le_bytes(data[18..20].try_into().unwrap()) == 40
                }
                Some(SEND_THEME) => {
                    data.len() >= 8
                        && &data[..4] == b"LCTH"
                        && matches!(
                            u16::from_le_bytes(data[4..6].try_into().unwrap()),
                            1 | 2 | 3
                        )
                        && u16::from_le_bytes(data[6..8].try_into().unwrap()) == 128
                }
                _ => false,
            };
            if !valid {
                return Err(STATUS_INVALID);
            }
            transfer.header_checked = true;
        }
        Ok(())
    });
    if header_valid.is_err() {
        fail_transfer(STATUS_INVALID);
        return;
    }
    let mut offset = 0;
    while offset < data.len() {
        let copied = cortex_m::interrupt::free(|cs| {
            let mut transfer = TRANSFER.borrow(cs).borrow_mut();
            let page_start = transfer.page_len;
            let available = PAGE_SIZE - page_start;
            let copied = (data.len() - offset).min(available);
            let end = page_start + copied;
            transfer.page[page_start..end].copy_from_slice(&data[offset..offset + copied]);
            transfer.page_len = end;
            transfer.address += copied as u32;
            transfer.remaining -= copied as u32;
            copied
        });
        if copied == 0 {
            fail_transfer(STATUS_INVALID);
            return;
        }
        offset += copied;

        let flush = cortex_m::interrupt::free(|cs| {
            let transfer = TRANSFER.borrow(cs).borrow();
            transfer.page_len == PAGE_SIZE || transfer.remaining == 0
        });
        if flush {
            if let Err(error) = flush_page() {
                fail_transfer(error);
                return;
            }
        }
    }
    let finalize = cortex_m::interrupt::free(|cs| {
        let transfer = TRANSFER.borrow(cs).borrow();
        (
            transfer.remaining == 0,
            transfer.command,
            transfer.nwa_slot,
            transfer.theme_slot,
        )
    });
    if finalize.0 && matches!(finalize.1, Some(SEND_NWA | SEND_FILES)) {
        if let Some(slot) = finalize.2 {
            if let Err(error) = crate::nwa::finalize(slot, finalize_length(slot)) {
                fail_transfer(nwa_status(error));
                return;
            }
        }
        cortex_m::interrupt::free(|cs| NWA_RESERVATION.borrow(cs).replace(None));
    }
    if finalize.0 && finalize.1 == Some(SEND_THEME) {
        let reservation = cortex_m::interrupt::free(|cs| *THEME_RESERVATION.borrow(cs).borrow());
        let Some(reserved) = reservation.filter(|reserved| Some(reserved.slot) == finalize.3)
        else {
            fail_transfer(STATUS_THEME_INVALID);
            return;
        };
        if crate::theme::finalize(reserved.slot, reserved.length).is_err() {
            fail_transfer(STATUS_THEME_INVALID);
            return;
        }
        cortex_m::interrupt::free(|cs| THEME_RESERVATION.borrow(cs).replace(None));
    }
    cortex_m::interrupt::free(|cs| {
        let mut transfer = TRANSFER.borrow(cs).borrow_mut();
        if transfer.remaining == 0 {
            transfer.command = None;
        }
    });
    status(STATUS_OK);
}

fn nwa_status(error: librecalc_abi::Error) -> u8 {
    if error == librecalc_abi::Error::ENOSYS || error == librecalc_abi::Error::ENOTSUP {
        STATUS_NWA_UNSUPPORTED
    } else if error == librecalc_abi::Error::ENOMEM {
        STATUS_NWA_MEMORY
    } else if error == librecalc_abi::Error::EIO {
        STATUS_NWA_FLASH
    } else if error == librecalc_abi::Error::EOVERFLOW {
        STATUS_NWA_OVERFLOW
    } else if error == librecalc_abi::Error::EABI {
        STATUS_NWA_INVALID
    } else {
        STATUS_INVALID
    }
}

fn finish_script() -> Result<(), ()> {
    cortex_m::interrupt::free(|cs| {
        let data = SCRIPT_DATA.borrow(cs).borrow();
        let used = TRANSFER.borrow(cs).borrow().address as usize;
        if used < 2 {
            return Err(());
        }
        let name_len = usize::from(data[0]);
        if !(4..=43).contains(&name_len) || 1 + name_len >= used {
            return Err(());
        }
        let name = &data[1..1 + name_len];
        if !name
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_' || *byte == b'-' || *byte == b'.')
            || !name
                .first()
                .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
            || !name.ends_with(b".py")
        {
            return Err(());
        }
        let source = &data[1 + name_len..used];
        if core::str::from_utf8(source).is_err() {
            return Err(());
        }
        let mut key_buf = [0u8; 64];
        let prefix = b"python/";
        key_buf[..prefix.len()].copy_from_slice(prefix);
        key_buf[prefix.len()..prefix.len() + name.len()].copy_from_slice(name);
        let key = &key_buf[..prefix.len() + name.len()];
        let others: usize = (0..)
            .map_while(|index| crate::store::keys(b"python/", index).ok())
            .filter(|other| *other != key)
            .filter_map(|other| crate::store::get(other).ok())
            .map(<[u8]>::len)
            .sum();
        if others.saturating_add(source.len()) > librecalc_abi::PYTHON_QUOTA {
            return Err(());
        }
        crate::store::set(key, source).map_err(|_| ())
    })
}

fn finalize_length(slot: u32) -> u32 {
    cortex_m::interrupt::free(|cs| {
        let transfer = TRANSFER.borrow(cs).borrow();
        transfer.address.saturating_sub(slot + NWA_RECORD_SIZE)
    })
}

#[unsafe(link_section = ".ram_code")]
fn flush_page() -> Result<(), u8> {
    let (page_address, page_len, sector, erase) = cortex_m::interrupt::free(|cs| {
        let transfer = TRANSFER.borrow(cs).borrow();
        let page_address = transfer.address.checked_sub(transfer.page_len as u32);
        let sector = page_address.map(|address| address & !(SECTOR_SIZE - 1));
        (
            page_address,
            transfer.page_len,
            sector,
            sector.is_some_and(|sector| transfer.erased != Some(sector)),
        )
    });
    let (Some(page_address), Some(sector)) = (page_address, sector) else {
        return Err(STATUS_INVALID);
    };
    if page_len == 0 {
        return Ok(());
    }
    if erase {
        flash_update::erase_sector(sector).map_err(|error| flash_status(error, true))?;
        cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow_mut().erased = Some(sector));
    }
    cortex_m::interrupt::free(|cs| {
        let transfer = TRANSFER.borrow(cs).borrow();
        flash_update::program(page_address, &transfer.page[..page_len])
    })
    .map_err(|error| flash_status(error, false))?;
    cortex_m::interrupt::free(|cs| TRANSFER.borrow(cs).borrow_mut().page_len = 0);
    Ok(())
}

#[unsafe(link_section = ".ram_code")]
fn flash_status(error: flash_update::Error, erase: bool) -> u8 {
    match (erase, error) {
        (true, flash_update::Error::Address) => STATUS_ERASE_ADDRESS,
        (true, flash_update::Error::ControllerBusy) => STATUS_ERASE_CONTROLLER,
        (true, flash_update::Error::Transfer) => STATUS_ERASE_TRANSFER,
        (true, flash_update::Error::FlashBusy) => STATUS_ERASE_FLASH_BUSY,
        (true, flash_update::Error::Flash) => STATUS_ERASE_COMMAND,
        (false, flash_update::Error::Address) => STATUS_PROGRAM_ADDRESS,
        (false, flash_update::Error::ControllerBusy) => STATUS_PROGRAM_CONTROLLER,
        (false, flash_update::Error::Transfer) => STATUS_PROGRAM_TRANSFER,
        (false, flash_update::Error::FlashBusy) => STATUS_PROGRAM_FLASH_BUSY,
        (false, flash_update::Error::Flash) => STATUS_PROGRAM_COMMAND,
    }
}

#[unsafe(link_section = ".ram_code")]
fn fail_transfer(error: u8) {
    cortex_m::interrupt::free(|cs| {
        let mut transfer = TRANSFER.borrow(cs).borrow_mut();
        if matches!(transfer.command, Some(SEND_NWA | SEND_FILES)) {
            NWA_RESERVATION.borrow(cs).replace(None);
        }
        if matches!(transfer.command, Some(INIT_THEME | SEND_THEME)) {
            THEME_RESERVATION.borrow(cs).replace(None);
        }
        transfer.command = None;
        transfer.nwa_slot = None;
        transfer.theme_slot = None;
    });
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
            if let Some(response) =
                cortex_m::interrupt::free(|cs| RESPONSE.borrow(cs).borrow_mut().take())
            {
                self.response = response.data;
                self.response_len = response.length;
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
        match self.out_ep.read(&mut self.usb_packet) {
            Ok(length) => {
                let starts_fast = self.fast_remaining.is_none()
                    && length != 0
                    && matches!(
                        self.usb_packet[0],
                        SEND_APP_FAST | SEND_FILES_FAST | SEND_THEME_FAST
                    );
                if starts_fast {
                    self.begin_fast_block(length);
                }
                if self.fast_remaining.is_some() {
                    self.append_fast_packet(length);
                } else {
                    self.queue_legacy_packet(length);
                }
            }
            Err(UsbError::WouldBlock) => {}
            Err(_) => status(STATUS_INVALID),
        }
    }

    fn reset(&mut self) {
        cortex_m::interrupt::free(|cs| {
            TRANSFER.borrow(cs).replace(Transfer::new());
            NWA_RESERVATION.borrow(cs).replace(None);
            THEME_RESERVATION.borrow(cs).replace(None);
            WORK.borrow(cs).replace(None);
            RESPONSE.borrow(cs).replace(None);
        });
        self.response_len = 0;
        self.block_len = 0;
        self.fast_remaining = None;
    }

    fn endpoint_out(&mut self, addr: EndpointAddress) {
        if addr == self.out_ep.address() {}
    }
}
