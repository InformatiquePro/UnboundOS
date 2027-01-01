// SPDX-License-Identifier: GPL-3.0-only

#![no_std]

pub use graphite_ui::*;

#[used]
static KEEP_I18N: fn(
    librecalc_i18n::Lang,
    &str,
) -> Option<&'static librecalc_i18n::Text> = librecalc_i18n::lookup;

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
