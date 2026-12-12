// SPDX-License-Identifier: GPL-3.0-only
use core::cell::{Cell, RefCell};
use cortex_m::interrupt::Mutex;
use librecalc_abi::{Error, Key};
use n0120_hardware::{Backlight, micros};

static STATE: Mutex<Cell<(u64, bool, u8)>> = Mutex::new(Cell::new((0, false, 0)));
static HOME_HOLD: Mutex<Cell<(u64, bool)>> = Mutex::new(Cell::new((0, false)));
type Screen = (Backlight, u8, u64, u64);
static SCREEN: Mutex<RefCell<Option<Screen>>> = Mutex::new(RefCell::new(None));

const FORCE_CLOSE: u64 = 1 << Key::Shift as u8 | 1 << Key::Alpha as u8 | 1 << Key::Home as u8;

/// Applies the brightness setting, a backlight level from 1 to 15 (0 = the default, 8).
pub fn set_brightness(level: u32) {
    let level = if level == 0 {
        8
    } else {
        level.min(Backlight::MAX_LEVEL.into()) as u8
    };
    cortex_m::interrupt::free(|cs| {
        let mut screen = SCREEN.borrow(cs).borrow_mut();
        match screen.as_mut() {
            Some((backlight, saved, ..)) => {
                *saved = level;
                backlight.set_level(level);
            }
            None => *screen = Some((Backlight::new(level), level, micros(), micros())),
        }
    });
}

pub fn scan(owner: u32, next: &mut Option<usize>) -> u64 {
    crate::usb::service();
    let mut keys = n0120_hardware::read_keyboard();
    let now = micros();
    let (idle, level) = cortex_m::interrupt::free(|cs| {
        let mut screen = SCREEN.borrow(cs).borrow_mut();
        let (backlight, level, active, scanned) = screen.as_mut().unwrap();
        if keys != 0 || n0120_hardware::usb_powered() || now - *scanned > 1_000_000 {
            *active = now;
        }
        *scanned = now;
        let idle = now - *active;
        backlight.set_level(if idle >= 30_000_000 { 0 } else { *level });
        (idle, *level)
    });
    if Key::OnOff.is_pressed(keys) || idle >= 180_000_000 {
        let exam = crate::settings::get(librecalc_abi::setting::EXAM_MODE) == 1;
        let backlight = n0120_hardware::standby(exam, level);
        let now = micros();
        cortex_m::interrupt::free(|cs| {
            SCREEN
                .borrow(cs)
                .replace(Some((backlight, level, now, now)));
        });
        keys = n0120_hardware::read_keyboard();
    }
    let (keys, force_close) = cortex_m::interrupt::free(|cs| {
        let state = STATE.borrow(cs);
        let (previous, mut shift, mut alpha) = state.get();
        let pressed = keys & !previous;
        shift ^= Key::Shift.is_pressed(pressed);
        alpha = (alpha + u8::from(Key::Alpha.is_pressed(pressed))) % 3;
        let shown = keys
            | u64::from(crate::usb::computer()) << Key::Computer as u8
            | u64::from(shift) << Key::ShiftOn as u8
            | u64::from(alpha) << Key::AlphaOn as u8;
        if pressed & !(1 << Key::Shift as u8 | 1 << Key::Alpha as u8) != 0 {
            (shift, alpha) = (false, alpha & 2);
        }
        let force_close_combo = keys & FORCE_CLOSE == FORCE_CLOSE && pressed & FORCE_CLOSE != 0;
        let mut home_hold = HOME_HOLD.borrow(cs).get();
        let home_down = Key::Home.is_pressed(keys);
        let force_close_home = if home_down {
            if home_hold.0 == 0 {
                home_hold.0 = now;
            }
            if now.saturating_sub(home_hold.0) >= 3_000_000 && !home_hold.1 {
                home_hold.1 = true;
                true
            } else {
                false
            }
        } else {
            home_hold = (0, false);
            false
        };
        HOME_HOLD.borrow(cs).set(home_hold);
        let force_close = force_close_combo || force_close_home;
        if force_close {
            (shift, alpha) = (false, 0);
        }
        state.set((keys, shift, alpha));
        (shown, force_close)
    });
    if force_close {
        *next = Some(crate::process::exit(owner, Err(Error::EINTR)));
    }
    keys
}
