use unbound_theme::{Context, Rect, color, event};

const BLUE: u16 = 0x7d1e;
const GREEN: u16 = 0x9e6d;
const VIOLET: u16 = 0xac7c;

fn mix(value: u32) -> u32 {
    let mut value = value.wrapping_add(0x9e37_79b9);
    value = (value ^ (value >> 16)).wrapping_mul(0x21f0_aaad);
    value = (value ^ (value >> 15)).wrapping_mul(0x735a_2d97);
    value ^ (value >> 15)
}

fn ambient(context: &mut Context) {
    let phase = context.now_ms / 180;
    for index in 0..6u32 {
        let value = mix(phase / 9 + index.wrapping_mul(0x45d9_f3b));
        let x = (value % 316 + 2) as i16;
        let y = ((value >> 12) % 224 + 8) as i16;
        let twinkle = ((phase + index * 3) % 12) as u8;
        let alpha = if twinkle < 6 {
            22 + twinkle * 7
        } else {
            64 - (twinkle - 6) * 7
        };
        context.pixel(x, y, context.colors[color::SECONDARY], alpha);
    }
}

fn focus_comet(context: &mut Context) {
    if context.events & event::FOCUS_CHANGED != 0 {
        context.state[4] = context.now_ms;
    }
    let age = context.now_ms.saturating_sub(context.state[4]);
    let pulse = ((context.now_ms / 35) % 18) as i16;
    let rect = context.focus_rect;
    let x = rect.x + (pulse * rect.width.max(1) / 18);
    context.pixel(x, rect.y - 2, context.colors[color::RING], 150);
    context.pixel(x - 2, rect.y - 2, context.colors[color::ACCENT], 80);
    if age < 260 {
        let distance = (age / 26) as i16;
        context.outline(
            Rect {
                x: rect.x - distance / 2,
                y: rect.y - distance / 2,
                width: rect.width + distance,
                height: rect.height + distance,
            },
            context.colors[color::RING],
            (150u32.saturating_sub(age / 2)) as u8,
            4,
        );
    }
}

fn click_burst(context: &mut Context) {
    let started = context.state[0];
    let age = context.now_ms.wrapping_sub(started);
    if started == u32::MAX || age >= 560 {
        return;
    }
    let center = context.state[1];
    let center_x = center as u16 as i16;
    let center_y = (center >> 16) as u16 as i16;
    let progress = age as i32 * 34 / 560;
    let alpha = 230u32.saturating_sub(age * 220 / 560) as u8;
    let colors = [BLUE, VIOLET, GREEN];
    for index in 0..14u32 {
        let value = mix(context.state[2] ^ index.wrapping_mul(0x85eb_ca6b));
        let dx = ((value & 15) as i16 - 7).clamp(-6, 6);
        let dy = (((value >> 8) & 15) as i16 - 7).clamp(-6, 6);
        let x = center_x + dx * progress as i16 / 6;
        let y = center_y + dy * progress as i16 / 6 + (progress * progress / 90) as i16;
        context.pixel(x, y, colors[index as usize % colors.len()], alpha);
        if index % 4 == 0 {
            context.pixel(x + 1, y, colors[index as usize % colors.len()], alpha / 2);
        }
    }
}

pub fn run(context: &mut Context) {
    ambient(context);
    focus_comet(context);
    click_burst(context);
    context.request_frame(if context.now_ms.wrapping_sub(context.state[0]) < 560 {
        16
    } else {
        40
    });
}
