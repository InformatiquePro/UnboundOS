// SPDX-License-Identifier: GPL-3.0-only
use crate::{Command, Font, Icon, Shape, character, color::*, draw, text_size};
use alloc::{string::String, vec::Vec};
use librecalc_shared::shared;
use librecalc_abi::{
    AppHeader, Error, Key, Lang, Rect, SCREEN_COPY, ThemeEffect, ThemePalette, ThemeScriptContext,
    ThemeScriptInfo, setting, theme_event, theme_primitive,
};

#[derive(Clone, Copy, Default)]
pub struct Theme {
    pub background: u16,
    pub surface: u16,
    pub track: u16,
    pub text: u16,
    pub secondary: u16,
    pub accent: u16,
    pub focus: u16,
    pub focus_alpha: u8,
    pub ring: u16,
    pub ring_alpha: u8,
    pub focus_text: u16,
}

pub const DARK: Theme = Theme {
    background: NEUTRAL_900,
    surface: NEUTRAL_800,
    track: NEUTRAL_700,
    text: NEUTRAL_100,
    secondary: NEUTRAL_400,
    accent: SKY_400,
    focus: SKY_400,
    focus_alpha: 38,
    ring: SKY_400,
    ring_alpha: 77,
    focus_text: SKY_100,
};

const LIGHT: Theme = Theme {
    background: WHITE,
    surface: NEUTRAL_100,
    track: NEUTRAL_200,
    text: NEUTRAL_900,
    secondary: NEUTRAL_600,
    accent: SKY_400,
    focus: SKY_500,
    focus_alpha: 26,
    ring: SKY_300,
    ring_alpha: 153,
    focus_text: SKY_800,
};

const SCREEN: Rect = Rect {
    x: 0,
    y: 0,
    width: 320,
    height: 240,
};

#[derive(Clone, Copy, Default)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

#[derive(Default)]
enum Kind {
    #[default]
    Column,
    Row,
    Grid(i16),
    Text(String, Font),
    Icon(Icon, i16),
    Image(&'static [u8], i16, i16),
    Spinner,
    Shape(Shape),
    Shapes(Vec<Command>),
}

#[derive(Default)]
struct Element {
    kind: Kind,
    gap: i16,
    padding: (i16, i16),
    align: Align,
    grow: i16,
    min: (i16, i16),
    scroll: bool,
    overlay: Option<Align>,
    position: Option<Rect>,
    background: Option<u16>,
    radius: u16,
    color: u16,
    focusable: Option<usize>,
    focused: bool,
    suppress_highlight: bool,
    end: usize,
    size: Rect,
}

#[derive(Default)]
pub struct Ui {
    pub theme: Theme,
    elements: Vec<Element>,
    commands: Vec<Command>,
    targets: Vec<Rect>,
    modal: Option<core::ops::Range<usize>>,
    layer: usize,
    behind: Option<usize>,
    appear: Motion,
    scrolls: Vec<Motion>,
    scroll: usize,
    motions: Vec<Motion>,
    motion: usize,
    highlight: Motion,
    focused: Option<(Rect, u16, Rect)>,
    clip: Rect,
    now: u64,
    animating: bool,
    repaint_at: u64,
    color: u16,
    pub focus: usize,
    pub(crate) focusables: usize,
    keys: u64,
    pub(crate) held: u64,
    exit: Option<u32>,
    entrance: Option<i16>,
    failed: Option<(u32, Error)>,
    leave_exam: bool,
    effect_focus: usize,
    effect_started: u64,
    effect_rect: Rect,
    script: ThemeScriptInfo,
    script_context: ThemeScriptContext,
    script_loaded: bool,
    script_previous_ms: u32,
}

pub struct Response {
    pub focused: bool,
    pub clicked: bool,
}

#[derive(Clone, Copy, Default)]
struct Motion {
    key: i32,
    to: Rect,
    gap: Rect,
    start: u64,
    duration: u64,
}

impl Motion {
    #[shared("graphite_ui_motion_shown", Motion)]
    fn shown(&self, now: u64) -> Rect {
        let left = 1.0 - ((now - self.start) as f32 / self.duration as f32).min(1.0);
        let left = left * left * left * left;
        zip(self.to, self.gap, |to, gap| {
            to + (f32::from(gap) * left) as i16
        })
    }

    #[shared("graphite_ui_motion_at", Motion)]
    fn at(
        &mut self,
        key: i32,
        to: Rect,
        now: u64,
        milliseconds: u64,
        animating: &mut bool,
    ) -> Rect {
        if key != self.key {
            let gap = zip(self.shown(now), to, |shown, to| shown - to);
            *self = Motion {
                key,
                gap,
                start: now,
                duration: milliseconds * 1000,
                ..*self
            };
        }
        self.to = to;
        *animating |= now < self.start + self.duration;
        self.shown(now)
    }

