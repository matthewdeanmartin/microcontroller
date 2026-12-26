//! A damped 1-D wave surface with reflecting ends. No per-frame flash writes.
use super::r#type::{width, Canvas};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const N: usize = 41;
const SKY: u32 = 0x0a1026;
const MINT: u32 = 0x71f9e7;
pub struct Tide {
    pub active: bool,
    pub accel: Option<[i16; 3]>,
    pub samples: u32,
    activity: Instant,
    last: Instant,
    sync: Option<(u64, Instant)>,
    h: [f32; N],
    velocity: [f32; N],
    slope: f32,
    speed: f32,
    frame: u32,
}
impl Default for Tide {
    fn default() -> Self {
        Self {
            active: false,
            accel: None,
            samples: 0,
            activity: Instant::now(),
            last: Instant::now(),
            sync: None,
            h: [0.; N],
            velocity: [0.; N],
            slope: 0.,
            speed: 0.,
            frame: 0,
        }
    }
}
impl Tide {
    pub fn wake(&mut self) -> bool {
        self.activity = Instant::now();
        std::mem::take(&mut self.active)
    }
    pub fn sync(&mut self, time: u64) {
        if (1767225600..4102444800).contains(&time) {
            self.sync = Some((time, Instant::now()))
        }
    }
    pub fn now(&self) -> Option<u64> {
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|t| t.as_secs());
        epoch
            .filter(|t| (1767225600..4102444800).contains(t))
            .or_else(|| self.sync.map(|(base, t)| base + t.elapsed().as_secs()))
    }
    pub fn due(&mut self, reading: bool) -> bool {
        if self.activity.elapsed().as_secs() >= if reading { 240 } else { 90 } {
            self.active = true
        }
        if !self.active || self.last.elapsed().as_millis() < 90 {
            return false;
        }
        self.last = Instant::now();
        self.advance();
        true
    }
    fn advance(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        // On this portrait panel X is vertical. A lower right edge gives
        // negative Y, so water climbs that side (smaller screen row).
        let target = self.accel.map_or(0., |[x, y, z]| {
            let side = y as f32;
            // Dead band covers the measured level offset, both face-up and
            // upright. Include Z so pitching the board alone stays level.
            let rise = (side.abs() - 580.).max(0.) * side.signum();
            let down = ((x as f32).powi(2) + (z as f32).powi(2)).sqrt().max(2048.);
            (120. * rise / down).clamp(-50., 50.)
        });
        let force = (target - self.slope) * 0.115;
        self.speed = (self.speed + force) * 0.84;
        self.slope = (self.slope + self.speed).clamp(-58., 58.);
        let f = self.frame as f32;
        let ripple = 0.26 * (f * 0.19).sin() + 0.13 * (f * 0.34).cos() + force.clamp(-3., 3.) * 0.6;
        self.velocity[0] -= ripple;
        self.velocity[N - 1] += ripple;
        for i in 0..N {
            let left = self.h[i.saturating_sub(1)];
            let right = self.h[(i + 1).min(N - 1)];
            self.velocity[i] = (self.velocity[i] + 0.39 * (left + right - 2. * self.h[i])
                - 0.015 * self.h[i])
                * 0.962;
        }
        for i in 0..N {
            self.h[i] = (self.h[i] + self.velocity[i]).clamp(-14., 14.)
        }
    }
    pub fn render(&self) -> Vec<u8> {
        self.scene(self.now())
    }
    fn scene(&self, time: Option<u64>) -> Vec<u8> {
        let mut c = Canvas::new(SKY);
        let (date, clock, secs) = time
            .map(eastern)
            .unwrap_or_else(|| ("WAITING FOR TIME".into(), "--:--".into(), 0));
        let center = |c: &mut Canvas, y, s: &str, color| {
            c.text((240 - width(s, 0)) / 2, y, s, 0, color, SKY)
        };
        center(&mut c, 24, &date, MINT);
        let mut x = 18;
        for digit in clock.bytes() {
            if digit == b':' {
                for y in [53, 75] {
                    c.rect(x + 2, y, 7, 7, if secs % 2 == 0 { MINT } else { 0x295273 })
                }
                x += 21;
            } else {
                let glyph = if digit == b'-' {
                    [0, 0, 0, 31, 0, 0, 0]
                } else {
                    DIGITS[(digit - b'0') as usize]
                };
                for (y, bits) in glyph.iter().enumerate() {
                    for j in 0..5 {
                        if bits & (16 >> j) != 0 {
                            c.rect(x + j * 8, 39 + y as i32 * 8, 8, 8, 0xfff4d8)
                        }
                    }
                }
                x += 47;
            }
        }
        for i in 0..60 {
            c.rect(
                i * 4,
                109,
                3,
                if i % 5 == 0 { 5 } else { 2 },
                if i <= secs && time.is_some() {
                    MINT
                } else {
                    0x294365
                },
            );
        }
        for y in 116..263 {
            c.rect(0, y, 240, 1, blend(SKY, 0xb1408e, (y - 116) as u32, 147))
        }
        for i in 0..42 {
            c.rect(
                (i * 67 + 9) % 240,
                119 + (i * 23 % 57),
                if i % 7 == 0 { 2 } else { 1 },
                1,
                0xab9ccc,
            )
        }
        // Striped sunset behind a silhouetted port.
        for dy in -37..38i32 {
            if dy > 0 && dy % 7 < 2 {
                continue;
            }
            let w = ((37 * 37 - dy * dy) as f32).sqrt() as i32;
            c.rect(
                139 - w,
                177 + dy,
                w * 2 + 1,
                1,
                blend(0xffe393, 0xff4a83, (dy + 37) as u32, 74),
            );
        }
        for (x, y, w) in [
            (0, 176, 23),
            (21, 151, 19),
            (40, 173, 20),
            (60, 194, 32),
            (90, 201, 13),
            (180, 180, 18),
            (198, 166, 25),
            (220, 146, 20),
        ] {
            c.rect(x, y, w, 285 - y, 0x121334);
            c.rect(x + 6, y - 10, 2, 10, 0x101232);
            c.rect(x + 6, y - 11, 2, 2, 0xff7ba4);
            for dy in (5..55).step_by(7) {
                for dx in (3..w - 2).step_by(5) {
                    if (x + dx * 3 + dy) % 5 < 2 {
                        c.rect(
                            x + dx,
                            y + dy,
                            2,
                            3,
                            if x % 2 == 0 { 0x497393 } else { 0xf5a678 },
                        )
                    }
                }
            }
        }
        let t = self.frame as f32;
        for x in 0..240i32 {
            let i = (x / 6) as usize;
            let f = (x % 6) as f32 / 6.;
            let offset =
                self.h[i] * (1. - f) + self.h[i + 1] * f + self.slope * (x as f32 - 119.5) / 120.;
            let y = 210 + offset as i32;
            let back = 203 + (offset * 0.78 + 3. * (x as f32 * 0.07 + t * 0.11).sin()) as i32;
            c.rect(x, back, 1, 320 - back, 0x237a9c);
            c.rect(x, y, 1, 320 - y, 0x0f4f77);
            c.rect(x, y, 1, 2, MINT);
            c.rect(x, y + 4, 1, 2, 0x28babb);
        }
        for y in 0..57 {
            c.rect(0, 263 + y, 240, 1, blend(0x0f4f77, 0x091736, y as u32, 56))
        }
        for i in 0..34 {
            let x = (i * 71 + 14) % 235;
            let y = 216 + (i * 19 % 90);
            let i0 = (x / 6) as usize;
            if y > 218 + (self.h[i0] + self.slope * (x as f32 - 119.5) / 120.) as i32 {
                c.rect(
                    x + (4. * (t * 0.15 + i as f32).sin()) as i32,
                    y,
                    5 + i % 10,
                    1,
                    0x2e85a2,
                )
            }
        }
        for i in 0..13 {
            let y = 220 + i * 6;
            let x = 139 + (12. * (t * 0.2 + i as f32 * 1.7).sin()) as i32;
            let w = 24 - i;
            if y > 220 + (self.slope * 0.42).max(0.) as i32 {
                c.rect(x - w / 2, y, w, 2, blend(0xffaf81, 0x164269, i as u32, 13));
            }
        }
        c.0
    }
}
fn blend(a: u32, b: u32, t: u32, d: u32) -> u32 {
    let ch = |i: u32| ((((a >> i) & 255) * (d - t) + ((b >> i) & 255) * t) / d) << i;
    ch(16) | ch(8) | ch(0)
}
const DIGITS: [[u8; 7]; 10] = [
    [14, 17, 17, 17, 17, 17, 14],
    [4, 12, 4, 4, 4, 4, 14],
    [30, 1, 1, 14, 16, 16, 31],
    [30, 1, 1, 14, 1, 1, 30],
    [2, 6, 10, 18, 31, 2, 2],
    [31, 16, 16, 30, 1, 1, 30],
    [14, 16, 16, 30, 17, 17, 14],
    [31, 1, 2, 4, 8, 8, 8],
    [14, 17, 17, 14, 17, 17, 14],
    [14, 17, 17, 15, 1, 1, 14],
];
// Household time, US Eastern. Days since 1970, Gregorian years 2026–2099.
fn local_parts(epoch: u64) -> (u64, u64, u64) {
    let mut day = epoch / 86400;
    let mut year = 1970;
    loop {
        let n = if year % 4 == 0 { 366 } else { 365 };
        if day < n {
            break;
        }
        day -= n;
        year += 1;
    }
    let start = epoch / 86400 - day;
    let leap = u64::from(year % 4 == 0);
    let sunday = |d: u64| d + (7 - (d + 4) % 7) % 7;
    let spring = sunday(start + 59 + leap + 7) * 86400 + 7 * 3600;
    let fall = sunday(start + 304 + leap) * 86400 + 6 * 3600;
    let local = epoch
        - if (spring..fall).contains(&epoch) {
            14400
        } else {
            18000
        };
    (local, start, leap)
}
pub fn day(epoch: u64) -> u64 {
    local_parts(epoch).0 / 86400
}
fn eastern(epoch: u64) -> (String, String, i32) {
    let (local, start, leap) = local_parts(epoch);
    let mut d = local / 86400;
    let weekday = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"][((d + 4) % 7) as usize];
    let (mut mo, mut n) = (0, 0);
    if d < start {
        mo = 11;
        n = 31;
    } else {
        d -= start;
        for (i, len) in [31, 28 + leap, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
            .into_iter()
            .enumerate()
        {
            if d < len {
                mo = i;
                n = d + 1;
                break;
            }
            d -= len
        }
    }
    let month = [
        "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
    ][mo];
    (
        format!("{weekday}   /   {month} {n:02}"),
        format!("{:02}:{:02}", local / 3600 % 24, local / 60 % 60),
        (local % 60) as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eastern_transitions() {
        assert_eq!(eastern(1772953199).1, "01:59");
        assert_eq!(eastern(1772953200).1, "03:00");
        assert_eq!(eastern(1793512799).1, "01:59");
        assert_eq!(eastern(1793512800).1, "01:00");
        assert_eq!(
            eastern(1797810551),
            ("SUN   /   DEC 20".into(), "18:49".into(), 11)
        );
    }
    #[test]
    fn measured_portrait_roll() {
        let mut water = Tide::default();
        for (sample, expected) in [
            ([7907, 30, -641], 0),
            ([7976, 402, -631], 0),
            ([5902, -4685, -2374], -50),
            ([5902, 4685, -2374], 50),
            ([-405, 522, 8128], 0),
            ([-544, 551, -8262], 0),
        ] {
            water.accel = Some(sample);
            for _ in 0..120 {
                water.advance()
            }
            assert!((water.slope - expected as f32).abs() < 0.1);
        }
    }
    #[test]
    fn bounded_motion() {
        let mut water = Tide::default();
        for i in 0..800 {
            water.accel = Some([6200, if i % 80 < 40 { -4500 } else { 4500 }, 0]);
            water.advance();
            assert!(water.h.iter().all(|n| n.abs() <= 14.));
        }
        assert!(water.slope > 25.);
        std::fs::create_dir_all(".local").unwrap();
        std::fs::write(".local/preview4.rgb", water.scene(Some(1797810551))).unwrap();
    }
}
