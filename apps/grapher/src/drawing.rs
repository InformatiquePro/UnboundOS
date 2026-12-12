// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::String;
use graphite_ui::{Command, Font, Shape, text_size};
use librecalc_abi::Rect;
use librecalc_math::AngleMode;

pub(crate) fn fill(rect: Rect, color: u16, alpha: u8) -> Command {
    Command {
        rect,
        clip: Rect::default(),
        color,
        shape: Shape::Fill { radius: 0, alpha },
    }
}

pub(crate) fn text_command(x: i16, y: i16, text: &str, font: Font, color: u16) -> Command {
    let size = text_size(text, font);
    Command {
        rect: Rect {
            x,
            y,
            width: size.width,
            height: size.height,
        },
        clip: Rect::default(),
        color,
        shape: Shape::Text(String::from(text), font),
    }
}

pub(crate) fn angle_mode() -> AngleMode {
    match librecalc_abi::setting(librecalc_abi::setting::ANGLE_UNIT).unwrap_or(0) {
        1 => AngleMode::Deg,
        2 => AngleMode::Grad,
        _ => AngleMode::Rad,
    }
}