    #[shared("graphite_ui_motion_value", Motion)]
    fn value(&mut self, to: i16, now: u64, milliseconds: u64, animating: &mut bool) -> i16 {
        let rect = Rect {
            x: to,
            ..Rect::default()
        };
        self.at(to.into(), rect, now, milliseconds, animating).x
    }
}

#[cfg(feature = "shared-library")]
#[used]
#[unsafe(link_section = ".graphite_ui_keep")]
static KEEP_SHARED_UI: (
    fn(&Motion, u64) -> Rect,
    fn(&mut Motion, i32, Rect, u64, u64, &mut bool) -> Rect,
    fn(&mut Motion, i16, u64, u64, &mut bool) -> i16,
    fn(&Ui, usize) -> Vec<usize>,
    fn(&mut Ui, usize),
    fn(&mut Ui, usize, Rect),
) = (
    Motion::shown,
    Motion::at,
    Motion::value,
    Ui::children,
    Ui::measure,
    Ui::arrange,
);

fn zip(a: Rect, b: Rect, f: impl Fn(i16, i16) -> i16) -> Rect {
    Rect {
        x: f(a.x, b.x),
        y: f(a.y, b.y),
        width: f(a.width, b.width),
        height: f(a.height, b.height),
    }
}

pub fn run(mut app: impl FnMut(&mut Ui)) -> u32 {
    run_loop(&mut app)
}

#[shared("graphite_ui_run_loop")]
pub fn run_loop(app: &mut dyn FnMut(&mut Ui)) -> u32 {
    let mut ui = Ui {
        entrance: Some(320),
        ..Ui::default()
    };
    let mut previous = Vec::new();
    let frame = unsafe { core::slice::from_raw_parts_mut(SCREEN_COPY as *mut u16, 320 * 240) };
    let mut repeat = 0;
    loop {
        ui.theme = if librecalc_abi::setting(setting::THEME) == Ok(1) {
            LIGHT
        } else {
            DARK
        };
        let mut custom = [ThemePalette::default()];
        if librecalc_abi::theme_palette(&mut custom).is_ok() {
            let [
                background,
                surface,
                track,
                text,
                secondary,
                accent,
                focus,
                ring,
                focus_text,
            ] = custom[0].colors;
            ui.theme = Theme {
                background,
                surface,
                track,
                text,
                secondary,
                accent,
                focus,
                focus_alpha: 38,
                ring,
                ring_alpha: 77,
                focus_text,
            };
        }
        ui.now = librecalc_abi::uptime().unwrap_or(0);
        // Widgets take the keys they use, so remember whether this frame had any.
        let keys = ui.keys;
        (
            ui.color,
            ui.focusables,
            ui.scroll,
            ui.motion,
            ui.clip,
            ui.animating,
            ui.repaint_at,
        ) = (ui.theme.text, 0, 0, 0, SCREEN, false, u64::MAX);
        ui.commands.clear();
        // Ask each time a computer is plugged in during an exam; unplugging takes the question away.
        let exam = Key::Computer.is_pressed(ui.keys)
            && librecalc_abi::setting(setting::EXAM_MODE) == Ok(1);
        ui.leave_exam = Key::Computer.is_pressed(ui.held) && (ui.leave_exam || exam);
        let background = ui.theme.background;
        ui.column().background(background).show(|ui| {
            app(ui);
            let lang = Lang::current();
            let s = lang.pick(&crate::strings::STRINGS);
            if ui.leave_exam {
                let buttons = [s.no, s.yes];
                if let Some(picked) = ui.dialog(s.leave_exam, s.computer_connected, &buttons).0 {
                    ui.leave_exam = false;
                    if picked == 1 {
                        let _ = librecalc_abi::leave_exam();
                    }
                }
            }
            let Some((failed, error)) = ui.failed else {
                return;
            };
            let name = unsafe { &*(failed as *const AppHeader) }.name_in(lang);
            let (title, why) = match error {
                Error::EFAULT => (s.crashed, s.crashed_why),
                Error::EINTR => (s.force_closed, s.force_closed_why),
                _ => (s.not_opened, s.not_opened_why),
            };
            let title = title.replace("{app}", name);
            if ui.dialog(&title, why, &["OK"]).0.is_some() {
                ui.failed = None;
            }
        });
        if let Some(code) = ui.exit {
            return code;
        }
        let overlays: Vec<usize> = (0..ui.elements.len())
            .filter(|&index| ui.elements[index].overlay.is_some())
            .collect();
        ui.measure(0);
        overlays.iter().for_each(|&overlay| ui.measure(overlay));
        ui.targets.resize(ui.focusables, Rect::default());
        ui.arrange(0, SCREEN);

        let to = if overlays.is_empty() { 0 } else { 256 };
        let shown = i32::from(ui.appear.value(to, ui.now, 180, &mut ui.animating));
        for overlay in overlays {
            let shape = Shape::Fill {
                radius: 0,
                alpha: (shown * 100 / 256) as u8,
            };
            ui.commands.push(Command {
                rect: SCREEN,
                clip: SCREEN,
                color: BLACK,
                shape,
            });
            let Rect { width, height, .. } = ui.elements[overlay].size;
            let rise = |distance: i16| (i32::from(distance) * (256 - shown) / 256) as i16;
            let rect = match ui.elements[overlay].overlay {
                Some(Align::End) => Rect {
                    x: 0,
                    y: 240 - height + rise(height),
                    width: 320,
                    height: height + 16,
                },
                _ => Rect {
                    x: (320 - width) / 2,
                    y: (240 - height) / 2 + rise(12),
                    width,
                    height,
                },
            };
            ui.arrange(overlay, rect);
        }
        ui.elements.clear();
        let mut focus_rect = Rect::default();
        if let Some((rect, radius, clip)) = ui.focused.take() {
            let Theme {
                focus,
                focus_alpha,
                ring,
                ring_alpha,
                ..
            } = ui.theme;
            let rect = ui
                .highlight
                .at(ui.focus as i32, rect, ui.now, 150, &mut ui.animating);
            focus_rect = rect;
            let shape = Shape::Fill {
                radius,
                alpha: focus_alpha,
            };
            ui.commands.push(Command {
                rect,
                clip,
                color: focus,
                shape,
            });
            let shape = Shape::Outline {
                radius,
                alpha: ring_alpha,
            };
            ui.commands.push(Command {
                rect,
                clip,
                color: ring,
                shape,
            });
            let mut effect = [ThemeEffect::default()];
            if librecalc_abi::theme_effect(&mut effect).is_ok() && effect[0].kind == 1 {
                let moved = ui.effect_focus != ui.focus && effect[0].trigger & 1 != 0;
                let activated = effect[0].trigger & 2 != 0
                    && (Key::OK.is_pressed(keys) || Key::EXE.is_pressed(keys));
                if moved || activated {
                    ui.effect_focus = ui.focus;
                    ui.effect_started = ui.now;
                    ui.effect_rect = rect;
                }
                draw_theme_effect(&mut ui, effect[0], clip);
            }
        }
        draw_theme_script(&mut ui, keys, focus_rect);

        let (focus, range) = match (ui.modal.take(), ui.behind) {
            (Some(range), None) => {
                ui.behind = Some(ui.focus);
                (range.start, range)
            }
            (Some(range), Some(_)) => (ui.focus, range),
            (None, Some(behind)) => (
                core::mem::take(&mut ui.behind).unwrap_or(behind),
                0..ui.targets.len(),
            ),
            (None, None) => (ui.focus, 0..ui.targets.len()),
        };
        let targets = &ui.targets[range.clone()];
        let focus = range.start + navigate(focus.saturating_sub(range.start), targets, ui.keys);
        if Key::Home.is_pressed(ui.keys) && librecalc_abi::pid() != Ok(1) {
            let _ = librecalc_abi::exit(0);
        }
        if keys != 0 || focus != ui.focus {
            (ui.focus, ui.keys) = (focus, 0);
            continue;
        }
        match ui.entrance.take() {
            Some(from) => {
                slide(&ui.commands, from, frame);
                ui.held = librecalc_abi::wait_event(ui.held, 0).unwrap_or(ui.held);
            }
            None => render(&ui.commands, &previous, frame),
        }
        // Keep two command buffers and alternate them. Replacing `previous`
        // with `take()` discarded one buffer's capacity every frame; native
        // app allocators keep their kernel pages, so repeated screen changes
        // could eventually exhaust a small heap even after Vec deallocation.
        core::mem::swap(&mut previous, &mut ui.commands);

        ui.keys = next_keys(&mut ui.held, &mut repeat, ui.animating, ui.repaint_at);
    }
}

fn call_theme_hook(address: u32, context: &mut ThemeScriptContext) {
    if address == 0 {
        return;
    }
    let hook: unsafe extern "C" fn(*mut ThemeScriptContext) =
        unsafe { core::mem::transmute(address as usize) };
    unsafe { hook(context) };
}

fn draw_theme_script(ui: &mut Ui, keys: u64, focus_rect: Rect) {
    let mut found = [ThemeScriptInfo::default()];
    let current = if librecalc_abi::theme_script(&mut found).is_ok() {
        found[0]
    } else {
        ThemeScriptInfo::default()
    };
    if current.theme_address != ui.script.theme_address {
        ui.script = current;
        ui.script_context = ThemeScriptContext::default();
        ui.script_loaded = false;
        ui.script_previous_ms = (ui.now / 1_000) as u32;
    } else {
        ui.script = current;
    }
    if ui.script.theme_address == 0 {
        return;
    }

    let now_ms = (ui.now / 1_000) as u32;
    let previous_focus = ui.script_context.focus;
    let focus_changed = ui.script_loaded && previous_focus != ui.focus as u32;
    let clicked_ok = Key::OK.is_pressed(keys);
    let clicked_exe = Key::EXE.is_pressed(keys);
    let context = &mut ui.script_context;
    context.abi_version = librecalc_abi::THEME_SCRIPT_ABI;
    context.events = 0;
    context.now_ms = now_ms;
    context.delta_ms = now_ms.wrapping_sub(ui.script_previous_ms).min(1_000);
    context.frame = context.frame.wrapping_add(1);
    context.focus = ui.focus as u32;
    context.focus_rect = focus_rect;
    context.colors = [
        ui.theme.background,
        ui.theme.surface,
        ui.theme.track,
        ui.theme.text,
        ui.theme.secondary,
        ui.theme.accent,
        ui.theme.focus,
        ui.theme.ring,
        ui.theme.focus_text,
    ];
    context.repaint_after_ms = 0;
    context.command_count = 0;

    if !ui.script_loaded {
        context.events = theme_event::LOAD;
        call_theme_hook(ui.script.on_load, context);
        ui.script_loaded = true;
    }
    if clicked_ok || clicked_exe {
        context.events = theme_event::CLICK
            | if clicked_ok { theme_event::CLICK_OK } else { 0 }
            | if clicked_exe {
                theme_event::CLICK_EXE
            } else {
                0
            };
        call_theme_hook(ui.script.on_click, context);
    }
    context.events = theme_event::FRAME
        | if focus_changed {
            theme_event::FOCUS_CHANGED
        } else {
            0
        };
    call_theme_hook(ui.script.on_frame, context);

    let count = usize::from(context.command_count).min(context.commands.len());
    let repaint_after_ms = context.repaint_after_ms;
    for index in 0..count {
        let command = ui.script_context.commands[index];
        match command.kind {
            theme_primitive::PIXEL => push_script_rect(ui, command, false),
            theme_primitive::RECT => push_script_rect(ui, command, false),
            theme_primitive::OUTLINE => push_script_rect(ui, command, true),
            theme_primitive::LINE => push_script_line(ui, command),
            _ => {}
        }
    }
    let repaint = match (ui.script.on_frame != 0, repaint_after_ms) {
        (_, delay @ 1..) => Some(u64::from(delay)),
        (true, 0) => Some(33),
        (false, 0) => None,
    };
    if let Some(milliseconds) = repaint {
        ui.repaint_after(milliseconds);
    }
    ui.script_previous_ms = now_ms;
}

fn push_script_rect(ui: &mut Ui, command: librecalc_abi::ThemeDrawCommand, outline: bool) {
    if command.width <= 0 || command.height <= 0 {
        return;
    }
    let rect = Rect {
        x: command.x.clamp(-320, 639),
        y: command.y.clamp(-240, 479),
        width: command.width.min(640),
        height: command.height.min(480),
    };
    let radius = u16::from(command.radius).min(rect.width.min(rect.height).max(0) as u16 / 2);
    let shape = if outline {
        Shape::Outline {
            radius,
            alpha: command.alpha,
        }
    } else {
        Shape::Fill {
            radius,
            alpha: command.alpha,
        }
    };
    ui.commands.push(Command {
        rect,
        clip: SCREEN,
        color: command.color,
        shape,
    });
}

fn push_script_line(ui: &mut Ui, command: librecalc_abi::ThemeDrawCommand) {
    let dx = i32::from(command.x2) - i32::from(command.x);
    let dy = i32::from(command.y2) - i32::from(command.y);
    let steps = dx.abs().max(dy.abs()).min(320);
    for step in 0..=steps {
        let divisor = steps.max(1);
        let x = i32::from(command.x) + dx * step / divisor;
        let y = i32::from(command.y) + dy * step / divisor;
        if (-320..640).contains(&x) && (-240..480).contains(&y) {
            ui.commands.push(Command {
                rect: Rect {
                    x: x as i16,
                    y: y as i16,
                    width: 1,
                    height: 1,
                },
                clip: SCREEN,
                color: command.color,
                shape: Shape::Fill {
                    radius: 0,
                    alpha: command.alpha,
                },
            });
        }
    }
}

fn draw_theme_effect(ui: &mut Ui, effect: ThemeEffect, clip: Rect) {
    let duration = u64::from(effect.duration_ms) * 1_000;
    let age = ui.now.saturating_sub(ui.effect_started);
    if age >= duration || effect.count == 0 {
        return;
    }
    ui.animating = true;
    let progress = (age * 256 / duration) as i16;
    let alpha = (255u64.saturating_sub(age * 255 / duration)) as u8;
    let center_x = ui.effect_rect.x + ui.effect_rect.width / 2;
    let center_y = ui.effect_rect.y + ui.effect_rect.height / 2;
    const DIRECTIONS: [(i16, i16); 12] = [
        (-3, -2),
        (-1, -3),
        (1, -3),
        (3, -2),
        (3, 0),
        (3, 2),
        (1, 3),
        (-1, 3),
        (-3, 2),
        (-3, 0),
        (2, -1),
        (-2, 1),
    ];
    for &(dx, dy) in DIRECTIONS.iter().take(usize::from(effect.count)) {
        let distance = i16::from(effect.radius) * progress / 256;
        let rect = Rect {
            x: center_x + dx * distance / 3,
            y: center_y + dy * distance / 3,
            width: 2,
            height: 2,
        };
        ui.commands.push(Command {
            rect,
            clip,
            color: effect.color,
            shape: Shape::Fill { radius: 0, alpha },
        });
    }
}

pub fn next_keys(held: &mut u64, repeat: &mut u64, animating: bool, repaint_at: u64) -> u64 {
    const ARROWS: u64 = 0b1111;
    let deadline = librecalc_abi::uptime()
        .unwrap_or(0)
        .saturating_add(1_000_000)
        .min(repaint_at);
    loop {
        let now = librecalc_abi::uptime().unwrap_or(0);
        let timeout = match *held & ARROWS {
            _ if animating => 0,
            0 => deadline.saturating_sub(now) as u32,
            _ => deadline.min(*repeat).saturating_sub(now) as u32,
        };
        let keys = librecalc_abi::wait_event(*held, timeout).unwrap_or(*held);
        let after = librecalc_abi::uptime().unwrap_or(0);
        let mut pressed = keys & !*held;
        if pressed & ARROWS != 0 {
            *repeat = after + 400_000;
        } else if keys & ARROWS != 0 && after >= *repeat {
            (pressed, *repeat) = (keys & ARROWS, after + 80_000);
        }
        // A modifier turning off presses nothing, but the status bar still has to show it.
        let modifiers = keys >> Key::ShiftOn as u8 != *held >> Key::ShiftOn as u8;
        *held = keys;
        if pressed != 0 || modifiers || animating || after >= deadline {
            return pressed;
        }
    }
}

fn render(commands: &[Command], previous: &[Command], frame: &mut [u16]) {
    fn strip(commands: &[Command], top: i16) -> impl Iterator<Item = &Command> {
        commands.iter().filter(move |command| {
            command.rect.y < top + 30 && top < command.rect.y + command.rect.height
        })
    }
    let changed: Vec<i16> = (0..240)
        .step_by(30)
        .filter(|&top| !strip(commands, top).eq(strip(previous, top)))
        .collect();
    for &top in &changed {
        draw(
            commands,
            &mut frame[top as usize * 320..][..320 * 30],
            Rect {
                y: top,
                height: 30,
                ..SCREEN
            },
        );
    }
    if let (Some(&top), Some(&last)) = (changed.first(), changed.last()) {
        let rows = Rect {
            y: top,
            height: last + 30 - top,
            ..SCREEN
        };
        let _ = librecalc_abi::display_wait_for_vblank();
        let _ = librecalc_abi::display_push_rect(
            rows,
            &frame[top as usize * 320..(last as usize + 30) * 320],
        );
    }
}

fn slide(commands: &[Command], from: i16, frame: &mut [u16]) {
    draw(commands, frame, SCREEN);
    let to = Rect {
        x: from,
        ..Rect::default()
    };
    let mut motion = Motion {
        key: from.into(),
        to,
        ..Motion::default()
    };
    loop {
        let (now, mut moving) = (librecalc_abi::uptime().unwrap_or(0), false);
        let x = motion.value(0, now, 260, &mut moving);
        let (width, skip) = (320 - x.abs(), (-x).max(0) as usize);
        let _ = librecalc_abi::display_wait_for_vblank();
        for (y, row) in (0..).zip(frame.chunks(320)) {
            let rect = Rect {
                x: x.max(0),
                y,
                width,
                height: 1,
            };
            let _ = librecalc_abi::display_push_rect(rect, &row[skip..skip + width as usize]);
        }
        if !moving {
            break;
        }
    }
}

impl Ui {
    #[shared("graphite_ui_stay", Ui)]
    pub fn stay(&mut self) {
        self.keys &= !(1 << Key::Home as u8);
    }

