// SPDX-License-Identifier: GPL-3.0-only

#![no_std]

extern crate alloc;

use alloc::{string::String, vec::Vec};
use graphite_plot::{Plot, Window};
use graphite_ui::{Command, Font, Theme, Ui};
use librecalc_abi::Rect;

pub use graphite_ui::*;

#[used]
static KEEP_I18N: fn(
    librecalc_i18n::Lang,
    &str,
) -> Option<&'static librecalc_i18n::Text> = librecalc_i18n::lookup;

#[used]
#[unsafe(link_section = ".graphite_ui_keep")]
static KEEP_PLOT: (
    fn(&Window) -> bool,
    fn(&Window, f64, i16) -> f64,
    fn(&Window, f64, i16) -> f64,
    fn(&Window, f64, i16) -> f64,
    fn(&Window, f64, i16) -> f64,
    fn(&mut Window, f64, f64, f64),
    fn(&mut Window, f64, f64),
    fn(&mut Window, &mut Ui) -> bool,
    fn(f64, f64, f64) -> f64,
    fn(f64, f64) -> String,
    fn(i16, i16, Window, &Theme) -> Plot,
    fn(i16, i16, Window, &Theme) -> Plot,
    fn(&mut Plot),
    fn(&Plot, f64, f64) -> (f64, f64),
    fn(&mut Plot, Rect, u16, u8),
    fn(&mut Plot, &str, i16, i16, Font, u16),
    fn(&mut Plot, &str, f64, f64, u16),
    fn(&Plot) -> Vec<(i16, i16)>,
    fn(&Plot, &mut [(i16, i16)], i32, f64, f64),
    fn(&mut Plot, u16, u8, Vec<(i16, i16)>, u8),
    fn(&mut Plot, u16, &mut dyn FnMut(f64) -> f64),
    fn(&mut Plot, u16, &mut dyn FnMut(f64) -> f64, f64, f64),
    fn(&mut Plot, u16, (f64, f64), (f64, f64)),
    fn(&mut Plot, u16, &[(f64, f64)]),
    fn(&mut Plot, u16, f64, f64, i16),
    fn(&mut Plot, u16, f64, f64),
    fn(&mut Plot, u16, u8, (f64, f64), (f64, f64)),
    fn(&mut Plot, u16, u8, &mut dyn FnMut(f64) -> f64, f64, f64),
    fn(&mut Plot, u16, f64),
    fn(&mut Plot, u16, f64),
    fn(&mut Plot, u16, f64, f64),
    fn(&mut Plot, Command),
    fn(Plot) -> Vec<Command>,
) = (
    Window::is_valid,
    Window::x_at,
    Window::y_at,
    Window::column,
    Window::row,
    Window::zoom,
    Window::pan,
    Window::navigate,
    graphite_plot::tick_step,
    graphite_plot::tick_label,
    Plot::new,
    Plot::blank,
    Plot::axes,
    Plot::pixel,
    Plot::rect,
    Plot::text_at,
    Plot::label,
    Plot::runs,
    Plot::add_run,
    Plot::push_runs,
    Plot::curve,
    Plot::curve_between,
    Plot::segment,
    Plot::polyline,
    Plot::dot,
    Plot::cross,
    Plot::bar,
    Plot::fill_under,
    Plot::vertical,
    Plot::horizontal,
    Plot::cursor,
    Plot::push,
    Plot::finish,
);

struct AppHeap;

unsafe impl core::alloc::GlobalAlloc for AppHeap {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        unsafe { ((*librecalc_abi::app::APP_HEAP).alloc)(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: core::alloc::Layout) {
        unsafe { ((*librecalc_abi::app::APP_HEAP).dealloc)(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: AppHeap = AppHeap;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    librecalc_abi::app::crash()
}
