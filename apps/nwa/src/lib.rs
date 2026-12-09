// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::{format, string::String};
use graphite_ui::{Align, Font, Icon, color::*};
use librecalc_abi::{Error, Key, NwaFault, NwaInfo};

librecalc_abi::app!("NWA", main, graphite_ui::app_icon(Icon::Folder, SKY_500), EXAM);

type NwaMain = unsafe extern "C" fn();

fn run_nwa() -> Result<(), i32> {
    librecalc_abi::nwa_prepare().map_err(|error| error.code())?;
    let entry = librecalc_abi::nwa_entry().map_err(|error| error.code())?;
    if entry == 0 {
        return Err(Error::EFAULT.code());
    }
    // The EADK contract enters an NWA through its `main` symbol. The kernel
    // has already copied .data and cleared .bss before exposing this address.
    let entry: NwaMain = unsafe { core::mem::transmute(entry as usize) };
    unsafe { entry() };
    Ok(())
}

fn launch_error(code: i32) -> &'static str {
    match code {
        -3 => "Erreur NWA : memoire invalide",
        -5 => "Erreur NWA : application introuvable",
        -7 => "Erreur NWA : memoire insuffisante",
        -13 => "Erreur NWA : Flash invalide",
        -23 => "Erreur NWA : adresse trop grande",
        -24 => "Erreur NWA : ABI incompatible",
        _ => "Erreur NWA : lancement impossible",
    }
}

fn launch_failure(code: i32) -> [String; 3] {
    let mut fault = NwaFault::default();
    if code == Error::EFAULT.code()
        && librecalc_abi::nwa_last_fault(core::slice::from_mut(&mut fault)).unwrap_or(0) != 0
    {
        return [
            format!("NWA -3 PC={:08X}", fault.pc),
            format!("CFSR={:08X} HFSR={:08X}", fault.cfsr, fault.hfsr),
            format!("MMFAR={:08X} BFAR={:08X} xPSR={:08X}", fault.mmfar, fault.bfar, fault.xpsr),
        ];
    }
    [String::from(launch_error(code)), String::new(), String::new()]
}

fn main() -> u32 {
    if librecalc_abi::nwa_current().unwrap_or(0) != 0 {
        if let Err(code) = run_nwa() {
            // `nwa_launch` returns this value to the manager after the child
            // exits. Negative syscall codes are kept losslessly in u32.
            let _ = librecalc_abi::exit(code as u32);
        }
        let _ = librecalc_abi::exit(0);
    }

    let mut selected = 0usize;
    let mut launch_message: Option<[String; 3]> = None;
    graphite_ui::run(|ui| {
        if ui.take(Key::Back) {
            let _ = librecalc_abi::exit(0);
        }

        let mut installed = [NwaInfo::EMPTY; 32];
        let count = librecalc_abi::nwa_list(&mut installed).unwrap_or(0) as usize;
        if selected >= count {
            selected = count.saturating_sub(1);
        }
        let mut open_selected = false;
        let mut delete_selected = ui.take(Key::Backspace) && count != 0;

        ui.status_bar("NWA");
        ui.column().scroll().grow(1).padding(10, 5).gap(6).show(|ui| {
            ui.text("Applications NumWorks").font(Font::TitleStrong);
            ui.text("OK : ouvrir   Backspace : supprimer").font(Font::Small);
            if let Some(message) = launch_message.as_ref() {
                ui.text(&message[0]).font(Font::Small);
                if !message[1].is_empty() {
                    ui.text(&message[1]).font(Font::Small);
                }
                if !message[2].is_empty() {
                    ui.text(&message[2]).font(Font::Small);
                }
            }
            if count == 0 {
                ui.column().grow(1).align(Align::Center).show(|ui| {
                    ui.text("Aucune application NWA installee");
                });
            } else {
                for (index, item) in installed[..count].iter().enumerate() {
                    let name = item.name();
                    let subtitle = if index == selected { "Selectionnee" } else { "" };
                    let response = ui.list_row(Icon::Folder, name, subtitle);
                    // Let the UI framework own arrow-key navigation. The old
                    // code consumed Up/Down here, so the logical selection
                    // moved while the framework's blue focus ring stayed on
                    // the first row.
                    if response.focused {
                        selected = index;
                    }
                    if response.clicked {
                        open_selected = true;
                    }
                }
                if ui.button("Supprimer l'application selectionnee").clicked {
                    delete_selected = true;
                }
            }
        });
        if delete_selected && count != 0 {
            match librecalc_abi::nwa_delete(installed[selected].address) {
                Ok(()) => {
                    selected = selected.saturating_sub(1);
                    launch_message = Some([String::from("Application supprimée"), String::new(), String::new()]);
                }
                Err(_) => {
                    launch_message = Some([String::from("Suppression impossible"), String::new(), String::new()])
                }
            }
        }
        if open_selected && count != 0 {
            launch_message = match librecalc_abi::nwa_launch(installed[selected].address) {
                Ok(code) if code == 0 => None,
                Ok(code) => Some(launch_failure(code as i32)),
                Err(error) => Some(launch_failure(error.code())),
            };
        }
    })
}