    #[shared("graphite_ui_repaint_all", Ui)]
    pub fn repaint_all(&mut self) {
        self.repaint_at = 0;
    }

    #[shared("graphite_ui_column", Ui)]
    pub fn column(&mut self) -> Node<'_> {
        self.push(Kind::Column)
    }

    #[shared("graphite_ui_row", Ui)]
    pub fn row(&mut self) -> Node<'_> {
        self.push(Kind::Row)
    }

    #[shared("graphite_ui_grid", Ui)]
    pub fn grid(&mut self, columns: i16) -> Node<'_> {
        self.push(Kind::Grid(columns.max(1)))
    }

    pub fn text(&mut self, text: &str) -> Node<'_> {
        self.push(Kind::Text(text.into(), Font::Body))
    }

    #[shared("graphite_ui_icon", Ui)]
    pub fn icon(&mut self, icon: Icon) -> Node<'_> {
        self.push(Kind::Icon(icon, 20))
    }

    pub fn image(&mut self, data: &'static [u8], width: i16, height: i16) -> Node<'_> {
        self.push(Kind::Image(data, width, height))
    }

    /// One shape drawn in a `width` × `height` box and clipped to it.
    #[shared("graphite_ui_shape", Ui)]
    pub fn shape(&mut self, width: i16, height: i16, shape: Shape) -> Node<'_> {
        self.push(Kind::Shape(shape)).width(width).height(height)
    }

    /// `shapes` drawn in a `width` × `height` box, from its top left corner and clipped to it.
    #[shared("graphite_ui_shapes", Ui)]
    pub fn shapes(&mut self, width: i16, height: i16, shapes: Vec<Command>) -> Node<'_> {
        self.push(Kind::Shapes(shapes)).width(width).height(height)
    }

    #[shared("graphite_ui_spacer", Ui)]
    pub fn spacer(&mut self) {
        self.column().grow(1);
    }

    #[shared("graphite_ui_spinner", Ui)]
    pub fn spinner(&mut self) {
        self.push(Kind::Spinner);
    }

    #[shared("graphite_ui_overlay", Ui)]
    pub fn overlay(&mut self, place: Align) -> Node<'_> {
        let mut node = self.column();
        node.element().overlay = Some(place);
        node
    }

    /// Creates a container at fixed coordinates relative to its parent.
    #[shared("graphite_ui_place", Ui)]
    pub fn place(&mut self, rect: Rect) -> Node<'_> {
        let mut node = self.column();
        node.element().position = Some(rect);
        node
    }

    #[shared("graphite_ui_pressed", Ui)]
    pub fn pressed(&self, key: Key) -> bool {
        key.is_pressed(self.keys) && (self.layer > 0 || self.behind.is_none())
    }

    /// True while `key` is down, or for SHIFT and ALPHA (`ShiftOn`, `AlphaOn`, `AlphaLock`),
    /// while they apply to the next press. `pressed` is only true for the frame of a press.
    #[shared("graphite_ui_held", Ui)]
    pub fn held(&self, key: Key) -> bool {
        key.is_pressed(self.held)
    }

    /// True in the frame where HOME is pressed, allowing apps to persist their state before exit.
    #[shared("graphite_ui_leaving", Ui)]
    pub fn leaving(&self) -> bool {
        Key::Home.is_pressed(self.keys)
    }

    /// Compatibility hook for apps inserting a toolbox token into a structured field. The
    /// UnboundOS text editor consumes the next key directly; keeping this hook harmless preserves
    /// the app ABI without adding a second editor state machine.
    #[shared("graphite_ui_insert", Ui)]
    pub fn insert(&mut self, _text: &str) {}

    #[shared("graphite_ui_take", Ui)]
    pub fn take(&mut self, key: Key) -> bool {
        let pressed = self.pressed(key);
        if pressed {
            self.keys &= !(1 << key as u8);
        }
        pressed
    }

    #[shared("graphite_ui_typed", Ui)]
    pub fn typed(&mut self) -> Option<char> {
        let shift = Key::ShiftOn.is_pressed(self.held);
        let alpha = Key::AlphaOn.is_pressed(self.held) || Key::AlphaLock.is_pressed(self.held);
        let (key, typed) = (0..64)
            .filter(|&key| self.keys >> key & 1 != 0)
            .find_map(|key| Some((key, character(key, shift, alpha)?)))
            .filter(|_| self.layer > 0 || self.behind.is_none())?;
        self.keys &= !(1 << key);
        Some(typed)
    }

    #[shared("graphite_ui_animate", Ui)]
    pub fn animate(&mut self, to: i16, milliseconds: u64) -> i16 {
        if self.motions.len() <= self.motion {
            self.motions.push(Motion {
                key: to.into(),
                ..Motion::default()
            });
        }
        self.motion += 1;
        self.motions[self.motion - 1].value(to, self.now, milliseconds, &mut self.animating)
    }

    /// Requests a redraw after the given delay, without blocking input.
    #[shared("graphite_ui_repaint_after", Ui)]
    pub fn repaint_after(&mut self, milliseconds: u64) {
        self.repaint_at = self
            .repaint_at
            .min(self.now.saturating_add(milliseconds.saturating_mul(1_000)));
    }

    #[shared("graphite_ui_set_focus", Ui)]
    pub fn set_focus(&mut self, focus: usize) {
        (self.focus, self.motion) = (focus, 0);
        self.scrolls.clear();
        self.motions.clear();
    }

    /// Slides forward to a screen, or back to the previous one.
    #[shared("graphite_ui_transition", Ui)]
    pub fn transition(&mut self, forward: bool) {
        self.set_focus(0);
        self.entrance = Some(if forward { 320 } else { -320 });
    }

    #[shared("graphite_ui_exit", Ui)]
    pub fn exit(&mut self, code: u32) {
        self.exit = Some(code);
    }

    #[shared("graphite_ui_launch", Ui)]
    pub fn launch(&mut self, app: u32) -> Result<u32, Error> {
        let result = librecalc_abi::launch(app);
        if matches!(result, Ok(_) | Err(Error::EFAULT | Error::EINTR)) {
            self.entrance = Some(-320);
        }
        self.failed = result.err().map(|error| (app, error));
        result
    }

    #[shared("graphite_ui_push", Ui)]
    fn push(&mut self, kind: Kind) -> Node<'_> {
        let index = self.elements.len();
        self.elements.push(Element {
            kind,
            color: self.color,
            end: index + 1,
            ..Element::default()
        });
        Node { ui: self, index }
    }
}

