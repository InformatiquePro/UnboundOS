use unbound_theme::Context;

pub fn run(context: &mut Context) {
    let center_x = context.focus_rect.x + context.focus_rect.width / 2;
    let center_y = context.focus_rect.y + context.focus_rect.height / 2;
    context.state[0] = context.now_ms;
    context.state[1] = u32::from(center_x as u16) | u32::from(center_y as u16) << 16;
    context.state[2] = context.random();
    context.request_frame(16);
}
