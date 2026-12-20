//! Same readings, ranges and commands through Shoji's character display.
use super::*;
use crate::dos::grid::{AQUA, Area, BLACK, BLUE, CYAN, GOLD, GRAY, Grid, LIME, Mode, WHITE};

#[derive(Clone, Copy)]
enum Cmd {
    Select(usize),
    Board,
    Window,
    Refresh,
    Pause,
    Grid,
    Style,
    Web,
}
impl Monitor {
    pub(super) fn cells(&mut self, ctx: &Context) {
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let rect = ui.max_rect();
            let (w, h) = self.dos.mode.dimensions(rect.size());
            let mut g = Grid::new(w, h);
            self.draw(&mut g);
            g.paint(ui, &mut self.dos.atlas, rect);
            let action = ctx.input(|i| {
                for (key, cmd) in [
                    (Key::F2, Cmd::Board),
                    (Key::F3, Cmd::Window),
                    (Key::F7, Cmd::Grid),
                    (Key::F8, Cmd::Style),
                    (Key::F9, Cmd::Web),
                ] {
                    if i.key_pressed(key) {
                        return Some(cmd);
                    }
                }
                if i.pointer.primary_clicked() {
                    let pos = i.pointer.hover_pos()? - rect.min;
                    return g
                        .at(
                            (pos.x * w as f32 / rect.width()) as usize,
                            (pos.y * h as f32 / rect.height()) as usize,
                        )
                        .copied();
                }
                None
            });
            if let Some(cmd) = action {
                match cmd {
                    Cmd::Select(i) => self.select(i),
                    Cmd::Board => {
                        let all = self.sources();
                        if let Some(current) = self.selected()
                            && let Some(i) = all.iter().position(|s| s == current.source())
                        {
                            self.source(&all[(i + 1) % all.len()]);
                        }
                    }
                    Cmd::Window => self.range((self.want.range + 1) % WINDOWS.len()),
                    Cmd::Refresh => self.refresh(false),
                    Cmd::Pause => self.pause(),
                    Cmd::Style => {
                        let i = Era::ALL.iter().position(|e| *e == self.era).unwrap();
                        self.style(ctx, Era::ALL[(i + 1) % Era::ALL.len()]);
                    }
                    Cmd::Grid => {
                        let i = Mode::ALL.iter().position(|m| *m == self.dos.mode).unwrap();
                        self.dos.set_grid(Mode::ALL[(i + 1) % Mode::ALL.len()]);
                    }
                    Cmd::Web => self.browser(ctx),
                }
                ctx.request_repaint();
            }
        });
    }
    fn draw(&self, g: &mut Grid<Cmd>) {
        let (w, h) = (g.w, g.h);
        let bar = (
            BLACK,
            if self.era == Era::Commander {
                CYAN
            } else {
                GRAY
            },
        );
        let fg = if self.era == Era::Commander {
            AQUA
        } else {
            WHITE
        };
        let ink = (fg, BLUE);
        let double = self.era != Era::Cow;
        g.fill(Area(0, 0, w, 1), ' ', bar);
        g.text(1, 0, 16, "HouseMetrics", bar);
        let host = self.selected().map_or("Collector", Metric::source);
        g.text(17, 0, w - 51, host, bar);
        g.hit(Area(17, 0, w - 51, 1), Cmd::Board);
        g.text(w - 33, 0, 10, WINDOWS[self.want.range].0, bar);
        g.hit(Area(w - 33, 0, 10, 1), Cmd::Window);
        g.text(w - 22, 0, 11, self.era.id(), bar);
        g.text(w - 11, 0, 10, self.state(), bar);
        let split = (w * 43 / 100).clamp(34, 54);
        g.border(Area(0, 1, split, h - 3), "Counters", ink, double);
        let ids = self.metrics();
        let pos = ids
            .iter()
            .position(|&i| self.list()[i].key == self.want.key)
            .unwrap_or_default();
        let len = h - 5;
        let first = pos.saturating_sub(len - 1);
        for (row, &id) in ids.iter().skip(first).take(len).enumerate() {
            let m = &self.list()[id];
            let color = if m.key == self.want.key {
                bar
            } else if stale(m.last_t) {
                (GOLD, BLUE)
            } else {
                ink
            };
            let y = row + 2;
            let a = Area(1, y, split - 2, 1);
            g.fill(a, ' ', color);
            g.text(2, y, split - 17, &m.label(), color);
            g.text(
                split - 15,
                y,
                14,
                &format!("{:>13}", m.format(m.last_v)),
                color,
            );
            g.hit(a, Cmd::Select(id));
        }
        let width = w - split;
        let x = split + 2;
        let n = width - 4;
        let label = self.selected().map_or("History".into(), Metric::label);
        g.border(Area(split, 1, width, h - 3), &label, ink, double);
        if let Some(m) = self.selected() {
            g.text(
                x,
                2,
                n,
                &format!(
                    "{}    {} UTC   {} ago",
                    m.format(m.last_v),
                    clock(m.last_t),
                    age(m.last_t)
                ),
                (GOLD, BLUE),
            );
        }
        let area = Area(x, 4, n, h - 11);
        g.fill(area, ' ', (GRAY, BLACK));
        if let (Some(m), Some(hist)) = (self.selected(), self.history())
            && !hist.samples.is_empty()
        {
            let (low, high) = hist.scale();
            let (min, max) = hist.bounds();
            let level = |v: f64| ((v - low) / (high - low) * (area.3 - 1) as f64).round() as usize;
            let col = |t: u64| (hist.fraction(t) * (n - 1) as f32).round() as usize;
            let mut prev: Option<(usize, u64, usize)> = None;
            for p in &hist.samples {
                let a = col(p.t);
                let b = level(p.avg);
                if let Some((last, t, y)) = prev
                    && p.t.saturating_sub(t) <= 90_000.max(2 * hist.step)
                {
                    for xx in last + 1..a {
                        g.text(x + xx, h - 8 - y, 1, "─", (LIME, BLACK));
                    }
                    if y != b {
                        for yy in y.min(b)..=y.max(b) {
                            g.text(x + a, h - 8 - yy, 1, "│", (LIME, BLACK));
                        }
                        g.text(
                            x + a,
                            h - 8 - y,
                            1,
                            if y < b { "┘" } else { "┐" },
                            (LIME, BLACK),
                        );
                    }
                }
                for yy in level(p.min)..=level(p.max) {
                    g.text(x + a, h - 8 - yy, 1, "│", (CYAN, BLACK));
                }
                g.text(x + a, h - 8 - b, 1, "■", (LIME, BLACK));
                prev = Some((a, p.t, b));
            }
            g.text(x, h - 7, 9, &clock(hist.from), ink);
            g.text(w - 10, h - 7, 8, &clock(hist.to), ink);
            g.center(x + 9, h - 7, n - 18, "UTC", ink);
            g.text(
                x,
                h - 5,
                n,
                &format!("Low {}   High {}", m.format(min), m.format(max)),
                (AQUA, BLUE),
            );
            g.text(
                x,
                h - 4,
                n,
                &format!(
                    "{} {}",
                    hist.samples.len(),
                    if hist.step > 0 {
                        "buckets, mean and range"
                    } else {
                        "raw readings"
                    }
                ),
                ink,
            );
        } else {
            g.center(
                x,
                h / 2,
                n,
                if self.busy {
                    "Loading..."
                } else {
                    "No readings in range"
                },
                (WHITE, BLACK),
            );
        }
        g.fill(Area(0, h - 2, w, 1), ' ', (GRAY, BLACK));
        let status = match (&self.page, &self.err) {
            (Some(p), None) => format!(
                "{} series   {} UTC   {} ms   {}   {}x{}",
                self.list().len(),
                clock(p.received),
                p.elapsed.as_millis(),
                if self.busy {
                    "Loading"
                } else if self.paused {
                    "Paused"
                } else {
                    "15s refresh"
                },
                w,
                h
            ),
            _ => self.status(),
        };
        g.text(1, h - 2, w - 2, &status, (GRAY, BLACK));
        let items = [
            ("F2 Board", Cmd::Board),
            ("F3 Range", Cmd::Window),
            ("F5 Read", Cmd::Refresh),
            (
                if self.paused { "F6 Resume" } else { "F6 Pause" },
                Cmd::Pause,
            ),
            ("F7 Grid", Cmd::Grid),
            ("F8 Style", Cmd::Style),
            ("F9 Web", Cmd::Web),
        ];
        g.fill(Area(0, h - 1, w, 1), ' ', bar);
        for (i, (title, cmd)) in items.into_iter().enumerate() {
            let x = i * w / items.len();
            let n = (i + 1) * w / items.len() - x;
            g.center(x, h - 1, n, title, bar);
            g.hit(Area(x, h - 1, n, 1), cmd);
        }
    }
}