pub struct Node<'a> {
    ui: &'a mut Ui,
    index: usize,
}

impl Node<'_> {
    fn element(&mut self) -> &mut Element {
        &mut self.ui.elements[self.index]
    }

    #[shared("graphite_ui_node_gap", Node)]
    pub fn gap(mut self, gap: i16) -> Self {
        self.element().gap = gap;
        self
    }

    #[shared("graphite_ui_node_padding", Node)]
    pub fn padding(mut self, x: i16, y: i16) -> Self {
        self.element().padding = (x, y);
        self
    }

    #[shared("graphite_ui_node_align", Node)]
    pub fn align(mut self, align: Align) -> Self {
        self.element().align = align;
        self
    }

    #[shared("graphite_ui_node_grow", Node)]
    pub fn grow(mut self, share: i16) -> Self {
        self.element().grow = share;
        self
    }

    #[shared("graphite_ui_node_width", Node)]
    pub fn width(mut self, width: i16) -> Self {
        self.element().min.0 = width;
        self
    }

    #[shared("graphite_ui_node_height", Node)]
    pub fn height(mut self, height: i16) -> Self {
        self.element().min.1 = height;
        self
    }

    #[shared("graphite_ui_node_scroll", Node)]
    pub fn scroll(mut self) -> Self {
        self.element().scroll = true;
        self
    }

    #[shared("graphite_ui_node_background", Node)]
    pub fn background(mut self, color: u16) -> Self {
        self.element().background = Some(color);
        self
    }

    #[shared("graphite_ui_node_radius", Node)]
    pub fn radius(mut self, radius: u16) -> Self {
        self.element().radius = radius;
        self
    }

    #[shared("graphite_ui_node_color", Node)]
    pub fn color(mut self, color: u16) -> Self {
        self.element().color = color;
        self
    }

    #[shared("graphite_ui_node_font", Node)]
    pub fn font(mut self, font: Font) -> Self {
        if let Kind::Text(_, current) = &mut self.element().kind {
            *current = font;
        }
        self
    }

    #[shared("graphite_ui_node_size", Node)]
    pub fn size(mut self, size: i16) -> Self {
        if let Kind::Icon(_, current) = &mut self.element().kind {
            *current = size;
        }

        self
    }

    #[shared("graphite_ui_node_focusable", Node)]
    pub fn focusable(mut self) -> Self {
        let place = self.ui.focusables;
        self.ui.focusables += 1;
        let focused = place == self.ui.focus;
        let element = self.element();
        (element.focusable, element.focused) = (Some(place), focused);
        self
    }

    #[shared("graphite_ui_node_focus_highlight", Node)]
    pub fn focus_highlight(mut self, enabled: bool) -> Self {
        self.element().suppress_highlight = !enabled;
        self
    }

    pub fn show(self, content: impl FnOnce(&mut Ui)) -> Response {
        let Node { ui, index } = self;
        let (focused, outer, first) = (ui.elements[index].focused, ui.color, ui.focusables);
        let overlay = ui.elements[index].overlay.is_some();
        if focused {
            ui.color = ui.theme.focus_text;
        }
        ui.layer += usize::from(overlay);
        content(ui);
        ui.layer -= usize::from(overlay);
        if overlay {
            ui.modal = Some(first..ui.focusables);
        }
        ui.color = outer;
        ui.elements[index].end = ui.elements.len();
        let clicked = focused && (ui.pressed(Key::OK) || ui.pressed(Key::EXE));
        Response { focused, clicked }
    }
}

