use unbound_theme::Context;

pub fn run(context: &mut Context) {
    context.state[0] = context.now_ms;
    context.state[1] = context.random();
    context.request_frame(16);
}
