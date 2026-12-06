// SPDX-License-Identifier: GPL-3.0-only

use cortex_m::register::control::{self, Npriv};
use cortex_m_rt::ExceptionFrame;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use librecalc_abi::{Error, Rect, setting};
use n0120_hardware::{EXTERNAL_FLASH_END, EXTERNAL_FLASH_START, Led, micros};

use crate::{memory, process, settings};

static mut EXAM_LED: Option<Led> = None;
static mut LAST_EXAM_BLINK: Option<bool> = None;
static mut USER_LED_CONFIG: u32 = 0;

const fn unpack_rgb565(raw: u16) -> Rgb565 {
    Rgb565::new(
        ((raw >> 11) & 0x1F) as u8,
                ((raw >> 5) & 0x3F) as u8,
                (raw & 0x1F) as u8,
    )
}

fn pack_rgb565(r: u8, g: u8, b: u8) -> u16 {
    let r5 = u16::from(r.min(31));
    let g6 = u16::from(g.min(63));
    let b5 = u16::from(b.min(31));
    (r5 << 11) | (g6 << 5) | b5
}

fn hsv_to_rgb565(hue: u32) -> u16 {
    let h = hue % 360;
    let sector = h / 60;
    let f = h % 60;
    let up31 = ((f * 31) / 59) as u8;
    let down31 = (31 - up31) as u8;
    let up63 = ((f * 63) / 59) as u8;
    let down63 = (63 - up63) as u8;

    match sector {
        0 => pack_rgb565(31, up63, 0),
        1 => pack_rgb565(down31, 63, 0),
        2 => pack_rgb565(0, 63, up31),
        3 => pack_rgb565(0, down63, 31),
        4 => pack_rgb565(up31, 0, 31),
        _ => pack_rgb565(31, 0, down31),
    }
}

fn compute_user_color(config: u32, now_ms: u64) -> u16 {
    let raw = (config & 0xFFFF) as u16;
    let effect = (config >> 16) & 0x0F;
    let speed = ((config >> 20) & 0x0F).max(1) as u64;

    let r = ((raw >> 11) & 0x1F) as u8;
    let g = ((raw >> 5) & 0x3F) as u8;
    let b = (raw & 0x1F) as u8;

    match effect {
        0 => raw, // Fixe
        1 => {
            // Clignotement
            let period_ms = (1200 / speed).max(80);
            if (now_ms / period_ms) % 2 == 0 { raw } else { 0 }
        }
        2 => {
            // Respiration
            let cycle_ms = (2400 / speed).max(200);
            let phase = (now_ms % cycle_ms) * 200 / cycle_ms;
            let level = if phase < 100 { phase } else { 200 - phase } as u32;
            pack_rgb565(
                (u32::from(r) * level / 100) as u8,
                        (u32::from(g) * level / 100) as u8,
                        (u32::from(b) * level / 100) as u8,
            )
        }
        3 => {
            // Dégradé Arc-en-ciel
            let hue = ((now_ms * speed / 15) % 360) as u32;
            hsv_to_rgb565(hue)
        }
        4 => {
            // Gyrophare Police
            let step = (now_ms * speed / 140) % 6;
            match step {
                0 | 2 => pack_rgb565(31, 0, 0),
                3 | 5 => pack_rgb565(0, 0, 31),
                _ => 0,
            }
        }
        _ => raw,
    }
}

pub fn init_led() {
    let mut led = Led::new();
    led.set_color(Rgb565::BLACK);
    unsafe {
        EXAM_LED = Some(led);
        LAST_EXAM_BLINK = None;
        USER_LED_CONFIG = 0;
    }
}

pub fn set_user_led(config: u32) {
    unsafe {
        USER_LED_CONFIG = config;
    }
    if settings::get(setting::EXAM_MODE) == 1 {
        return;
    }
    let color = compute_user_color(config, micros() / 1_000);
    unsafe {
        LAST_EXAM_BLINK = None;
        if let Some(led) = (&raw mut EXAM_LED).as_mut().and_then(|opt| opt.as_mut()) {
            led.set_color(unpack_rgb565(color));
        }
    }
}

pub fn on_app_exit() {
    let config = unsafe { core::ptr::addr_of!(USER_LED_CONFIG).read() };
    let keep_on_exit = ((config >> 24) & 1) == 1;
    if !keep_on_exit {
        set_user_led(0);
    }
}

