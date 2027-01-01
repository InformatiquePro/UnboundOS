// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::string::String;
use librecalc_abi::{CHARACTERS, Rect};

mod strings;
mod ui;
mod widgets;
pub mod shared;
pub use ui::{Align, Response, Theme, Ui, DARK, next_keys, run};
pub use widgets::{Change, Tabs, fit, wrap};

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

/// Compatibility aliases for icons used by the newer apps. They intentionally reuse existing
/// Lucide glyphs so the icon table ABI and the firmware footprint stay unchanged.
impl Icon {
    pub const Equal: Self = Self::Sigma;
    pub const ListOrdered: Self = Self::ChartColumn;
    pub const ChartScatter: Self = Self::ChartSpline;
    pub const ChartBellCurve: Self = Self::ChartSpline;
    pub const TriangleAlert: Self = Self::CircleDashed;
    pub const SquareTerminal: Self = Self::Code;
    pub const FileCode: Self = Self::Code;
    pub const Plus: Self = Self::Check;
}

impl Font {
    pub const Code: Self = Self::Body;
    pub const CodeSmall: Self = Self::Small;
}
pub const fn app_icon(icon: Icon, color: u16) -> u32 {
    icon as u32 | (color as u32) << 16
}

const TABLE: *const Table = librecalc_abi::LIBRARY as *const Table;

macro_rules! library {
    ($($(#[$attr:meta])* fn $name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)? $body:block)*) => {
        #[repr(C)]
        pub struct Table {
            $(pub $name: fn($($ty),*) $(-> $ret)?,)*
        }

        #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
        #[unsafe(no_mangle)]
        #[unsafe(link_section = ".graphite_ui_table")]
        static GRAPHITE_UI_TABLE: Table = Table {
            $($name: {
                fn $name($($arg: $ty),*) $(-> $ret)? $body
                $name
            },)*
        };

        $(
            $(#[$attr])*
            pub fn $name($($arg: $ty),*) $(-> $ret)? {
                unsafe { ((*TABLE).$name)($($arg),*) }
            }
        )*
    };
}

struct Canvas<'a> {
    area: Rect,
    clip: Rect,
    pixels: &'a mut [u16],
}

impl Canvas<'_> {
    fn blend(&mut self, x: i32, y: i32, color: u16, alpha: u32) {
        let inside = |value: i32, start: i16, length: i16| {
            (i32::from(start)..i32::from(start) + i32::from(length)).contains(&value)
        };
        let (area, clip) = (self.area, self.clip);
        if alpha == 0
            || !inside(x, area.x, area.width)
            || !inside(y, area.y, area.height)
            || !inside(x, clip.x, clip.width)
            || !inside(y, clip.y, clip.height)
        {
            return;
        }
        let index = (y - i32::from(area.y)) * i32::from(area.width) + x - i32::from(area.x);
        let Some(pixel) = self.pixels.get_mut(index as usize) else {
            return;
        };
        let channel = |shift: u32, mask: u32| {
            let (under, over) = (
                u32::from(*pixel) >> shift & mask,
                u32::from(color) >> shift & mask,
            );
            ((over * alpha + under * (255 - alpha) + 127) / 255) << shift
        };
        *pixel = (channel(11, 31) | channel(5, 63) | channel(0, 31)) as u16;
    }

    fn glyph(&mut self, font: &FontData, glyph: &Glyph, x: i32, y: i32, color: u16) -> i32 {
        let (width, bits) = (u32::from(glyph.width), &font.bits[glyph.start as usize..]);
        let (left, top) = (x + i32::from(glyph.left), y + i32::from(glyph.top));
        for index in 0..width * u32::from(glyph.height) {
            let nibble = bits[index as usize / 2] >> (index % 2 * 4) & 15;
            let (column, row) = ((index % width) as i32, (index / width) as i32);
            self.blend(left + column, top + row, color, u32::from(nibble) * 17);
        }
        glyph.advance.into()
    }
}

fn coverage(rect: Rect, radius: u16, x: i32, y: i32) -> u32 {
    let r = i32::from(radius);
    let (left, top) = (i32::from(rect.x), i32::from(rect.y));
    let (right, bottom) = (left + i32::from(rect.width), top + i32::from(rect.height));
    if x < left || y < top || x >= right || y >= bottom {
        return 0;
    }
    let cx = if x < left + r {
        left + r
    } else if x >= right - r {
        right - r
    } else {
        return 16;
    };
    let cy = if y < top + r {
        top + r
    } else if y >= bottom - r {
        bottom - r
    } else {
        return 16;
    };
    (0..16)
        .filter(|sample| {
            let dx = x * 8 + 1 + sample % 4 * 2 - cx * 8;
            let dy = y * 8 + 1 + sample / 4 * 2 - cy * 8;
            dx * dx + dy * dy <= r * r * 64
        })
        .count() as u32
}

struct Glyph {
    width: u8,
    height: u8,
    left: i8,
    top: i8,
    advance: u8,
    start: u32,
}

struct FontData {
    line_height: u8,
    /// Empty for the dense Latin-1 table, otherwise the character at each glyph index.
    characters: &'static str,
    glyphs: &'static [Glyph],
    bits: &'static [u8],
}

fn glyph(font: &FontData, character: char) -> &Glyph {
    if !font.characters.is_empty() {
        let index = font
            .characters
            .chars()
            .position(|candidate| candidate == character)
            .or_else(|| font.characters.chars().position(|candidate| candidate == '?'))
            .unwrap_or(0);
        return &font.glyphs[index];
    }
    let index = EXTRA
        .chars()
        .position(|extra| extra == character)
        .map_or((character as usize).wrapping_sub(0x20), |position| 0xE0 + position);
    font.glyphs
        .get(index)
        .unwrap_or(&font.glyphs['?' as usize - 0x20])
}

/// Draws an icon: a glyph of the icon font, or one of the few the UI draws itself.
/// Procedural icons are appended after the font icons in `Icon`.
fn draw_icon(canvas: &mut Canvas<'_>, icon: Icon, rect: Rect, color: u16) {
    match icon {
        Icon::Clock => draw_clock(canvas, rect, color),
        Icon::Ruler => draw_ruler(canvas, rect, color),
        Icon::Lightbulb => draw_lightbulb(canvas, rect, color),
        _ => {
            let font = &ICONS[match rect.width {
                16 => 0,
                20 => 1,
                _ => 2,
            }];
            if let Some(glyph) = font.glyphs.get(icon as usize) {
                canvas.glyph(font, glyph, i32::from(rect.x), i32::from(rect.y), color);
            }
        }
    }
}

fn icon_line(canvas: &mut Canvas<'_>, (x0, y0): (i32, i32), (x1, y1): (i32, i32), color: u16) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for step in 0..=steps {
        canvas.blend(
            x0 + (x1 - x0) * step / steps,
            y0 + (y1 - y0) * step / steps,
            color,
            255,
        );
    }
}