fn turn(rect: Rect, column: bool) -> Rect {
    match column {
        true => Rect {
            x: rect.y,
            y: rect.x,
            width: rect.height,
            height: rect.width,
        },
        false => rect,
    }
}

impl Ui {
    #[shared("graphite_ui_children", Ui)]
    fn children(&self, index: usize) -> Vec<usize> {
        let inside = |child: usize| (child < self.elements[index].end).then_some(child);
        core::iter::successors(inside(index + 1), |&child| inside(self.elements[child].end))
            .filter(|&child| self.elements[child].overlay.is_none())
            .collect()
    }

    #[shared("graphite_ui_measure", Ui)]
    fn measure(&mut self, index: usize) {
        let all_children = self.children(index);
        all_children.iter().for_each(|&child| self.measure(child));
        let children: Vec<_> = all_children
            .into_iter()
            .filter(|&child| self.elements[child].position.is_none())
            .collect();
        let element = &self.elements[index];
        let gaps = |count: usize| element.gap * (count as i16 - 1).max(0);
        let column = matches!(element.kind, Kind::Column);
        let sizes = children
            .iter()
            .map(|&child| turn(self.elements[child].size, column));
        let widest = sizes.clone().map(|size| size.width).max().unwrap_or(0);
        let tallest = sizes.clone().map(|size| size.height).max().unwrap_or(0);
        let size = match element.kind {
            Kind::Text(ref text, font) => text_size(text, font),
            Kind::Icon(_, size) => Rect {
                width: size,
                height: size,
                ..Rect::default()
            },
            Kind::Image(_, width, height) => Rect {
                width,
                height,
                ..Rect::default()
            },
            Kind::Spinner => Rect {
                width: 20,
                height: 20,
                ..Rect::default()
            },
            Kind::Grid(columns) => {
                let rows = children.len().div_ceil(columns as usize);
                let width = columns * widest + gaps(columns as usize);
                Rect {
                    width,
                    height: rows as i16 * tallest + gaps(rows),
                    ..Rect::default()
                }
            }
            _ if element.scroll => turn(
                Rect {
                    height: tallest,
                    ..Rect::default()
                },
                column,
            ),
            _ => {
                let width = sizes.map(|size| size.width).sum::<i16>() + gaps(children.len());
                turn(
                    Rect {
                        width,
                        height: tallest,
                        ..Rect::default()
                    },
                    column,
                )
            }
        };
        let ((x, y), (width, height)) = (element.padding, element.min);
        self.elements[index].size = Rect {
            width: (size.width + 2 * x).max(width),
            height: (size.height + 2 * y).max(height),
            ..size
        };
    }

