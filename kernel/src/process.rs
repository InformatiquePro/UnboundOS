// SPDX-License-Identifier: GPL-3.0-only
use core::cell::RefCell;
use cortex_m::{
    interrupt::Mutex,
    peripheral::{FPU, SCB},
};
use librecalc_abi::{
    APP_FLASH, AppHeader, Error, NwaFault, SCREEN_COPY, USER_APP_FLASH, app::APP_MAGIC,
};

use crate::memory::{self, PAGE_SIZE};

const STACK_SIZE: usize = 32 * 1024;
const MAX_PROCESSES: usize = 8;
const GLOBALS: usize = memory::APP_RAM[0].start;
const AREA: usize = SCREEN_COPY - GLOBALS + 320 * 240 * 2;

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Running,
    Paused,
}

#[derive(Clone, Copy)]
pub struct Process {
    pub app: &'static AppHeader,
    pub state: State,
    pub stack_ptr: usize,
    pub parent: Option<u32>,
    pub globals: usize,
    pub nwa_address: u32,
    pub nwa_ram_size: u32,
    pub nwa_heap: u32,
}

type Processes = [Option<Process>; MAX_PROCESSES];

static PROCESSES: Mutex<RefCell<Processes>> = Mutex::new(RefCell::new([None; MAX_PROCESSES]));
static LAST_NWA_FAULT: Mutex<RefCell<Option<NwaFault>>> = Mutex::new(RefCell::new(None));

pub fn take_nwa_fault(output: &mut NwaFault) -> u32 {
    cortex_m::interrupt::free(|cs| {
        let Some(fault) = LAST_NWA_FAULT.borrow(cs).borrow_mut().take() else {
            return 0;
        };
        *output = fault;
        1
    })
}

pub fn clear_nwa_fault() {
    cortex_m::interrupt::free(|cs| {
        LAST_NWA_FAULT.borrow(cs).borrow_mut().take();
    });
}

pub fn current() -> Option<(u32, Process)> {
    cortex_m::interrupt::free(|cs| {
        let processes = PROCESSES.borrow(cs).borrow();
        let mut entries = (1..).zip(processes.iter());
        entries.find_map(|(id, entry)| Some((id, entry.filter(|p| p.state == State::Running)?)))
    })
}

pub fn nwa_current() -> Option<u32> {
    current().and_then(|(_, process)| (process.nwa_address != 0).then_some(process.nwa_address))
}

pub fn nwa_runtime_base() -> Option<u32> {
    nwa_current().map(|_| crate::nwa::runtime_base())
}

pub fn nwa_runtime_size() -> Option<u32> {
    current().and_then(|(_, process)| (process.nwa_address != 0).then_some(process.nwa_ram_size))
}

pub fn nwa_is_running(address: u32) -> bool {
    cortex_m::interrupt::free(|cs| {
        PROCESSES.borrow(cs).borrow().iter().flatten().any(|process| {
            process.nwa_address == address && process.state == State::Running
        })
    })
}

pub fn nwa_heap_alloc(owner: u32, increment: i32) -> Result<u32, Error> {
    cortex_m::interrupt::free(|cs| {
        let mut processes = PROCESSES.borrow(cs).borrow_mut();
        let process = processes[owner as usize - 1].as_mut().ok_or(Error::ESRCH)?;
        if process.nwa_address == 0 || increment < 0 {
            return Err(Error::EINVAL);
        }
        let next = process.nwa_heap.checked_add(increment as u32).ok_or(Error::ENOMEM)?;
        let end = crate::nwa::heap_end();
        if next > end {
            return Err(Error::ENOMEM);
        }
        let previous = process.nwa_heap;
        process.nwa_heap = next;
        Ok(previous)
    })
}

unsafe extern "C" {
    #[link_name = "__app_header"]
    static BOOT: AppHeader;
    static __apps_end: u8;
}

pub fn allowed(app: &AppHeader) -> bool {
    crate::settings::get(librecalc_abi::setting::EXAM_MODE) != 1
        || app.flags & librecalc_abi::app::EXAM != 0 && app.address() < &raw const __apps_end as u32
}

