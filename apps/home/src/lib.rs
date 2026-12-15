// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::{vec, vec::Vec};
use graphite_ui::{Align, Font, Icon, Theme, Ui, color::*};
use librecalc_abi::{
    AppHeader, Key, Lang, Rect, THEME_COLOR_TRANSPARENT, THEME_LAUNCH_DISPLAYED, THEME_LAUNCH_NONE,
    THEME_LAUNCHER_AUTO, THEME_LAUNCHER_MAX_ITEMS, ThemeLauncherInfo, ThemeLauncherItem,
    launcher_animation, launcher_flag, launcher_item_flag,
};

mod strings;

librecalc_abi::app!(strings::APP_NAMES, main, 0, EXAM);

#[derive(Clone, Copy)]
struct VisibleItem<'a> {
    layout_index: u8,
    item: ThemeLauncherItem,
    app: &'a AppHeader,
}

fn hash(name: &[u8]) -> u32 {
    name.iter().fold(0x811c_9dc5, |value, &byte| {
        (value ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

fn installed_apps() -> Vec<&'static AppHeader> {
    let mut headers = [0; 64];
    let count = librecalc_abi::apps(&mut headers).unwrap_or(0) as usize;
    unsafe extern "C" {
        static __app_header: AppHeader;
    }
    headers[..count.min(headers.len())]
        .iter()
        .map(|&address| unsafe { &*(address as *const AppHeader) })
        .filter(|&app| !core::ptr::eq(app, &raw const __app_header))
        .collect()
}

fn launcher() -> Option<(ThemeLauncherInfo, &'static [ThemeLauncherItem])> {
    let mut result = [ThemeLauncherInfo::default()];
    librecalc_abi::theme_launcher(&mut result).ok()?;
    let info = result[0];
    if info.item_count == 0
        || usize::from(info.item_count) > THEME_LAUNCHER_MAX_ITEMS
        || info.items_address == 0
        || info.reserved != 0
    {
        return None;
    }
    let items = unsafe {
        core::slice::from_raw_parts(
            info.items_address as *const ThemeLauncherItem,
            usize::from(info.item_count),
        )
    };
    Some((info, items))
}

fn visible_items<'a>(
    apps: &'a [&'a AppHeader],
    items: &[ThemeLauncherItem],
) -> Vec<VisibleItem<'a>> {
    let mut used = vec![false; apps.len()];
    items
        .iter()
        .enumerate()
        .filter_map(|(layout_index, &item)| {
            let app_index = if item.app_hash == 0 {
                used.iter().position(|&used| !used)
            } else {
                apps.iter()
                    .position(|app| hash(app.name().as_bytes()) == item.app_hash)
            }?;
            used[app_index] = true;
            Some(VisibleItem {
                layout_index: layout_index as u8,
                item,
                app: apps[app_index],
            })
        })
        .collect()
}

fn palette_color(theme: Theme, index: u8) -> Option<u16> {
    [
        theme.background,
        theme.surface,
        theme.track,
        theme.text,
        theme.secondary,
        theme.accent,
        theme.focus,
        theme.ring,
        theme.focus_text,
    ]
    .get(usize::from(index))
    .copied()
}

fn item_font(value: u8) -> Font {
    match value {
        0 => Font::SmallStrong,
        2 => Font::TitleStrong,
        _ => Font::BodyStrong,
    }
}

fn animated_rect(ui: &mut Ui, item: ThemeLauncherItem, focused: bool) -> Rect {
    let target = if focused { 256 } else { 0 };
    let duration = u64::from(item.animation_ms.max(1));
    let progress = ui.animate(target, duration);
    let amount = i32::from(item.animation_amount) * i32::from(progress) / 256;
    match item.animation {
        launcher_animation::SCALE => Rect {
            x: item.rect.x - amount as i16,
            y: item.rect.y - amount as i16,
            width: item.rect.width + amount as i16 * 2,
            height: item.rect.height + amount as i16 * 2,
        },
        launcher_animation::LIFT => Rect {
            y: item.rect.y - amount as i16,
            ..item.rect
        },
        _ => item.rect,
    }
}

fn app_icon(ui: &mut Ui, app: &AppHeader, size: i16) {
    let mut themed = [librecalc_abi::ThemeIcon::default()];
    if librecalc_abi::theme_icon(app.name().as_bytes(), &mut themed).is_ok() {
        let themed = themed[0];
        let pixels = unsafe {
            core::slice::from_raw_parts(themed.address as *const u8, themed.length as usize)
        };
        ui.image(pixels, themed.width as i16, themed.height as i16)
            .radius((themed.width / 5).max(4));
        return;
    }
    let icon = app.icon();
    let (color, icon) = ((icon >> 16) as u16, Icon::ALL.get(icon as usize & 0xFFFF));
    let padding = (size / 5).max(4);
    ui.column()
        .background(color)
        .radius((size / 4).max(4) as u16)
        .padding(padding, padding)
        .show(|ui| {
            ui.icon(*icon.unwrap_or(&Icon::CircleDashed))
                .size((size - padding * 2).max(12))
                .color(WHITE);
        });
}

