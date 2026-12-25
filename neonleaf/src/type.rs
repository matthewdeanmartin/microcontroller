//! Glyph metrics, pagination and scan conversion use the same integer advances.
use std::sync::OnceLock;

#[derive(Clone, Copy, Default)]
struct Glyph {
    advance: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    pixels: &'static [u8],
}
static FONTS: OnceLock<Vec<Vec<Glyph>>> = OnceLock::new();
type Atlas = Vec<Vec<Glyph>>;
static EXTRA: [OnceLock<Atlas>; 2] = [OnceLock::new(), OnceLock::new()];
pub fn installed() -> [bool; 2] {
    [EXTRA[0].get().is_some(), EXTRA[1].get().is_some()]
}
pub fn install(pack: usize, bytes: Vec<u8>) -> bool {
    use sha2::{Digest, Sha256};
    let Some(slot) = EXTRA.get(pack) else {
        return false;
    };
    if format!("{:x}", Sha256::digest(&bytes)) != [env!("ANDIKA"), env!("ALEGREYA")][pack] {
        return false;
    }
    // Only two fixed, build-verified atlases can ever enter this cache.
    slot.get_or_init(|| tables(bytes.leak()));
    true
}
fn tables(mut data: &'static [u8]) -> Atlas {
    let mut tables = vec![];
    while !data.is_empty() {
        let code = u16::from_le_bytes([data[0], data[1]]) as usize;
        if code == 32 {
            tables.push(vec![Glyph::default(); 267]);
        }
        let len = (data[5] as usize * data[6] as usize).div_ceil(2);
        tables.last_mut().unwrap()[index(char::from_u32(code as u32).unwrap())] = Glyph {
            advance: data[2] as i32,
            x: data[3] as i8 as i32,
            y: data[4] as i8 as i32,
            w: data[5] as i32,
            h: data[6] as i32,
            pixels: &data[7..7 + len],
        };
        data = &data[7 + len..];
    }
    tables
}
fn glyph(size: usize, c: char) -> Glyph {
    let builtin = FONTS.get_or_init(|| tables(include_bytes!("../fonts/lora.atlas")));
    let (fonts, size) = if size < 16 {
        (builtin, size)
    } else {
        (EXTRA[size / 4 - 4].get().unwrap_or(builtin), size % 4)
    };
    let g = fonts[size][index(c)];
    if g.advance == 0 {
        fonts[size][63]
    } else {
        g
    }
}
fn index(c: char) -> usize {
    if (c as usize) < 256 {
        c as usize
    } else {
        "‘’“”–—…€•œŒ"
            .chars()
            .position(|x| x == c)
            .map_or(63, |i| 256 + i)
    }
}
pub fn width(s: &str, size: usize) -> i32 {
    s.chars().map(|c| glyph(size, c).advance).sum()
}
pub fn short(s: &str, size: usize, w: i32) -> String {
    if width(s, size) <= w {
        return s.to_string();
    }
    let mut remain = w - width("…", size);
    let mut out: String = s
        .chars()
        .take_while(|c| {
            remain -= glyph(size, *c).advance;
            remain >= 0
        })
        .collect();
    out.push('…');
    out
}
use crate::style::Layout;
fn row(text: &str, l: Layout) -> usize {
    let mut w = 0;
    let mut space = 0;
    for (i, c) in text.char_indices() {
        if c == '\n' {
            return i + 1;
        }
        if c.is_whitespace() {
            space = i + c.len_utf8()
        }
        w += glyph(l.style.font(), c).advance + l.style.0[6] as i32;
        if w > l.width() - l.style.margin() * 2 {
            return if space > 0 { space } else { i };
        }
    }
    text.len()
}
pub fn page(text: &str, l: Layout, mut emit: impl FnMut(&str, i32)) -> usize {
    let mut at = 0;
    let mut y = l.top();
    let h = l.style.height();
    while at < text.len() && y + h <= l.bottom() {
        let n = row(&text[at..], l);
        let s = &text[at..at + n];
        emit(s.trim_end(), y + h - 6);
        y += h;
        at += n;
        if s.ends_with('\n') {
            if l.style.0[5] == 1 {
                y += 6
            }
            if l.style.0[5] == 2 {
                while text.as_bytes().get(at) == Some(&b'\n') {
                    at += 1
                }
            }
        }
    }
    while text.as_bytes().get(at) == Some(&b'\n') {
        at += 1
    }
    at
}
pub fn paginate(text: &str, l: Layout) -> Vec<u32> {
    let mut pages = Vec::new();
    let mut at = 0;
    while at < text.len() {
        pages.push(at as u32);
        at += page(&text[at..], l, |_, _| {});
    }
    pages
}
pub fn lines(text: &str, l: Layout) -> Vec<String> {
    let mut out = vec![];
    page(text, l, |line, _| out.push(line.to_owned()));
    out
}
pub struct Canvas(pub Vec<u8>, pub i32);
fn rgb(c: u32) -> [u8; 2] {
    ((((c >> 8) & 0xf800) | ((c >> 5) & 0x7e0) | ((c >> 3) & 31)) as u16).to_be_bytes()
}
fn mix(bg: u32, fg: u32, a: u32) -> u32 {
    let channel = |n: u32| ((((bg >> n) & 255) * (15 - a) + ((fg >> n) & 255) * a) / 15) << n;
    channel(16) | channel(8) | channel(0)
}
impl Canvas {
    pub fn new(bg: u32) -> Self {
        Self(rgb(bg).repeat(240 * 320), 240)
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let pix = rgb(c);
        for row in y.max(0)..(y + h).min(76800 / self.1) {
            for col in x.max(0)..(x + w).min(self.1) {
                let p = ((row * self.1 + col) * 2) as usize;
                self.0[p..p + 2].copy_from_slice(&pix)
            }
        }
    }
    pub fn text(&mut self, mut x: i32, base: i32, s: &str, size: usize, fg: u32, bg: u32) {
        let palette: [_; 16] = std::array::from_fn(|i| rgb(mix(bg, fg, i as u32)));
        for c in s.chars() {
            let g = glyph(size, c);
            for i in 0..g.w * g.h {
                let b = g.pixels[i as usize / 2];
                let a = if i % 2 == 0 { b >> 4 } else { b & 15 };
                let col = x + g.x + i % g.w;
                let row = base + g.y + i / g.w;
                if a > 0 && (0..self.1).contains(&col) && (0..76800 / self.1).contains(&row) {
                    let p = ((row * self.1 + col) * 2) as usize;
                    self.0[p..p + 2].copy_from_slice(&palette[a as usize]);
                }
            }
            x += g.advance;
        }
    }