    #[shared("graphite_ui_arrange", Ui)]
    fn arrange(&mut self, index: usize, rect: Rect) {
        let all_children = self.children(index);
        let clip = self.clip;
        let Element {
            ref kind,
            gap,
            padding: (x, y),
            align,
            scroll,
            background,
            radius,
            color,
            focusable,
            focused,
            suppress_highlight,
            ..
        } = self.elements[index];
        let mut draw = |rect, color, shape| {
            self.commands.push(Command {
                rect,
                clip,
                color,
                shape,
            })
        };
        if let Some(background) = background {
            draw(rect, background, Shape::Fill { radius, alpha: 255 });
        }
        if focused && !suppress_highlight {
            self.focused = Some((rect, radius, clip));
        }
        match *kind {
            Kind::Text(ref text, font) => draw(rect, color, Shape::Text(text.clone(), font)),
            Kind::Icon(icon, size) => draw(
                Rect {
                    width: size,
                    height: size,
                    ..rect
                },
                color,
                Shape::Icon(icon),
            ),
            Kind::Image(data, width, height) => draw(
                Rect {
                    width,
                    height,
                    ..rect
                },
                color,
                Shape::Image(data, radius),
            ),
            Kind::Shape(ref shape) => draw(rect, color, shape.clone()),
            Kind::Spinner => {
                let phase = (self.now / 100_000) as i16;
                let dots = [
                    (7, 0),
                    (5, 5),
                    (0, 7),
                    (-5, 5),
                    (-7, 0),
                    (-5, -5),
                    (0, -7),
                    (5, -5),
                ];
                for (dot, (dx, dy)) in (0..).zip(dots) {
                    let (x, y) = (
                        rect.x + rect.width / 2 + dx - 2,
                        rect.y + rect.height / 2 + dy - 2,
                    );
                    let alpha = (255 - (phase - dot).rem_euclid(8) * 30) as u8;
                    draw(
                        Rect {
                            x,
                            y,
                            width: 4,
                            height: 4,
                        },
                        color,
                        Shape::Fill { radius: 2, alpha },
                    );
                }
                self.animating = true;
            }
            Kind::Shapes(ref shapes) => {
                // A shapes canvas knows its command count up front. Reserving
                // once avoids the 4/8/12 KiB page sequence caused by repeated
                // geometric Vec growth in memory-constrained applications.
                self.commands.reserve(shapes.len());
                let (left, top) = (rect.x.max(clip.x), rect.y.max(clip.y));
                let clip = Rect {
                    x: left,
                    y: top,
                    width: ((rect.x + rect.width).min(clip.x + clip.width) - left).max(0),
                    height: ((rect.y + rect.height).min(clip.y + clip.height) - top).max(0),
                };
                for shape in shapes {
                    let rect = Rect {
                        x: rect.x + shape.rect.x,
                        y: rect.y + shape.rect.y,
                        ..shape.rect
                    };
                    self.commands.push(Command {
                        rect,
                        clip,
                        ..shape.clone()
                    });
                }
            }
            _ => {}
        }
        if let Some(place) = focusable {
            self.targets[place] = rect;
        }
        let content = Rect {
            x: rect.x + x,
            y: rect.y + y,
            width: rect.width - 2 * x,
            height: rect.height - 2 * y,
        };
        let column = matches!(kind, Kind::Column);
        let grid_columns = match *kind {
            Kind::Grid(columns) => Some(columns),
            _ => None,
        };
        let positioned: Vec<_> = all_children
            .iter()
            .copied()
            .filter(|&child| self.elements[child].position.is_some())
            .collect();
        for child in positioned {
            let position = self.elements[child].position.unwrap_or_default();
            self.arrange(
                child,
                Rect {
                    x: content.x + position.x,
                    y: content.y + position.y,
                    width: position.width,
                    height: position.height,
                },
            );
        }
        let children: Vec<_> = all_children
            .into_iter()
            .filter(|&child| self.elements[child].position.is_none())
            .collect();
        if let Some(columns) = grid_columns {
            let width = (content.width - (columns - 1) * gap) / columns;
            let height = children
                .iter()
                .map(|&child| self.elements[child].size.height)
                .max()
                .unwrap_or(0);
            for (cell, child) in (0..).zip(children) {
                let x = content.x + cell % columns * (width + gap);
                let y = content.y + cell / columns * (height + gap);
                self.arrange(
                    child,
                    Rect {
                        x,
                        y,
                        width,
                        height,
                    },
                );
            }
            return;
        }

        let slot = self.scroll;
        if scroll {
            self.scroll += 1;
            if self.scrolls.len() <= slot {
                self.scrolls.push(Motion::default());
            }
            self.clip = content;
        }
        let content = turn(content, column);
        let sizes: Vec<_> = children
            .iter()
            .map(|&child| turn(self.elements[child].size, column))
            .collect();
        let used = sizes.iter().map(|size| size.width).sum::<i16>()
            + gap * (sizes.len() as i16 - 1).max(0);
        let shares: i16 = children
            .iter()
            .map(|&child| self.elements[child].grow)
            .sum();
        let extra = (content.width - used).max(0);
        let commands = self.commands.len();
        let outside = if scroll { self.focused.take() } else { None };
        let mut offset = if scroll {
            self.scrolls[slot].shown(self.now).x
        } else {
            0
        };
        loop {
            let mut x = content.x - offset;
            for (&child, size) in children.iter().zip(&sizes) {
                let share = self.elements[child].grow;
                let width = size.width
                    + if shares > 0 {
                        (i32::from(extra) * i32::from(share) / i32::from(shares)) as i16
                    } else {
                        0
                    };
                let free = content.height - size.height;
                let (y, height) = match align {
                    Align::Start => (content.y, size.height),
                    Align::Center => (content.y + free / 2, size.height),
                    Align::End => (content.y + free, size.height),
                    Align::Stretch => (content.y, content.height),
                };
                self.arrange(
                    child,
                    turn(
                        Rect {
                            x,
                            y,
                            width,
                            height,
                        },
                        column,
                    ),
                );
                x += width + gap;
            }
            if !scroll {
                return;
            }
            let logical = self.scrolls[slot].to.x;
            let mut wanted = logical;
            if let Some((target, ..)) = self.focused {
                let target = turn(target, column);
                let x = target.x + offset - logical;
                let (start, end) = (x - content.x, x + target.width - content.x - content.width);
                wanted += if start < 0 {
                    start
                } else {
                    end.clamp(0, start)
                };
            }
            let wanted = wanted.clamp(0, (used - content.width).max(0));
            let shown = self.scrolls[slot].value(wanted, self.now, 220, &mut self.animating);
            if shown == offset {
                break;
            }
            offset = shown;
            self.commands.truncate(commands);
            self.focused = None;
            self.scroll = slot + 1;
        }
        (self.clip, self.focused) = (clip, self.focused.or(outside));
        if used > content.width {
            let outer = turn(rect, column);
            let length =
                (i32::from(content.width) * i32::from(content.width) / i32::from(used)) as i16;
            let start =
                content.x + (i32::from(offset) * i32::from(content.width) / i32::from(used)) as i16;
            let bar = Rect {
                x: start,
                y: outer.y + outer.height - 3,
                width: length,
                height: 2,
            };
            let shape = Shape::Fill {
                radius: 1,
                alpha: 255,
            };
            self.commands.push(Command {
                rect: turn(bar, column),
                clip,
                color: NEUTRAL_600,
                shape,
            });
        }
    }
}

