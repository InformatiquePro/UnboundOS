use unbound_theme::Context;

pub fn run(context: &mut Context) {
    context.state[0] = u32::MAX;
    context.state[1] = context.random();
    context.request_frame(80);
}
