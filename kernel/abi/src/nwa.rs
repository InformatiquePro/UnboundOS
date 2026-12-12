//! Stable data exchanged between the NWA manager and the kernel.

/// A fixed-size record is used so the manager can list apps without exposing
/// pointers into an untrusted ELF file.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NwaInfo {
    pub address: u32,
    pub size: u32,
    pub ram_size: u32,
    pub api_level: u32,
    pub name: [u8; 32],
}

/// CPU/MPU state captured when an NWA is terminated by a memory-management
/// fault.  This is deliberately a fixed-size, pointer-free record so it can
/// cross the syscall boundary safely.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NwaFault {
    pub pc: u32,
    pub lr: u32,
    pub cfsr: u32,
    pub mmfar: u32,
    pub hfsr: u32,
    pub bfar: u32,
    pub xpsr: u32,
}

impl NwaInfo {
    pub const EMPTY: Self = Self {
        address: 0,
        size: 0,
        ram_size: 0,
        api_level: 0,
        name: [0; 32],
    };

    pub fn name(&self) -> &str {
        let length = self
            .name
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(self.name.len());
        core::str::from_utf8(&self.name[..length]).unwrap_or("NWA")
    }
}
