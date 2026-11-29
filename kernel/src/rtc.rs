// SPDX-License-Identifier: GPL-3.0-only

// Registres PWR, RCC et RTC du STM32H725
const PWR_CR1: *mut u32 = 0x5802_4800 as *mut u32;
const RCC_CSR: *mut u32 = 0x5802_4474 as *mut u32;
const RCC_BDCR: *mut u32 = 0x5802_4470 as *mut u32;

const RTC_TR: *mut u32 = 0x5800_4000 as *mut u32;
const RTC_DR: *mut u32 = 0x5800_4004 as *mut u32;
const RTC_ISR: *mut u32 = 0x5800_400C as *mut u32;
const RTC_PRER: *mut u32 = 0x5800_4010 as *mut u32;
const RTC_WPR: *mut u32 = 0x5800_4024 as *mut u32;

fn to_bcd(val: u32) -> u32 {
    ((val / 10) << 4) | (val % 10)
}

fn from_bcd(bcd: u32) -> u32 {
    ((bcd >> 4) & 0x0F) * 10 + (bcd & 0x0F)
}

pub fn init() {
    unsafe {
        // 1. Déverrouiller l'accès au domaine Backup (PWR_CR1.DBP = bit 8)
        let cr1 = PWR_CR1.read_volatile();
        PWR_CR1.write_volatile(cr1 | (1 << 8));

        // 2. Activer l'oscillateur interne LSI (32 kHz) : RCC_CSR.LSION = bit 0
        let csr = RCC_CSR.read_volatile();
        RCC_CSR.write_volatile(csr | 1);
        while (RCC_CSR.read_volatile() & (1 << 1)) == 0 {} // Attendre LSIRDY (bit 1)

        // 3. Sélectionner LSI comme source RTC (RTCSEL = 0b10 aux bits 8..9) et activer RTC (bit 15)
        let bdcr = RCC_BDCR.read_volatile();
        if (bdcr & (1 << 15)) == 0 {
            let clean = bdcr & !(0b11 << 8);
            RCC_BDCR.write_volatile(clean | (0b10 << 8) | (1 << 15));
        }

        // 4. Configurer les prédiviseurs pour 32 kHz -> 1 Hz (PREDIV_A = 127, PREDIV_S = 249)
        RTC_WPR.write_volatile(0xCA);
        RTC_WPR.write_volatile(0x53);

        RTC_ISR.write_volatile(RTC_ISR.read_volatile() | (1 << 7)); // INIT = 1
        while (RTC_ISR.read_volatile() & (1 << 6)) == 0 {} // Attendre INITF

        RTC_PRER.write_volatile((127 << 16) | 249);
        RTC_TR.write_volatile(0); // 00:00:00 au démarrage à froid
        RTC_DR.write_volatile(0x0026_2101);

        RTC_ISR.write_volatile(RTC_ISR.read_volatile() & !(1 << 7)); // INIT = 0
        RTC_WPR.write_volatile(0xFF);
    }
}

/// Renvoie l'heure encodée : (heures << 16) | (minutes << 8) | secondes
pub fn get_time() -> u32 {
    unsafe {
        let tr = RTC_TR.read_volatile();
        let _ = RTC_DR.read_volatile(); // Déverrouille les registres shadow
        let hours = from_bcd((tr >> 16) & 0x3F);
        let minutes = from_bcd((tr >> 8) & 0x7F);
        let seconds = from_bcd(tr & 0x7F);
        (hours << 16) | (minutes << 8) | seconds
    }
}

pub fn set_time(hours: u32, minutes: u32, seconds: u32) {
    let h = to_bcd(hours.min(23));
    let m = to_bcd(minutes.min(59));
    let s = to_bcd(seconds.min(59));
    let tr = (h << 16) | (m << 8) | s;

    unsafe {
        RTC_WPR.write_volatile(0xCA);
        RTC_WPR.write_volatile(0x53);

        RTC_ISR.write_volatile(RTC_ISR.read_volatile() | (1 << 7));
        while (RTC_ISR.read_volatile() & (1 << 6)) == 0 {}

        RTC_TR.write_volatile(tr);

        RTC_ISR.write_volatile(RTC_ISR.read_volatile() & !(1 << 7));
        RTC_WPR.write_volatile(0xFF);
    }
}
