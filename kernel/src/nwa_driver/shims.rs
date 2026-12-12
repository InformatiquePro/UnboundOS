//! EADK/newlib compatibility shims.

use super::*;

pub(super) fn shim_address(name: &[u8]) -> Option<u32> {
    Some(match name {
        b"eadk_display_draw_string" => eadk_display_draw_string as *const () as usize as u32,
        b"eadk_display_push_rect" => eadk_display_push_rect as *const () as usize as u32,
        b"eadk_display_push_rect_uniform" => {
            eadk_display_push_rect_uniform as *const () as usize as u32
        }
        b"eadk_display_pull_rect" => eadk_display_pull_rect as *const () as usize as u32,
        b"eadk_display_wait_for_vblank" => {
            eadk_display_wait_for_vblank as *const () as usize as u32
        }
        b"eadk_event_get" => eadk_event_get as *const () as usize as u32,
        b"eadk_keyboard_scan" => eadk_keyboard_scan as *const () as usize as u32,
        b"eadk_random" => eadk_random as *const () as usize as u32,
        b"eadk_timing_millis" => eadk_timing_millis as *const () as usize as u32,
        b"eadk_timing_usleep" => eadk_timing_usleep as *const () as usize as u32,
        b"eadk_timing_msleep" => eadk_timing_msleep as *const () as usize as u32,
        b"_sbrk" => nwa_sbrk as *const () as usize as u32,
        b"_printf_float" | b"numplay_launcher" => nwa_weak_stub as *const () as usize as u32,
        b"_data_section_start_ram" | b"_heap_start" => NWA_RAM_BASE,
        b"_heap_end" => NWA_SHIM_DATA,
        b"_data_section_end_ram" | b"_bss_section_start_ram" | b"_bss_section_end_ram" => {
            NWA_RAM_END
        }
        b"eadk_external_data" => NWA_EXTERNAL_DATA,
        b"eadk_external_data_size" => NWA_EXTERNAL_DATA_SIZE,
        b"__sf" => NWA_SHIM_DATA,
        _ => return None,
    })
}

#[inline(never)]
extern "C" fn nwa_weak_stub() -> u32 {
    0
}

extern "C" fn nwa_stdio_read(_reent: u32, _cookie: u32, _buffer: u32, _length: u32) -> i32 {
    0
}
extern "C" fn nwa_stdio_write(_reent: u32, _cookie: u32, _buffer: u32, length: u32) -> i32 {
    length as i32
}
extern "C" fn nwa_stdio_seek(_reent: u32, _cookie: u32, _offset: i32, _whence: i32) -> i32 {
    -1
}
extern "C" fn nwa_stdio_close(_reent: u32, _cookie: u32) -> i32 {
    0
}

pub(super) fn prepare_stdio() {
    const FILE_SIZE: usize = 0x68;
    const FLAGS: usize = 0x0c;
    const FILE_NUMBER: usize = 0x0e;
    const READ: usize = 0x20;
    const WRITE: usize = 0x24;
    const SEEK: usize = 0x28;
    const CLOSE: usize = 0x2c;
    const UNBUFFERED_READ: u16 = 0x0006;
    const UNBUFFERED_WRITE: u16 = 0x000a;
    let base = NWA_SHIM_DATA as *mut u8;
    for (index, flags) in [UNBUFFERED_READ, UNBUFFERED_WRITE, UNBUFFERED_WRITE]
        .into_iter()
        .enumerate()
    {
        let file = unsafe { base.add(index * FILE_SIZE) };
        unsafe {
            (file.add(FLAGS) as *mut u16).write_volatile(flags);
            (file.add(FILE_NUMBER) as *mut u16).write_volatile(index as u16);
            (file.add(READ) as *mut u32)
                .write_volatile(nwa_stdio_read as *const () as usize as u32);
            (file.add(WRITE) as *mut u32)
                .write_volatile(nwa_stdio_write as *const () as usize as u32);
            (file.add(SEEK) as *mut u32)
                .write_volatile(nwa_stdio_seek as *const () as usize as u32);
            (file.add(CLOSE) as *mut u32)
                .write_volatile(nwa_stdio_close as *const () as usize as u32);
        }
    }
}