fn draw_clock(canvas: &mut Canvas<'_>, rect: Rect, color: u16) {
    let size = i32::from(rect.width.min(rect.height));
    if size < 6 {
        return;
    }
    let cx = i32::from(rect.x) + i32::from(rect.width) / 2;
    let cy = i32::from(rect.y) + i32::from(rect.height) / 2;
    let outer = size * 9 / 20;
    let inner = outer - (size / 10).max(1);
    for dy in -outer..=outer {
        for dx in -outer..=outer {
            let distance = dx * dx + dy * dy;
            if distance <= outer * outer && distance >= inner * inner {
                canvas.blend(cx + dx, cy + dy, color, 255);
            }
        }
    }
    icon_line(canvas, (cx, cy), (cx, cy - outer * 11 / 20), color);
    icon_line(canvas, (cx, cy), (cx + outer * 8 / 20, cy), color);
    canvas.blend(cx, cy, color, 255);
}

fn draw_ruler(canvas: &mut Canvas<'_>, rect: Rect, color: u16) {
    let width = i32::from(rect.width);
    let height = i32::from(rect.height);
    if width < 8 || height < 8 {
        return;
    }
    let (x, y) = (i32::from(rect.x) + 1, i32::from(rect.y) + height / 3);
    let (bar, thickness) = (width - 2, (height / 3).max(3));
    for i in 0..bar {
        canvas.blend(x + i, y, color, 255);
        canvas.blend(x + i, y + thickness, color, 255);
    }
    for i in 0..=thickness {
        canvas.blend(x, y + i, color, 255);
        canvas.blend(x + bar - 1, y + i, color, 255);
    }
    for tick in 0..=5 {
        let tx = x + tick * (bar - 1) / 5;
        let length = if tick % 2 == 0 { thickness - 1 } else { thickness / 2 + 1 };
        for i in 1..=length {
            canvas.blend(tx, y + i.min(thickness - 1), color, 255);
        }
    }
}

