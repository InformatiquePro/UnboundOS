// SPDX-License-Identifier: GPL-3.0-only

use cortex_m::register::control::{self, Npriv};
use cortex_m_rt::ExceptionFrame;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use librecalc_abi::{Error, Rect, setting};
use n0120_hardware::{EXTERNAL_FLASH_END, EXTERNAL_FLASH_START, Led, micros};

use crate::{memory, process, settings};

static mut EXAM_LED: Option<Led> = None;
static mut LAST_LED_STATE: Option<bool> = None;
static mut USER_LED_COLOR: u16 = 0;

const fn unpack_rgb565(raw: u16) -> Rgb565 {
    Rgb565::new(
        ((raw >> 11) & 0x1F) as u8,
                ((raw >> 5) & 0x3F) as u8,
                (raw & 0x1F) as u8,
    )
}

pub fn init_led() {
    let mut led = Led::new();
    led.set_color(Rgb565::BLACK);
    unsafe {
        EXAM_LED = Some(led);
        LAST_LED_STATE = Some(false);
        USER_LED_COLOR = 0;
    }
}

pub fn set_user_led(rgb565: u16) {
    unsafe {
        USER_LED_COLOR = rgb565;
    }
    if settings::get(setting::EXAM_MODE) == 1 {
        return;
    }
    unsafe {
        LAST_LED_STATE = None;
        if let Some(led) = (&raw mut EXAM_LED).as_mut().and_then(|opt| opt.as_mut()) {
            led.set_color(unpack_rgb565(rgb565));
        }
    }
}

pub fn update_exam_led() {
    let exam_active = settings::get(setting::EXAM_MODE) == 1;
    if !exam_active {
        unsafe {
            if core::ptr::addr_of!(LAST_LED_STATE).read().is_some() {
                LAST_LED_STATE = None;
                let user_color = core::ptr::addr_of!(USER_LED_COLOR).read();
                if let Some(led) = (&raw mut EXAM_LED).as_mut().and_then(|opt| opt.as_mut()) {
                    led.set_color(unpack_rgb565(user_color));
                }
            }
        }
        return;
    }

    let now_us = micros();
    let should_light = ((now_us / 500_000) % 2) == 0;

    unsafe {
        if core::ptr::addr_of!(LAST_LED_STATE).read() == Some(should_light) {
            return;
        }
        LAST_LED_STATE = Some(should_light);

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