fn navigate(focus: usize, targets: &[Rect], keys: u64) -> usize {
    let focus = focus.min(targets.len().saturating_sub(1));
    let center = |rect: Rect| {
        (
            i32::from(rect.x + rect.width / 2),
            i32::from(rect.y + rect.height / 2),
        )
    };
    let arrows = [
        (Key::Left, -1, 0),
        (Key::Right, 1, 0),
        (Key::Up, 0, -1),
        (Key::Down, 0, 1),
    ];
    let (Some(&from), Some((_, dx, dy))) = (
        targets.get(focus),
        arrows.into_iter().find(|(key, ..)| key.is_pressed(keys)),
    ) else {
        return focus;
    };
    let (x, y) = center(from);
    let nearest = (0..).zip(targets).filter_map(|(index, &target)| {
        let (tx, ty) = center(target);
        let (main, cross) = (
            (tx - x) * dx + (ty - y) * dy,
            ((tx - x) * dy + (ty - y) * dx).abs(),
        );
        (main > 0).then_some((main + 2 * cross, index))
    });
    let next = focus.wrapping_add_signed(dx as isize);
    nearest
        .min()
        .map(|(_, index)| index)
        .or((dx != 0 && next < targets.len()).then_some(next))
        .unwrap_or(focus)
}