pub fn init() {
    unsafe {
        (*SCB::PTR).shcsr.modify(|value| value | 0b111 << 16);
        (*SCB::PTR).shpr[7].write(0xF0);
        (*FPU::PTR).fpccr.modify(|value| value & !(1 << 30));
    }
}
pub fn app_at(address: u32) -> Option<&'static AppHeader> {
    let fits = APP_FLASH.contains(&address)
        && address.is_multiple_of(4096)
        && APP_FLASH.end - address >= core::mem::size_of::<AppHeader>() as u32;
    let app = fits.then(|| unsafe { &*(address as *const AppHeader) })?;
    let header_size = core::mem::size_of::<AppHeader>() as u32;
    let valid = app.magic == APP_MAGIC
        && app.magic_end == APP_MAGIC
        && app.schema == 2
        && app.size >= header_size
        && app.entry >= header_size
        && app.entry < app.size
        && app.name >= header_size
        && app.name.checked_add(1).is_some_and(|end| end <= app.size)
        && app.icon >= header_size
        && app.icon.checked_add(4).is_some_and(|end| end <= app.size)
        && app.icon_size == 0
        && app.ram_size as usize <= PAGE_SIZE;
    (valid && app.size <= APP_FLASH.end - address).then_some(app)
}

pub fn apps(headers: &mut [u32]) -> u32 {
    let (mut count, mut next) = (0, app_at(APP_FLASH.start));
    while let Some(app) = next.filter(|app| app.address() < USER_APP_FLASH) {
        if allowed(app) {
            if let Some(header) = headers.get_mut(count) {
                *header = app.address();
            }
            count += 1;
        }
        next = app_at((app.address() + app.size).next_multiple_of(4096));
    }

    // User-installed apps live in a separate recovery slot. Do not depend on
    // the built-in app chain reaching it: a damaged built-in app must only
    // disappear from the list, never prevent home from starting.
    if let Some(app) = app_at(USER_APP_FLASH)
        && allowed(app)
    {
        if let Some(header) = headers.get_mut(count) {
            *header = app.address();
        }
        count += 1;
    }
    count as u32
}

/// Remove the one app that can be installed through the user USB protocol.
///
/// The address is deliberately not supplied by the app. Keeping the target
/// here makes it impossible for an app to turn this into a general-purpose
/// external-flash erase operation.
pub fn delete_user_app() -> Result<(), Error> {
    if app_at(USER_APP_FLASH).is_none() {
        return Err(Error::ENOENT);
    }
    let running = cortex_m::interrupt::free(|cs| {
        PROCESSES.borrow(cs).borrow().iter().flatten().any(|process| {
            process.app.address() == USER_APP_FLASH
        })
    });
    if running {
        return Err(Error::EBUSY);
    }
    crate::flash_update::erase_sector(USER_APP_FLASH).map_err(|_| Error::EIO)
}

pub fn launch(owner: u32, app: &'static AppHeader) -> Result<usize, Error> {
    cortex_m::interrupt::free(|cs| {
        let processes = &mut *PROCESSES.borrow(cs).borrow_mut();
        let paused = processes.iter().position(|entry| {
            entry.is_some_and(|p| p.state == State::Paused && core::ptr::eq(p.app, app))
        });
        let globals = memory::alloc(owner, PAGE_SIZE, true)?;
        unsafe {
            core::ptr::copy_nonoverlapping(GLOBALS as *const u8, globals as *mut u8, PAGE_SIZE)
        };
        memory::free(owner, GLOBALS)?;
        let stack_ptr = cortex_m::register::psp::read() as usize;
        let me = processes[owner as usize - 1].as_mut().unwrap();
        *me = Process {
            state: State::Paused,
            stack_ptr,
            globals,
            ..*me
        };

        let (id, next) = match paused {
            Some(slot) => (slot as u32 + 1, Ok(())),
            None => match create(processes, app, Some(owner), None) {
                Ok(stack_ptr) => return Ok(stack_ptr),
                Err(error) => (owner, Err(error)),
            },
        };
        let process = processes[id as usize - 1].as_mut().unwrap();
        if id != owner {
            process.parent = Some(owner);
        }
        take_area(id).expect("no room to restore");
        let globals = process.globals as *const u8;
        unsafe { core::ptr::copy_nonoverlapping(globals, GLOBALS as *mut u8, PAGE_SIZE) };
        let _ = memory::free(id, process.globals);
        (process.state, process.globals) = (State::Running, 0);
        memory::map_pages(id);
        let registers = frame(process.stack_ptr);
        unsafe {
            registers.write(0);
            registers.add(1).write(0);
            registers.add(2).write(0);
        }
        next.map(|_| process.stack_ptr)
    })
}