fn svc_call(number: u32, args: [u32; 4]) -> u64 {
    let (status, low, high): (i32, u32, u32);
    unsafe {
        core::arch::asm!("svc 0", in("r12") number,
            inlateout("r0") args[0] => status, inlateout("r1") args[1] => low,
            inlateout("r2") args[2] => high, in("r3") args[3]);
    }
    if status == 0 {
        u64::from(low) | (u64::from(high) << 32)
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn eadk_display_push_rect(rect: EadkRect, pixels: *const u16) {
    let length = usize::from(rect.width).saturating_mul(usize::from(rect.height));
    let _ = svc_call(
        0x20,
        [
            u32::from(rect.x) | (u32::from(rect.y) << 16),
            u32::from(rect.width) | (u32::from(rect.height) << 16),
            pixels as u32,
            length as u32,
        ],
    );
}

#[unsafe(no_mangle)]
pub extern "C" fn eadk_display_push_rect_uniform(rect: EadkRect, color: u16) {
    let _ = svc_call(
        0x21,
        [
            u32::from(rect.x) | (u32::from(rect.y) << 16),
            u32::from(rect.width) | (u32::from(rect.height) << 16),
            u32::from(color),
            0,
        ],
    );
}

#[unsafe(no_mangle)]
pub extern "C" fn eadk_display_pull_rect(rect: EadkRect, pixels: *mut u16) {
    let length = usize::from(rect.width).saturating_mul(usize::from(rect.height));
    let _ = svc_call(0x25, [
        u32::from(rect.x) | (u32::from(rect.y) << 16),
        u32::from(rect.width) | (u32::from(rect.height) << 16),
        pixels as u32,
        length as u32,
    ]);
}

#[unsafe(no_mangle)]
pub extern "C" fn eadk_display_wait_for_vblank() -> bool {
    let _ = svc_call(0x22, [0; 4]);
    true
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EadkPoint {
    pub(crate) x: u16,
    pub(crate) y: u16,
}

#[unsafe(no_mangle)]
pub extern "C" fn eadk_display_draw_string(
    text: *const u8,
    point: EadkPoint,
    large_font: bool,
    text_color: u16,
    background_color: u16,
) {
    let args = [
        text as u32,
        u32::from(point.x) | (u32::from(point.y) << 16),
        u32::from(large_font),
        u32::from(text_color) | (u32::from(background_color) << 16),
    ];
    let _ = svc_call(0x24, [args.as_ptr() as u32, args.len() as u32, 0, 0]);
}

#[unsafe(no_mangle)]
pub extern "C" fn eadk_keyboard_scan() -> u64 {
    svc_call(0x31, [0; 4])
}

// Keep edge-detection state in the NWA-owned runtime window. The shim runs
// unprivileged, so it cannot access a static stored in the kernel's .bss.
// This slot follows the three 0x68-byte newlib FILE objects and ends exactly
// where the external-data area starts.
const NWA_EVENT_KEYS: *mut u64 = (NWA_SHIM_DATA + 0x1f8) as *mut u64;

#[unsafe(no_mangle)]
pub extern "C" fn eadk_event_get(timeout: *mut i32) -> u16 {
    let timeout_us = unsafe { timeout.as_ref().copied().unwrap_or(0).max(0) as u32 };
    let keys = svc_call(0x31, [0, timeout_us, 0, 0]);
    let previous = unsafe { NWA_EVENT_KEYS.read_volatile() };
    unsafe {
        NWA_EVENT_KEYS.write_volatile(keys);
    }
    (0..64)
        .find(|bit| keys & (1u64 << bit) != 0 && previous & (1u64 << bit) == 0)
        .unwrap_or(0) as u16
}

#[unsafe(no_mangle)]
pub extern "C" fn eadk_timing_usleep(microseconds: u32) {
    let _ = svc_call(0x41, [microseconds, 0, 0, 0]);
}
#[unsafe(no_mangle)]
pub extern "C" fn eadk_timing_msleep(milliseconds: u32) {
    let _ = svc_call(0x41, [milliseconds.saturating_mul(1_000), 0, 0, 0]);
}
#[unsafe(no_mangle)]
pub extern "C" fn eadk_timing_millis() -> u64 {
    svc_call(0x40, [0; 4]) / 1_000
}

#[unsafe(no_mangle)]
pub extern "C" fn eadk_random() -> u32 {
    let mut value = svc_call(0x40, [0; 4]) as u32 ^ eadk_keyboard_scan() as u32;
    value ^= value << 13;
    value ^= value >> 17;
    value ^ (value << 5)
}

#[unsafe(no_mangle)]
pub extern "C" fn nwa_sbrk(increment: i32) -> *mut u8 {
    if increment < 0 {
        return core::ptr::null_mut();
    }
    svc_call(0x1e, [increment as u32, 0, 0, 0]) as u32 as *mut u8
}

fn glyph(character: u8) -> [u8; 5] {
    match character {
        b'0' => [0x3e, 0x51, 0x49, 0x45, 0x3e],
        b'1' => [0, 0x42, 0x7f, 0x40, 0],
        b'2' => [0x42, 0x61, 0x51, 0x49, 0x46],
        b'3' => [0x21, 0x41, 0x45, 0x4b, 0x31],
        b'4' => [0x18, 0x14, 0x12, 0x7f, 0x10],
        b'5' => [0x27, 0x45, 0x45, 0x45, 0x39],
        b'6' => [0x3c, 0x4a, 0x49, 0x49, 0x30],
        b'7' => [1, 0x71, 9, 5, 3],
        b'8' => [0x36, 0x49, 0x49, 0x49, 0x36],
        b'9' => [6, 0x49, 0x49, 0x29, 0x1e],
        b'A' | b'a' => [0x7e, 0x11, 0x11, 0x11, 0x7e],
        b'B' | b'b' => [0x7f, 0x49, 0x49, 0x49, 0x36],
        b'C' | b'c' => [0x3e, 0x41, 0x41, 0x41, 0x22],
        b'D' | b'd' => [0x7f, 0x41, 0x41, 0x22, 0x1c],
        b'E' | b'e' => [0x7f, 0x49, 0x49, 0x49, 0x41],
        b'F' | b'f' => [0x7f, 9, 9, 9, 1],
        b'G' | b'g' => [0x3e, 0x41, 0x49, 0x49, 0x7a],
        b'H' | b'h' => [0x7f, 8, 8, 8, 0x7f],
        b'I' | b'i' => [0, 0x41, 0x7f, 0x41, 0],
        b'J' | b'j' => [0x20, 0x40, 0x41, 0x3f, 1],
        b'K' | b'k' => [0x7f, 8, 0x14, 0x22, 0x41],
        b'L' | b'l' => [0x7f, 0x40, 0x40, 0x40, 0x40],
        b'M' | b'm' => [0x7f, 2, 0xc, 2, 0x7f],
        b'N' | b'n' => [0x7f, 4, 8, 0x10, 0x7f],
        b'O' | b'o' => [0x3e, 0x41, 0x41, 0x41, 0x3e],
        b'P' | b'p' => [0x7f, 9, 9, 9, 6],
        b'Q' | b'q' => [0x3e, 0x41, 0x51, 0x21, 0x5e],
        b'R' | b'r' => [0x7f, 9, 0x19, 0x29, 0x46],
        b'S' | b's' => [0x46, 0x49, 0x49, 0x49, 0x31],
        b'T' | b't' => [1, 1, 0x7f, 1, 1],
        b'U' | b'u' => [0x3f, 0x40, 0x40, 0x40, 0x3f],
        b'V' | b'v' => [0x1f, 0x20, 0x40, 0x20, 0x1f],
        b'W' | b'w' => [0x3f, 0x40, 0x38, 0x40, 0x3f],
        b'X' | b'x' => [0x63, 0x14, 8, 0x14, 0x63],
        b'Y' | b'y' => [7, 8, 0x70, 8, 7],
        b'Z' | b'z' => [0x61, 0x51, 0x49, 0x45, 0x43],
        b'-' => [8, 8, 8, 8, 8],
        b'.' => [0, 0x60, 0x60, 0, 0],
        _ => [0; 5],
    }
}

pub(crate) fn draw_string(owner: u32, data: &[u32]) -> Result<(), Error> {
    if data.len() != 4 || !crate::memory::owns(owner, data.as_ptr() as usize, data.len() * 4) {
        return Err(Error::EFAULT);
    }
    let text = data[0];
    if !crate::memory::owns(owner, text as usize, 1) {
        return Err(Error::EFAULT);
    }
    let mut length = 0usize;
    while length < 80 && crate::memory::owns(owner, text as usize + length, 1) {
        if unsafe { (text as *const u8).add(length).read_volatile() } == 0 {
            break;
        }
        length += 1;
    }
    let x = (data[1] & 0xffff) as u16;
    let y = (data[1] >> 16) as u16;
    let scale = if data[2] != 0 { 2 } else { 1 };
    let width = (length * 6 * scale).min(320usize.saturating_sub(x as usize)) as u16;
    let height = (7 * scale).min(240usize.saturating_sub(y as usize)) as u16;
    if width == 0 || height == 0 {
        return Ok(());
    }
    let mut pixels = [0u16; 4480];
    for row in 0..height as usize {
        for column in 0..width as usize {
            let char_index = column / (6 * scale);
            let glyph_column = (column % (6 * scale)) / scale;
            let glyph_row = row / scale;
            let byte = unsafe { (text as *const u8).add(char_index).read_volatile() };
            let bits = glyph(byte);
            let foreground = glyph_column < 5 && bits[glyph_column] & (1 << glyph_row) != 0;
            pixels[row * width as usize + column] = if foreground {
                data[3] as u16
            } else {
                (data[3] >> 16) as u16
            };
        }
    }
    n0120_hardware::push_rect(
        x,
        y,
        width,
        height,
        pixels[..width as usize * height as usize].iter().copied(),
    );
    Ok(())
}
