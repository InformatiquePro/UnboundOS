// SPDX-License-Identifier: GPL-3.0-only
//! The exam LED blinks from SysTick, so no app can stop it.

use core::cell::RefCell;
use cortex_m::{
    interrupt::Mutex,
    peripheral::{SYST, syst::SystClkSource},
};
use cortex_m_rt::exception;
use embedded_graphics::{pixelcolor::Rgb565, prelude::RgbColor};
use n0120_hardware::{FAST_CPU_MHZ, Led};

static LED: Mutex<RefCell<Option<(Led, u32)>>> = Mutex::new(RefCell::new(None));

pub fn start(mut systick: SYST) {
    cortex_m::interrupt::free(|cs| LED.borrow(cs).replace(Some((Led::new(), 0))));
    systick.set_clock_source(SystClkSource::External);
    systick.set_reload(FAST_CPU_MHZ * 1_000_000 / 8 / 4 - 1);
    systick.clear_current();
    systick.enable_interrupt();
    systick.enable_counter();
}

#[exception]
fn SysTick() {
    cortex_m::interrupt::free(|cs| {
        if let Some((led, tick)) = LED.borrow(cs).borrow_mut().as_mut() {
            *tick = (*tick + 1) % 8;
            led.set_color(if *tick < 4 { Rgb565::YELLOW } else { Rgb565::BLACK });
        }
    });
}