pub fn launch_nwa(owner: u32, address: u32, ram_size: u32) -> Result<usize, Error> {
    let app = find_nwa_manager().ok_or(Error::ENOENT)?;
    if ram_size as usize > crate::nwa::runtime_capacity() as usize {
        return Err(Error::ENOMEM);
    }
    cortex_m::interrupt::free(|cs| {
        let processes = &mut *PROCESSES.borrow(cs).borrow_mut();
        // Pause the manager exactly like a normal app launch. Keeping two
        // processes marked Running would make the scheduler continue drawing
        // the manager while its child was already using the NWA RAM window.
        let globals = memory::alloc(owner, PAGE_SIZE, true)?;
        unsafe {
            core::ptr::copy_nonoverlapping(GLOBALS as *const u8, globals as *mut u8, PAGE_SIZE)
        };
        memory::free(owner, GLOBALS)?;
        let manager = processes[owner as usize - 1].as_mut().ok_or(Error::ESRCH)?;
        *manager = Process {
            state: State::Paused,
            stack_ptr: cortex_m::register::psp::read() as usize,
            globals,
            ..*manager
        };

        let stack_ptr = match create(processes, app, Some(owner), Some((address, ram_size))) {
            Ok(stack_ptr) => stack_ptr,
            Err(error) => {
                let manager = processes[owner as usize - 1].as_mut().ok_or(Error::ESRCH)?;
                take_area(owner)?;
                let saved = manager.globals as *const u8;
                unsafe { core::ptr::copy_nonoverlapping(saved, GLOBALS as *mut u8, PAGE_SIZE) };
                let _ = memory::free(owner, manager.globals);
                (manager.state, manager.globals) = (State::Running, 0);
                memory::map_pages(owner);
                return Err(error);
            }
        };
        let id = processes
            .iter()
            .position(|process| process.is_some_and(|process| process.stack_ptr == stack_ptr))
            .map(|slot| slot as u32 + 1)
            .ok_or(Error::EFAULT)?;
        // The NWA ABI exposes `_heap_end` at the end of the complete runtime
        // window and `nwa_sbrk` deliberately permits allocations anywhere
        // after the initial data/bss image. Reserve and map the whole window,
        // not only the ELF's initial `ram_size`; otherwise a malloc/sbrk call
        // reaches an MPU-unmapped page and the child is reported as EFAULT.
        let initial_bytes = (ram_size as usize).next_multiple_of(crate::memory::PAGE_SIZE);
        let runtime_bytes = crate::nwa::runtime_capacity() as usize;
        if let Err(error) = crate::memory::alloc_at(
            id,
            crate::nwa::runtime_base() as usize,
            runtime_bytes,
            true,
        ) {
            processes[id as usize - 1] = None;
            crate::memory::free_by_owner(id);
            let manager = processes[owner as usize - 1].as_mut().ok_or(Error::ESRCH)?;
            take_area(owner)?;
            let saved = manager.globals as *const u8;
            unsafe { core::ptr::copy_nonoverlapping(saved, GLOBALS as *mut u8, PAGE_SIZE) };
            let _ = memory::free(owner, manager.globals);
            (manager.state, manager.globals) = (State::Running, 0);
            memory::map_pages(owner);
            return Err(error);
        }
        let process = processes[id as usize - 1].as_mut().ok_or(Error::EFAULT)?;
        process.nwa_heap = crate::nwa::runtime_base() + initial_bytes as u32;
        crate::memory::map_pages(id);
        Ok(stack_ptr)
    })
}

