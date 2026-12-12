use unbound_theme::Context;

pub fn run(context: &mut Context) {
    context.random_seed ^= context.now_ms.wrapping_mul(0x9e37_79b9);
    context.state[0] = u32::MAX;
    context.state[2] = context.random();
    context.state[4] = context.now_ms;
    context.request_frame(33);
}