fn launch_target<'a>(visible: VisibleItem<'a>, apps: &'a [&'a AppHeader]) -> Option<&'a AppHeader> {
    match visible.item.launch_hash {
        THEME_LAUNCH_NONE => None,
        THEME_LAUNCH_DISPLAYED => Some(visible.app),
        wanted => apps
            .iter()
            .copied()
            .find(|app| hash(app.name().as_bytes()) == wanted),
    }
}

fn render_launcher_item(
    ui: &mut Ui,
    visible: VisibleItem<'_>,
    focus_index: usize,
    lang: Lang,
) -> bool {
    let item = visible.item;
    let focused = ui.focus == focus_index;
    let rect = animated_rect(ui, item, focused);
    let background = palette_color(ui.theme, item.background);
    let mut tile = ui
        .place(rect)
        .focusable()
        .focus_highlight(item.flags & launcher_item_flag::HIGHLIGHT != 0)
        .radius(u16::from(item.radius));
    if item.background != THEME_COLOR_TRANSPARENT {
        if let Some(background) = background {
            tile = tile.background(background);
        }
    }
    let response = tile.show(|ui| {
        let mut content = if item.flags & launcher_item_flag::CONTENT_ROW != 0 {
            ui.row()
        } else {
            ui.column()
        };
        content = content.gap(5).padding(7, 6).align(Align::Center);
        content.show(|ui| {
            if item.flags & launcher_item_flag::SHOW_ICON != 0 {
                app_icon(ui, visible.app, i16::from(item.icon_size));
            }
            if item.flags & launcher_item_flag::SHOW_LABEL != 0 {
                let color = if focused {
                    ui.theme.focus_text
                } else {
                    palette_color(ui.theme, item.text_color).unwrap_or(ui.theme.text)
                };
                ui.text(visible.app.name_in(lang))
                    .font(item_font(item.font))
                    .color(color);
            }
        });
    });
    response.clicked
}

fn navigate(ui: &mut Ui, visible: &[VisibleItem<'_>]) {
    let Some(current) = visible.get(ui.focus.min(visible.len().saturating_sub(1))) else {
        return;
    };
    for (direction, key) in [Key::Left, Key::Right, Key::Up, Key::Down]
        .into_iter()
        .enumerate()
    {
        let neighbor = current.item.neighbors[direction];
        if neighbor == THEME_LAUNCHER_AUTO || !ui.pressed(key) {
            continue;
        }
        if let Some(next) = visible
            .iter()
            .position(|item| item.layout_index == neighbor)
        {
            ui.take(key);
            ui.set_focus(next);
        }
        break;
    }
}

fn render_custom(
    ui: &mut Ui,
    apps: &[&AppHeader],
    info: ThemeLauncherInfo,
    items: &[ThemeLauncherItem],
    initialized_theme: &mut u32,
) {
    let lang = Lang::current();
    let visible = visible_items(apps, items);
    if *initialized_theme != info.theme_address {
        if let Some(focus) = visible
            .iter()
            .position(|item| u16::from(item.layout_index) == info.initial_focus)
        {
            ui.set_focus(focus);
        }
        *initialized_theme = info.theme_address;
    }
    navigate(ui, &visible);
    if info.flags & launcher_flag::STATUS_BAR != 0 {
        ui.status_bar("UnboundOS");
    }
    if visible.is_empty() {
        ui.text(lang.pick(&strings::STRINGS).no_apps);
        return;
    }
    ui.column().grow(1).show(|ui| {
        for (focus_index, visible) in visible.iter().copied().enumerate() {
            if render_launcher_item(ui, visible, focus_index, lang) {
                if let Some(app) = launch_target(visible, apps) {
                    let _ = ui.launch(app.address());
                }
            }
        }
    });
}

fn render_classic(ui: &mut Ui, apps: &[&AppHeader]) {
    let lang = Lang::current();
    let surface = ui.theme.surface;
    ui.status_bar("UnboundOS");
    ui.column().scroll().grow(1).padding(10, 4).show(|ui| {
        if apps.is_empty() {
            ui.text(lang.pick(&strings::STRINGS).no_apps);
        }
        ui.grid(3).gap(8).show(|ui| {
            for app in apps {
                let response = ui
                    .column()
                    .focusable()
                    .background(surface)
                    .radius(14)
                    .padding(0, 12)
                    .gap(8)
                    .align(Align::Center)
                    .show(|ui| {
                        app_icon(ui, app, 40);
                        ui.text(app.name_in(lang)).font(Font::BodyStrong);
                    });
                if response.clicked {
                    let _ = ui.launch(app.address());
                }
            }
        });
    });
}

fn main() -> u32 {
    let apps = installed_apps();
    let mut initialized_theme = 0;
    graphite_ui::run(|ui| match launcher() {
        Some((info, items)) => {
            render_custom(ui, &apps, info, items, &mut initialized_theme);
        }
        None => {
            initialized_theme = 0;
            render_classic(ui, &apps);
        }
    })
}
