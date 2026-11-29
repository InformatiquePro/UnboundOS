// SPDX-License-Identifier: GPL-3.0-only

use core::{
    ptr::write_volatile,
    sync::atomic::{AtomicBool, Ordering},
};
use stm32h7::stm32h725;

use crate::{
    flash::detect_pcb_revision,
    mcu::{GPIOA, GPIOC, delay_us, set_field, wait_ready},
};

pub const KEYBOARD_ROWS: [u8; 9] = [1, 0, 2, 3, 6, 7, 8, 10, 15];
static REVISED: AtomicBool = AtomicBool::new(false);

pub(crate) fn keyboard_columns() -> [u8; 6] {
    if REVISED.load(Ordering::Relaxed) {
        [1, 9, 11, 4, 5, 6]
    } else {
        [1, 2, 3, 4, 5, 6]
    }
}

pub fn initialize_keyboard() {
    for pin in KEYBOARD_ROWS.map(u32::from) {
        // Open-drain outputs, released (high) until a scan pulls one row low.
        unsafe { write_volatile((GPIOA + 0x18) as *mut u32, 1 << pin) };
        set_field(GPIOA, 0x04, pin, 1, 1);
        set_field(GPIOA, 0x0C, pin * 2, 2, 0);
        set_field(GPIOA, 0x00, pin * 2, 2, 1);
    }
    let revised = detect_pcb_revision().is_some_and(|revision| revision >= 420);
    REVISED.store(revised, Ordering::Relaxed);
    for pin in keyboard_columns().map(u32::from) {
        set_field(GPIOC, 0x0C, pin * 2, 2, 1);
        set_field(GPIOC, 0x00, pin * 2, 2, 0);
    }
    if revised {
        return;
    }

    let rcc = unsafe { &*stm32h725::RCC::ptr() };
    let syscfg = unsafe { &*stm32h725::SYSCFG::ptr() };
    let adc = unsafe { &*stm32h725::ADC3::ptr() };
    let common = unsafe { &*stm32h725::ADC3_COMMON::ptr() };
    let reference = unsafe { &*stm32h725::VREFBUF::ptr() };
    rcc.apb4enr()
        .modify(|_, w| w.syscfgen().enabled().vrefen().enabled());
    rcc.ahb4enr().modify(|_, w| w.adc3en().enabled());
    let _ = rcc.ahb4enr().read().bits();
    // PC2_C/PC3_C are the legacy analog columns; disconnect the digital pads.
    syscfg
        .pmcr()
        .modify(|_, w| w.pc2so().set_bit().pc3so().set_bit());
    if adc.cr().read().adstart().bit() {
        adc.cr().modify(|_, w| w.adstp().set_bit());
        wait_ready("keyboard ADC stop", || !adc.cr().read().adstart().bit());
    }
    if adc.cr().read().aden().bit() {
        adc.cr().modify(|_, w| w.addis().set_bit());
        wait_ready("keyboard ADC disable", || !adc.cr().read().aden().bit());
    }
    // Use the same fixed 4 MHz CSI clock as the battery ADC.
    rcc.cr().modify(|_, w| w.csion().set_bit());
    wait_ready("keyboard ADC clock", || rcc.cr().read().csirdy().bit());
    rcc.d1ccipr().modify(|_, w| w.ckpersel().csi());
    rcc.d3ccipr().modify(|_, w| w.adcsel().per());
    common.ccr().write(|w| unsafe { w.bits(0) });
    reference
        .csr()
        .write(|w| unsafe { w.envr().set_bit().hiz().clear_bit().vrs().bits(0) });
    wait_ready("keyboard voltage reference", || {
        reference.csr().read().vrr().bit()
    });
    adc.cr()
        .modify(|_, w| w.deeppwd().clear_bit().advregen().set_bit());
    delay_us(20);
    adc.cr()
        .modify(|_, w| w.adcaldif().clear_bit().adcal().set_bit());
    wait_ready("keyboard ADC calibration", || {
        !adc.cr().read().adcal().bit()
    });
    delay_us(1);
    adc.ier().write(|w| unsafe { w.bits(0) });
    adc.cfgr().write(|w| unsafe { w.bits(0) }); // 12-bit, single sequence, software trigger.
    adc.cfgr2().write(|w| unsafe { w.bits(0) });
    adc.sqr1()
        .write(|w| unsafe { w.l().bits(1).sq1().bits(0).sq2().bits(1) });
    adc.smpr1()
        .write(|w| w.smp0().cycles2_5().smp1().cycles2_5());
    adc.isr().write(|w| w.adrdy().clear());
    adc.cr().modify(|_, w| w.aden().set_bit());
    wait_ready("keyboard ADC enable", || adc.isr().read().adrdy().bit());
}

pub fn read_keyboard() -> u64 {
    let rows = unsafe { &*stm32h725::GPIOA::ptr() };
    let columns = unsafe { &*stm32h725::GPIOC::ptr() };
    let pins = keyboard_columns();
    let legacy = !REVISED.load(Ordering::Relaxed);
    let mut keys = 0;

    for (row, pin) in KEYBOARD_ROWS.into_iter().enumerate() {
        rows.bsrr().write(|w| unsafe { w.bits(1 << (pin + 16)) });
        delay_us(100);
        let input = columns.idr().read().bits();
        let mut pressed = 0;
        for (column, pin) in pins.into_iter().enumerate() {
            if input & (1 << pin) == 0 {
                pressed |= 1 << column;
            }
        }
        if legacy {
            let low = read_analog_columns();
            set_field(GPIOA, 0x04, u32::from(pin), 1, 0);
            rows.bsrr().write(|w| unsafe { w.bits(1 << pin) });
            delay_us(5);
            let high = read_analog_columns();
            set_field(GPIOA, 0x04, u32::from(pin), 1, 1);
            pressed &= !0b110;
            for (column, (low, high)) in low.into_iter().zip(high).enumerate() {
                if low < 0x400 && high >= 0xc00 {
                    pressed |= 1 << (column + 1);
                }
            }
        }
        keys |= pressed << (row * pins.len());
        rows.bsrr().write(|w| unsafe { w.bits(1 << pin) });
    }

    keys
}

fn read_analog_columns() -> [u16; 2] {
    let adc = unsafe { &*stm32h725::ADC3::ptr() };
    adc.isr()
        .write(|w| w.eoc().clear().eos().clear().ovr().clear());
    adc.cr().modify(|_, w| w.adstart().set_bit());
    let mut samples = [0; 2];
    for sample in &mut samples {
        wait_ready("keyboard ADC conversion", || adc.isr().read().eoc().bit());
        *sample = adc.dr().read().rdata().bits();
    }
    wait_ready("keyboard ADC sequence", || adc.isr().read().eos().bit());
    samples
}
