//! A cell surface and a single texture atlas, independent of File Manager.
use eframe::egui::*;
use std::collections::HashMap;

pub const BLACK: u8 = 0;
pub const BLUE: u8 = 1;
pub const CYAN: u8 = 3;
pub const RED: u8 = 4;
pub const GRAY: u8 = 7;
pub const DARK: u8 = 8;
pub const LIME: u8 = 10;
pub const AQUA: u8 = 11;
pub const GOLD: u8 = 14;
pub const WHITE: u8 = 15;
const VGA: [u32; 16] = [
    0, 0x0000aa, 0x00aa00, 0x00aaaa, 0xaa0000, 0xaa00aa, 0xaa5500, 0xaaaaaa, 0x555555, 0x5555ff,
    0x55ff55, 0x55ffff, 0xff5555, 0xff55ff, 0xffff55, 0xffffff,
];
fn color(i: u8) -> Color32 {
    let [_, r, g, b] = VGA[i as usize].to_be_bytes();
    Color32::from_rgb(r, g, b)
}
pub type Ink = (u8, u8);
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Standard,
    Tall,
    Wide,
    Auto,
}
impl Mode {
    pub const ALL: [Self; 4] = [Self::Standard, Self::Tall, Self::Wide, Self::Auto];
    pub fn name(self) -> &'static str {
        match self {
            Self::Standard => "80x25",
            Self::Tall => "80x50",
            Self::Wide => "132x43",
            Self::Auto => "Auto",
        }
    }
    pub fn size(self, points: Vec2) -> (usize, usize) {
        match self {
            Self::Standard => (80, 25),
            Self::Tall => (80, 50),
            Self::Wide => (132, 43),
            Self::Auto => ((points.x / 10.) as usize, (points.y / 19.) as usize),
        }
    }
    pub fn dimensions(self, points: Vec2) -> (usize, usize) {
        let (w, h) = self.size(points);
        (w.clamp(80, 240), h.clamp(25, 100))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Area(pub usize, pub usize, pub usize, pub usize);
impl Area {
    pub fn contains(self, x: usize, y: usize) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
}
pub struct Grid<A> {
    pub w: usize,
    pub h: usize,
    cells: Vec<(char, Ink)>,
    pub hits: Vec<(Area, A)>,
}
impl<A> Grid<A> {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            cells: vec![(' ', (WHITE, BLUE)); w * h],
            hits: vec![],
        }
    }
    pub fn fill(&mut self, Area(x, y, w, h): Area, ch: char, ink: Ink) {
        debug_assert!(
            x + w <= self.w && y + h <= self.h,
            "cell bounds: {x} {y} {w} {h}"
        );
        for row in y..(y + h).min(self.h) {
            if x < self.w {
                self.cells[row * self.w + x..row * self.w + (x + w).min(self.w)].fill((ch, ink));
            }
        }
    }
    pub fn text(&mut self, x: usize, y: usize, width: usize, s: &str, ink: Ink) {
        debug_assert!(
            x + width <= self.w && y < self.h,
            "label bounds: {x} {y} {width}: {s}"
        );
        if y >= self.h || x >= self.w {
            return;
        }
        let n = width.min(self.w - x);
        let mut chars = s.chars();
        for i in 0..n {
            let Some(c) = chars.next() else { break };
            self.cells[y * self.w + x + i] = (
                if i + 1 == n && chars.next().is_some() {
                    '…'
                } else if c.is_control() {
                    ' '
                } else {
                    c
                },
                ink,
            );
        }
    }
    pub fn center(&mut self, x: usize, y: usize, w: usize, text: &str, ink: Ink) {
        let n = w.min(text.chars().count());
        self.text(x + (w - n) / 2, y, n, text, ink);
    }
    pub fn border(&mut self, area: Area, title: &str, ink: Ink, double: bool) {
        let Area(x, y, w, h) = area;
        let [tl, tr, bl, br, hz, vt] = if double {
            ['╔', '╗', '╚', '╝', '═', '║']
        } else {
            ['┌', '┐', '└', '┘', '─', '│']
        };
        self.fill(area, ' ', ink);
        for side in [x, x + w - 1] {
            self.fill(Area(side, y, 1, h), vt, ink);
        }
        for (row, l, r) in [(y, tl, tr), (y + h - 1, bl, br)] {
            self.fill(Area(x + 1, row, w - 2, 1), hz, ink);
            self.fill(Area(x, row, 1, 1), l, ink);
            self.fill(Area(x + w - 1, row, 1, 1), r, ink);
        }
        if !title.is_empty() {
            self.center(x + 2, y, w - 4, &format!(" {title} "), ink);
        }
    }
    pub fn shadow(&mut self, Area(x, y, w, h): Area) {
        for row in y + 1..(y + h + 1).min(self.h) {
            for col in x + 2..(x + w + 2).min(self.w) {
                self.cells[row * self.w + col].1 = (DARK, BLACK);
            }
        }
    }
    pub fn hit(&mut self, a: Area, act: A) {
        debug_assert!(a.0 + a.2 <= self.w && a.1 + a.3 <= self.h);
        self.hits.push((a, act))
    }
    pub fn at(&self, x: usize, y: usize) -> Option<&A> {
        self.hits
            .iter()
            .rev()
            .find(|(a, _)| a.contains(x, y))
            .map(|(_, a)| a)
    }
    pub fn paint(&self, ui: &Ui, atlas: &mut Option<Atlas>, r: Rect) {
        let cw = r.width() / self.w as f32;
        let ch = r.height() / self.h as f32;
        let short = ch * ui.ctx().pixels_per_point() < 14. || cw / ch > 0.81;
        if atlas.as_ref().is_none_or(|a| a.short != short) {
            *atlas = Some(Atlas::new(ui.ctx(), short));
        }
        let atlas = atlas.as_ref().unwrap();
        let mut mesh = Mesh::with_texture(atlas.image.id());
        let pixel = ui.ctx().pixels_per_point();
        let pos = |x: usize, y: usize| {
            ((r.min.to_vec2() + vec2(x as f32 * cw, y as f32 * ch)) * pixel)
                .round()
                .to_pos2()
                / pixel
        };
        for (i, &(c, (fg, bg))) in self.cells.iter().enumerate() {
            let (x, y) = (i % self.w, i / self.w);
            let rect = Rect::from_min_max(pos(x, y), pos(x + 1, y + 1));
            mesh.add_rect_with_uv(rect, atlas.uv[&'█'], color(bg));
            if c != ' ' {
                mesh.add_rect_with_uv(
                    rect,
                    *atlas.uv.get(&c).unwrap_or(&atlas.uv[&'?']),
                    color(fg),
                );
            }
        }
        ui.painter().add(mesh);
    }
}
pub struct Atlas {
    short: bool,
    image: TextureHandle,
    uv: HashMap<char, Rect>,
}
impl Atlas {
    fn new(ctx: &Context, short: bool) -> Self {
        let (font, h) = if short {
            (include_str!("unscii-8.hex"), 8)
        } else {
            (include_str!("unscii-16.hex"), 16)
        };
        let mut pixels = ColorImage::filled(
            [512, font.lines().count().div_ceil(64) * h],
            Color32::TRANSPARENT,
        );
        let extent = vec2(512., pixels.size[1] as f32);
        let mut uv = HashMap::new();
        for (i, line) in font.lines().enumerate() {
            let (id, hex) = line.split_once(':').unwrap();
            let c = char::from_u32(u32::from_str_radix(id, 16).unwrap()).unwrap();
            let x = i % 64 * 8;
            let y = i / 64 * h;
            for row in 0..h {
                let bits = u8::from_str_radix(&hex[row * 2..row * 2 + 2], 16).unwrap();
                for col in 0..8 {
                    if bits & (128 >> col) != 0 {
                        pixels[(x + col, y + row)] = Color32::WHITE;
                    }
                }
            }
            uv.insert(
                c,
                Rect::from_min_size(
                    (vec2(x as f32, y as f32) / extent).to_pos2(),
                    vec2(8., h as f32) / extent,
                ),
            );
        }
        Self {
            short,
            image: ctx.load_texture("Unscii", pixels, TextureOptions::NEAREST),
            uv,
        }
    }
}
