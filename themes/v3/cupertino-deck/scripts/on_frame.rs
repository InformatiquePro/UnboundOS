use unbound_theme::{Context, color};

fn mixed(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value.wrapping_mul(0x846c_a68b) ^ (value >> 16)
}

pub fn run(context: &mut Context) {
    let phase = context.now_ms / 140;
    for index in 0..8u32 {
        let value = mixed(context.state[1] ^ phase / 12 ^ index.wrapping_mul(0x9e37_79b9));
        let x = (value % 316 + 2) as i16;
        let y = ((value >> 11) % 158 + 4) as i16;
        let alpha = 18 + ((phase + index) % 5) as u8 * 8;
        context.pixel(x, y, context.colors[color::ACCENT], alpha);
    }

    let started = context.state[0];
    let age = context.now_ms.wrapping_sub(started);
    if started != u32::MAX && age < 360 {
        let rect = context.focus_rect;
        let radius = (age / 24) as i16;
        let alpha = 210u32.saturating_sub(age / 2) as u8;
        for index in 0..10u32 {
            let value = mixed(context.state[1] ^ index.wrapping_mul(0x85eb_ca6b));
            let dx = ((value & 7) as i16 - 3) * radius / 3;
            let dy = (((value >> 8) & 7) as i16 - 3) * radius / 3;
            context.pixel(
                rect.x + rect.width / 2 + dx,
                rect.y + rect.height / 2 + dy,
                context.colors[color::RING],
                alpha,
            );
        }
    }
    context.request_frame(if age < 360 { 16 } else { 80 });
}