fn draw_lightbulb(canvas: &mut Canvas<'_>, rect: Rect, color: u16) {
    let size = i32::from(rect.width.min(rect.height));
    if size < 8 {
        return;
    }
    let cx = i32::from(rect.x) + i32::from(rect.width) / 2;
    let cy = i32::from(rect.y) + i32::from(rect.height) * 2 / 5;
    let radius = size * 7 / 20;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy <= radius * radius {
                canvas.blend(cx + dx, cy + dy, color, 255);
            }
        }
    }
    let base = (size / 3).max(3);
    let height = (size / 6).max(2);
    let y = cy + radius;
    for dy in 0..height {
        for dx in -(base / 2)..=(base / 2) {
            canvas.blend(cx + dx, y + dy, color, 255);
        }
    }
    icon_line(
        canvas,
        (cx - base / 2, y + height + 1),
        (cx + base / 2, y + height + 1),
        color,
    );
}

#[derive(Clone, PartialEq)]
pub struct Command {
    pub rect: Rect,
    pub clip: Rect,
    pub color: u16,
    pub shape: Shape,
}

/// One fixed cell in a compact grid rendered directly from Flash.
#[derive(Clone, Copy, PartialEq)]
pub struct GridCell {
    pub row: u8,
    pub column: u8,
    pub background: u16,
    pub text: u16,
    pub label: [u8; 4],
    pub filled: bool,
}

/// Layout and colors shared by every frame of a fixed cell grid.
#[derive(PartialEq)]
pub struct CellGrid {
    pub cells: &'static [GridCell],
    pub cell_width: i16,
    pub cell_height: i16,
    pub gap: i16,
    pub radius: u16,
    pub font: Font,
    pub selected_background: u16,
    pub selected_text: u16,
}