pub fn update_exam_led() {
    let exam_active = settings::get(setting::EXAM_MODE) == 1;
    let now_us = micros();

    if !exam_active {
        let config = unsafe { core::ptr::addr_of!(USER_LED_CONFIG).read() };
        let color = compute_user_color(config, now_us / 1_000);
        unsafe {
            LAST_EXAM_BLINK = None;
            if let Some(led) = (&raw mut EXAM_LED).as_mut().and_then(|opt| opt.as_mut()) {
                led.set_color(unpack_rgb565(color));
            }
        }
        return;
    }

    let should_light = ((now_us / 500_000) % 2) == 0;
    unsafe {
        if core::ptr::addr_of!(LAST_EXAM_BLINK).read() == Some(should_light) {
            return;
        }
        LAST_EXAM_BLINK = Some(should_light);

        if let Some(led) = (&raw mut EXAM_LED).as_mut().and_then(|opt| opt.as_mut()) {
            if should_light {
                // Orange vif en RGB565 (Rouge = 31/31, Vert = 20/63, Bleu = 0/31)
                led.set_color(Rgb565::new(31, 20, 0));
            } else {
                led.set_color(Rgb565::BLACK);
            }
        }
    }
}

#[unsafe(naked)]
#[unsafe(export_name = "SVCall")]
unsafe extern "C" fn svc_entry() {
    core::arch::naked_asm!(
        "tst lr, #4",
        "bne 1f",
        "mrs r0, MSP",
        "mov r1, lr",
        "bl {kernel_call}",
        "bx r0",
        "1:",
        "mrs r0, PSP",
        "tst lr, #0x10",
        "it eq",
        "vstmdbeq r0!, {{s16-s31}}",
        "stmdb r0!, {{r4-r11, lr}}",
        "msr PSP, r0",
        "bl {app_call}",
        "ldmia r0!, {{r4-r11, lr}}",
        "tst lr, #0x10",
        "it eq",
        "vldmiaeq r0!, {{s16-s31}}",
        "msr PSP, r0",
        "bx lr",
        kernel_call = sym kernel_call,
        app_call = sym app_call,
    );
}

extern "C" fn kernel_call(frame: &mut ExceptionFrame, exc_return: u32) -> u32 {
    let Some(stack_ptr) = call(frame, 0) else {
        return exc_return;
    };
    unsafe {
        cortex_m::register::psp::write(stack_ptr as u32 + 36);
        let mut control = control::read();
        control.set_npriv(Npriv::Unprivileged);
        control::write(control);
    }
    0xFFFF_FFFD
}

extern "C" fn app_call(stack_ptr: usize) -> usize {
    let frame = unsafe { &mut *process::frame(stack_ptr).cast::<ExceptionFrame>() };
    let (owner, _) = process::current().expect("app SVC without a process");
    call(frame, owner).unwrap_or(stack_ptr)
}

fn call(frame: &mut ExceptionFrame, owner: u32) -> Option<usize> {
    crate::usb::service();
    update_exam_led();

    let mut next = None;
    let result = librecalc_abi::syscall_definitions!(
        kernel_dispatch,
        owner,
        &mut next,
        |address, length, write| {
            let in_flash = address >= EXTERNAL_FLASH_START
            && address
            .checked_add(length)
            .is_some_and(|end| end <= EXTERNAL_FLASH_END);
            if owner == 0
                || memory::owns(owner, address as usize, length as usize)
                || !write && in_flash
                {
                    Ok(())
                } else {
                    Err(Error::EFAULT)
                }
        },
        frame.r12(),
                                                     [frame.r0(), frame.r1(), frame.r2(), frame.r3()]
    );
    if next.is_some() {
        return next;
    }
    let (status, value) = match result {
        Ok(value) => (0, value),
        Err(error) => (error.code(), 0),
    };
    unsafe {
        frame.set_r0(status as u32);
        frame.set_r1(value as u32);
        frame.set_r2((value >> 32) as u32);
    }
    None
}

fn copy<'a>(text: &str, buffer: &'a mut [u8]) -> Result<&'a str, Error> {
    let target = buffer.get_mut(..text.len()).ok_or(Error::EMSGSIZE)?;
    target.copy_from_slice(text.as_bytes());
    core::str::from_utf8(target).map_err(|_| Error::EABI)
}