fn find_nwa_manager() -> Option<&'static AppHeader> {
    let mut next = app_at(APP_FLASH.start);
    while let Some(app) = next.filter(|app| app.address() < USER_APP_FLASH) {
        if app.name().eq_ignore_ascii_case("NWA") {
            return Some(app);
        }
        next = app_at((app.address() + app.size).next_multiple_of(4096));
    }
    None
}

pub fn exit(owner: u32, result: Result<u32, Error>) -> usize {
    cortex_m::interrupt::free(|cs| {
        let processes = &mut *PROCESSES.borrow(cs).borrow_mut();
        let mut parent = None;
        if let Some(slot) = owner.checked_sub(1) {
            if let Some(process) = processes[slot as usize].take() {
                parent = process.parent;
                if process.nwa_address != 0 {
                    // The NWA code has stopped, but its fixed runtime window
                    // still contains its data, bss, heap and shim state.
                    // Clear that window before releasing its ownership. Do
                    // not clear the process stack: the SVC return path still
                    // needs it until the parent context has been selected.
                    unsafe {
                        core::ptr::write_bytes(
                            crate::nwa::runtime_base() as *mut u8,
                            0,
                            crate::nwa::runtime_capacity() as usize,
                        );
                    }
                    cortex_m::asm::dsb();
                }
            }
            memory::free_by_owner(owner);
        }
        let Some(id) = parent else {
            return create(processes, unsafe { &BOOT }, None, None).expect("app RAM unavailable");
        };

        // Restore the parent: its globals come back, and its launch call returns `result`.
        let process = processes[id as usize - 1].as_mut().unwrap();
        take_area(id).expect("no room to restore");
        let globals = process.globals as *const u8;
        unsafe { core::ptr::copy_nonoverlapping(globals, GLOBALS as *mut u8, PAGE_SIZE) };
        let _ = memory::free(id, process.globals);
        (process.state, process.globals) = (State::Running, 0);
        memory::map_pages(id);
        let (status, value) = match result {
            Ok(code) => (0, code),
            Err(error) => (error.code() as u32, 0),
        };
        let registers = frame(process.stack_ptr);
        unsafe {
            registers.write(status);
            registers.add(1).write(value);
            registers.add(2).write(0);
        }
        process.stack_ptr
    })
}

pub fn pause(owner: u32) -> Result<usize, Error> {
    cortex_m::interrupt::free(|cs| {
        let processes = &mut *PROCESSES.borrow(cs).borrow_mut();
        let Some(id) = processes[owner as usize - 1].and_then(|p| p.parent) else {
            return Err(Error::ENOENT);
        };

        // Save `owner`: its registers are on its stack (PSP, see svc.rs), its globals go to a
        // page of their own, and the area goes free.
        let globals = memory::alloc(owner, PAGE_SIZE, true)?;
        unsafe {
            core::ptr::copy_nonoverlapping(GLOBALS as *const u8, globals as *mut u8, PAGE_SIZE)
        };
        memory::free(owner, GLOBALS)?;
        let stack_ptr = cortex_m::register::psp::read() as usize;
        let me = processes[owner as usize - 1].as_mut().unwrap();
        *me = Process {
            state: State::Paused,
            stack_ptr,
            globals,
            ..*me
        };

        // Restore the parent: its globals come back, and its launch call returns 0.
        let process = processes[id as usize - 1].as_mut().unwrap();
        take_area(id).expect("no room to restore");
        let globals = process.globals as *const u8;
        unsafe { core::ptr::copy_nonoverlapping(globals, GLOBALS as *mut u8, PAGE_SIZE) };
        let _ = memory::free(id, process.globals);
        (process.state, process.globals) = (State::Running, 0);
        memory::map_pages(id);
        let registers = frame(process.stack_ptr);
        unsafe {
            registers.write(0);
            registers.add(1).write(0);
            registers.add(2).write(0);
        }
        Ok(process.stack_ptr)
    })
}