#[derive(Clone, PartialEq)]
pub enum Shape {
    Fill { radius: u16, alpha: u8 },
    Outline { radius: u16, alpha: u8 },
    Text(String, Font),
    Icon(Icon),
    Image(&'static [u8], u16), // (données RGB565 little-endian, rayon des coins)
    /// A fixed grid whose cells stay in Flash instead of becoming one command each.
    ///
    /// New variants must stay at the end: native apps pass `Shape` values to
    /// the shared Graphite library, so changing an existing discriminant
    /// breaks already-installed binaries.
    CellGrid(&'static CellGrid, usize),
}

library! {
    fn text_size(text: &str, font: Font) -> Rect {
        let font = &FONTS[font as usize];
        let width = text.chars().map(|character| i16::from(glyph(font, character).advance)).sum();
        Rect { width, height: font.line_height.into(), ..Rect::default() }
    }

    fn draw(commands: &[Command], pixels: &mut [u16], area: Rect) {
        let mut canvas = Canvas { area, clip: Rect::default(), pixels };
        let (top, bottom) = (area.y, area.y + area.height);
        for &Command { rect, clip, color, ref shape } in commands {
            if rect.y >= bottom || rect.y + rect.height <= top {
                continue;
            }
            canvas.clip = clip;
            match *shape {
                Shape::Fill { radius, alpha } | Shape::Outline { radius, alpha } => {
                    let hole = match shape {
                        Shape::Outline { .. } => Rect { x: rect.x + 1, y: rect.y + 1, width: rect.width - 2, height: rect.height - 2 },
                        _ => Rect::default(),
                    };
                    for y in rect.y.max(top)..(rect.y + rect.height).min(bottom) {
                        for x in rect.x..rect.x + rect.width {
                            let (x, y) = (i32::from(x), i32::from(y));
                            let cover = coverage(rect, radius, x, y).saturating_sub(coverage(hole, radius.saturating_sub(1), x, y));
                            canvas.blend(x, y, color, u32::from(alpha) * cover / 16);
                        }
                    }
                }
                Shape::Text(ref text, font) => {
                    let font = &FONTS[font as usize];
                    let mut pen = i32::from(rect.x);
                    for character in text.chars() {
                        pen += canvas.glyph(font, glyph(font, character), pen, rect.y.into(), color);
                    }
                }
                Shape::CellGrid(grid, selected) => {
                    let font = &FONTS[grid.font as usize];
                    for (index, cell) in grid.cells.iter().enumerate() {
                        let cell_rect = Rect {
                            x: rect.x + i16::from(cell.column) * (grid.cell_width + grid.gap),
                            y: rect.y + i16::from(cell.row) * (grid.cell_height + grid.gap),
                            width: grid.cell_width,
                            height: grid.cell_height,
                        };
                        let (background, text) = if index == selected {
                            (grid.selected_background, grid.selected_text)
                        } else {
                            (cell.background, cell.text)
                        };
                        if cell.filled || index == selected {
                            for y in cell_rect.y.max(top)..(cell_rect.y + cell_rect.height).min(bottom) {
                                for x in cell_rect.x..cell_rect.x + cell_rect.width {
                                    let (x, y) = (i32::from(x), i32::from(y));
                                    let cover = coverage(cell_rect, grid.radius, x, y);
                                    canvas.blend(x, y, background, 255 * cover / 16);
                                }
                            }
                        }
                        let length = cell.label.iter().position(|&byte| byte == 0).unwrap_or(cell.label.len());
                        let label = core::str::from_utf8(&cell.label[..length]).unwrap_or("");
                        let width: i16 = label.chars().map(|character| i16::from(glyph(font, character).advance)).sum();
                        let mut pen = i32::from(cell_rect.x + (cell_rect.width - width) / 2);
                        for character in label.chars() {
                            pen += canvas.glyph(font, glyph(font, character), pen, cell_rect.y.into(), text);
                        }
                    }
                }
                Shape::Icon(icon) => draw_icon(&mut canvas, icon, rect, color),
                Shape::Image(data, radius) => {
                    let w = usize::from(rect.width.max(0) as u16);
                    for y in rect.y.max(top)..(rect.y + rect.height).min(bottom) {
                        let row = usize::from((y - rect.y) as u16);
                        for x in rect.x..rect.x + rect.width {
                            let col = usize::from((x - rect.x) as u16);
                            let idx = (row * w + col) * 2;
                            if idx + 1 < data.len() {
                                let pixel = u16::from_le_bytes([data[idx], data[idx + 1]]);
                                let (px, py) = (i32::from(x), i32::from(y));
                                let cover = coverage(rect, radius, px, py);
                                canvas.blend(px, py, pixel, 255 * cover / 16);
                            }
                        }
                    }
                }
            }
        }
    }

    fn character(key: u8, shift: bool, alpha: bool) -> Option<char> {
        let typed = CHARACTERS.get(usize::from(key))?;
        let typed = match (shift, alpha) {
            (true, true) => typed[2].to_ascii_uppercase(),
            (false, true) => typed[2],
            (true, false) => typed[1],
            (false, false) => typed[0],
        };
        (typed != 0).then_some(char::from(typed))
    }
}

pub mod color {
    pub const fn rgb(hex: u32) -> u16 {
        (hex >> 8 & 0xF800 | hex >> 5 & 0x07E0 | hex >> 3 & 0x001F) as u16
    }

    pub const BLACK: u16 = 0;
    pub const WHITE: u16 = rgb(0xFFFFFF);
    pub const NEUTRAL_100: u16 = rgb(0xF5F5F5);
    pub const NEUTRAL_200: u16 = rgb(0xE5E5E5);
    pub const NEUTRAL_400: u16 = rgb(0xA3A3A3);
    pub const NEUTRAL_500: u16 = rgb(0x737373);
    pub const NEUTRAL_600: u16 = rgb(0x525252);
    pub const NEUTRAL_700: u16 = rgb(0x404040);
    pub const NEUTRAL_800: u16 = rgb(0x262626);
    pub const NEUTRAL_900: u16 = rgb(0x171717);
    pub const SKY_100: u16 = rgb(0xE0F2FE);
    pub const SKY_300: u16 = rgb(0x7DD3FC);
    pub const SKY_400: u16 = rgb(0x38BDF8);
    pub const SKY_500: u16 = rgb(0x0EA5E9);
    pub const SKY_800: u16 = rgb(0x075985);
    pub const BLUE_500: u16 = rgb(0x3B82F6);
    pub const EMERALD_600: u16 = rgb(0x059669);
    pub const AMBER_600: u16 = rgb(0xD97706);
    pub const VIOLET_500: u16 = rgb(0x8B5CF6);
    pub const ROSE_500: u16 = rgb(0xF43F5E);
    pub const RED_500: u16 = ROSE_500;
}