    pub fn body(&mut self, l: Layout, text: &str, fg: u32, bg: u32) {
        let style = l.style;
        page(text, l, |s, y| {
            let mut x = style.margin();
            for word in s.split_inclusive(char::is_whitespace) {
                let bold = if style.0[7] == 1 {
                    word.trim_end().chars().count().div_ceil(2)
                } else {
                    0
                };
                for (i, c) in word.chars().enumerate() {
                    let mut buf = [0; 4];
                    let letter = c.encode_utf8(&mut buf);
                    self.text(x, y, letter, style.font(), fg, bg);
                    if i < bold {
                        self.text(x + 1, y, letter, style.font(), fg, bg)
                    }
                    x += glyph(style.font(), c).advance + style.0[6] as i32;
                }
            }
        });
    }
    pub fn rotated(self, rot: usize) -> Vec<u8> {
        if rot == 0 {
            return self.0;
        }
        let mut pixels = vec![0; self.0.len()];
        for (i, p) in self.0.as_chunks::<2>().0.iter().enumerate() {
            let (x, y) = (i % 320, i / 320);
            let j = if rot == 1 {
                x * 240 + 239 - y
            } else {
                (319 - x) * 240 + y
            };
            pixels[j * 2..j * 2 + 2].copy_from_slice(p);
        }
        pixels
    }
}