fn create(
    processes: &mut Processes,
    app: &'static AppHeader,
    parent: Option<u32>,
    nwa: Option<(u32, u32)>,
) -> Result<usize, Error> {
    let slot = processes
        .iter()
        .position(Option::is_none)
        .ok_or(Error::EBUSY)?;
    let id = slot as u32 + 1;
    if app.ram_size as usize > PAGE_SIZE {
        return Err(Error::ENOMEM);
    }
    // The NWA child reuses the NWA manager's entry point only as a tiny
    // trampoline. It does not render the manager UI, so reserving the full
    // screen-sized app area would waste almost 40 KiB while the NWA already
    // owns its separate runtime window.
    let area_size = if nwa.is_some() { PAGE_SIZE } else { AREA };
    let area = memory::alloc(id, area_size, true)?;
    assert_eq!(area, GLOBALS, "globals page was not free");
    let stack = memory::alloc(id, STACK_SIZE, false).inspect_err(|_| memory::free_by_owner(id))?;
    let stack_ptr = stack + STACK_SIZE - 32 - 36;
    let registers = stack_ptr as *mut u32;
    unsafe {
        registers.add(8).write(0xFFFF_FFFD); // EXC_RETURN: thread mode, its own stack
        registers.add(9 + 6).write((app.address() + app.entry) & !1); // PC
        registers.add(9 + 7).write(1 << 24); // xPSR: Thumb
    }
    let (state, globals) = (State::Running, 0);
    processes[slot] = Some(Process {
        app,
        state,
        stack_ptr,
        parent,
        globals,
        nwa_address: nwa.map_or(0, |(address, _)| address),
        nwa_ram_size: nwa.map_or(0, |(_, size)| size),
        nwa_heap: 0,
    });
    memory::map_pages(id);
    Ok(stack_ptr)
}

fn take_area(id: u32) -> Result<(), Error> {
    let area = memory::alloc(id, AREA, true)?;
    assert_eq!(area, GLOBALS, "globals page was not free");
    Ok(())
}

pub fn frame(stack_ptr: usize) -> *mut u32 {
    let registers = stack_ptr as *mut u32;
    let fp = unsafe { registers.add(8).read() } & 0x10 == 0;
    unsafe { registers.add(if fp { 25 } else { 9 }) }
}

#[unsafe(naked)]
#[unsafe(export_name = "MemoryManagement")]
unsafe extern "C" fn fault_entry() {
    core::arch::naked_asm!(
        "and r0, lr, #0xC",
        "cmp r0, #0xC",
        "bne {kernel}",
        "mrs r0, PSP",
        "bl {fault}",
        // Continue the app that gets the screen, like svc.rs after a switch.
        "ldmia r0!, {{r4-r11, lr}}",
        "tst lr, #0x10",
        "it eq",
        "vldmiaeq r0!, {{s16-s31}}",
        "msr PSP, r0",
        "bx lr",
        ".global BusFault",
        ".thumb_set BusFault, MemoryManagement",
        ".global UsageFault",
        ".thumb_set UsageFault, MemoryManagement",
        kernel = sym HardFault,
        fault = sym fault,
    );
}

unsafe extern "C" {
    fn HardFault();
}

extern "C" fn fault(frame: *const u32) -> usize {
    let scb = unsafe { &*SCB::PTR };
    let cfsr = scb.cfsr.read();
    let mmfar = scb.mmfar.read();
    let hfsr = scb.hfsr.read();
    let bfar = scb.bfar.read();
    let pc = unsafe { frame.add(6).read_volatile() };
    let lr = unsafe { frame.add(5).read_volatile() };
    let xpsr = unsafe { frame.add(7).read_volatile() };
    cortex_m::interrupt::free(|cs| {
        *LAST_NWA_FAULT.borrow(cs).borrow_mut() = Some(NwaFault {
            pc,
            lr,
            cfsr,
            mmfar,
            hfsr,
            bfar,
            xpsr,
        });
    });
    unsafe { scb.cfsr.write(cfsr) };
    let (id, _) = current().expect("app fault without a process");
    exit(id, Err(Error::EFAULT))
}
