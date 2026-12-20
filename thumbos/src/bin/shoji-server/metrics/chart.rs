use super::*;
const GREEN: Color32 = Color32::from_rgb(72, 255, 119);
const GOLD: Color32 = Color32::from_rgb(255, 225, 82);
const GRID: Color32 = Color32::from_rgb(19, 81, 58);
const DARK: Color32 = Color32::from_rgb(4, 18, 16);
const ERROR: Color32 = Color32::from_rgb(155, 30, 24);
fn text(p: &Painter, at: Pos2, align: Align2, s: impl ToString, size: f32, ink: Color32) {
    p.text(at, align, s, FontId::monospace(size), ink);
}
fn line(p: &Painter, a: Pos2, b: Pos2, color: Color32) {
    p.line_segment([a, b], Stroke::new(1.0_f32, color));
}
fn panel(ui: &Ui, r: Rect, fill: Color32, raised: bool) {
    ui.painter().rect_filled(r, 0., fill);
    ui.painter()
        .rect_stroke(r, 0., Stroke::new(1.0_f32, BLACK), StrokeKind::Inside);
    if raised {
        bevel(ui.painter(), r, false);
    }
}

impl Monitor {
    pub(super) fn graphical(&mut self, ctx: &Context) {
        let era = self.era;
        let early = matches!(era, Era::W1 | Era::W2);
        let bg = era.face();
        let inset = if fusuma::embedded(ctx) {
            0
        } else if era == Era::W1 {
            2
        } else {
            14
        };
        CentralPanel::default()
            .frame(Frame::NONE.fill(era.wall()).inner_margin(inset))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                panel(ui, r, bg, !early);
                let r = r.shrink(5.);
                let cap = r.with_max_y(r.top() + 30.);
                let p = ui.painter();
                p.rect_filled(
                    cap,
                    0.,
                    if early {
                        Color32::from_rgb(0, 0, 185)
                    } else {
                        NAVY
                    },
                );
                let mark = cap.left_center() + vec2(7., 0.);
                for (i, h) in [6., 12., 9., 18.].into_iter().enumerate() {
                    p.rect_filled(
                        Rect::from_min_size(mark + vec2(i as f32 * 5., 9. - h), vec2(3., h)),
                        0.,
                        GREEN,
                    );
                }
                p.text(
                    cap.left_center() + vec2(36., 0.),
                    Align2::LEFT_CENTER,
                    "HouseMetrics    —    System Monitor",
                    FontId::proportional(18.),
                    WHITE,
                );
                let state = self.state();
                let lamp = if state == "LIVE" {
                    GREEN
                } else if state == "OFFLINE" {
                    Color32::LIGHT_RED
                } else {
                    GOLD
                };
                let width = state.len() as f32 * 9.5;
                p.circle_filled(cap.right_center() - vec2(width + 20., 0.), 4.5, lamp);
                text(
                    p,
                    cap.right_center() - vec2(10., 0.),
                    Align2::RIGHT_CENTER,
                    state,
                    15.,
                    WHITE,
                );
                let menu = Rect::from_min_size(cap.left_bottom(), vec2(cap.width(), 37.));
                let face = match era {
                    Era::W1 => GOLD,
                    Era::W2 => Color32::from_rgb(100, 255, 255),
                    _ => bg,
                };
                p.rect_filled(menu, 0., face);
                line(p, menu.left_bottom(), menu.right_bottom(), BLACK);
                let mut bar = ui.new_child(
                    UiBuilder::new()
                        .max_rect(menu.shrink2(vec2(6., 2.)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                bar.label("Board");
                let host = self.selected().map_or("Select", Metric::source).to_owned();
                ComboBox::from_id_salt("board")
                    .width(186.)
                    .selected_text(&host)
                    .show_ui(&mut bar, |ui| {
                        for s in self.sources() {
                            if ui.selectable_label(host == s, &s).clicked() {
                                self.source(&s);
                            }
                        }
                    });
                bar.label("History");
                ComboBox::from_id_salt("time")
                    .width(91.)
                    .selected_text(WINDOWS[self.want.range].0)
                    .show_ui(&mut bar, |ui| {
                        for (idx, (label, _)) in WINDOWS.iter().enumerate() {
                            if ui
                                .selectable_label(idx == self.want.range, *label)
                                .clicked()
                            {
                                self.range(idx);
                            }
                        }
                    });
                bar.separator();
                if era.control(&mut bar, "Refresh", !self.busy).clicked() {
                    self.refresh(false);
                }
                if era
                    .control(&mut bar, if self.paused { "Resume" } else { "Pause" }, true)
                    .clicked()
                {
                    self.pause();
                }
                bar.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if era.control(ui, "Browser", true).clicked() {
                        self.browser(ctx);
                    }
                    ui.menu_button("Style", |ui| {
                        for (i, e) in Era::ALL.into_iter().enumerate() {
                            if ui
                                .selectable_label(
                                    e == era,
                                    format!("{}     Ctrl+{}", e.id(), i + 1),
                                )
                                .clicked()
                            {
                                self.style(ctx, e);
                                ui.close();
                            }
                        }
                    });
                });
                let status = r.with_min_y(r.bottom() - 29.);
                let p = ui.painter_at(status);
                if !early {
                    bevel(&p, status, true);
                } else {
                    p.rect_filled(status, 0., Color32::from_rgb(255, 169, 135));
                }
                text(
                    &p,
                    status.left_center() + vec2(9., 0.),
                    Align2::LEFT_CENTER,
                    self.status(),
                    14.,
                    if self.err.is_some() { ERROR } else { BLACK },
                );
                let content = Rect::from_min_max(
                    menu.left_bottom() + vec2(4., 8.),
                    status.right_top() - vec2(4., 8.),
                );
                let split = content.left() + (content.width() * 0.335).clamp(305., 390.);
                let left = content.with_max_x(split);
                let right = content.with_min_x(split + 9.);
                self.table(ui, left);
                self.plot(ui, right);
            });
    }
    fn table(&mut self, ui: &mut Ui, r: Rect) {
        panel(ui, r, WHITE, false);
        let head = r.shrink(1.).with_max_y(r.top() + 28.);
        let p = ui.painter();
        p.rect_filled(head, 0., NAVY);
        let ids = self.metrics();
        text(
            p,
            head.left_center() + vec2(9., 0.),
            Align2::LEFT_CENTER,
            format!("Counters ({})", ids.len()),
            15.,
            WHITE,
        );
        text(
            p,
            head.right_center() - vec2(12., 0.),
            Align2::RIGHT_CENTER,
            "Latest",
            15.,
            WHITE,
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
            head.left_bottom(),
            r.right_bottom() - vec2(1., 1.),
        )));
        child.spacing_mut().item_spacing.y = 0.;
        ScrollArea::vertical()
            .id_salt("counters")
            .show(&mut child, |ui| {
                for (n, i) in ids.into_iter().enumerate() {
                    let m = &self.list()[i];
                    let active = m.key == self.want.key;
                    let (row, click) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::click());
                    let p = ui.painter_at(row);
                    let (bg, fg) = if active {
                        (NAVY, WHITE)
                    } else if click.hovered() {
                        (Color32::from_rgb(215, 230, 255), BLACK)
                    } else if n % 2 == 1 {
                        (Color32::from_gray(241), BLACK)
                    } else {
                        (WHITE, BLACK)
                    };
                    p.rect_filled(row, 0., bg);
                    let label = m.format(m.last_v);
                    let width = (label.chars().count() as f32 * 8.5 + 13.).min(row.width() * 0.47);
                    let color = if stale(m.last_t) {
                        if active { GOLD } else { ERROR }
                    } else {
                        fg
                    };
                    p.text(
                        row.left_center() + vec2(9., 0.),
                        Align2::LEFT_CENTER,
                        shorten(&m.label(), ((row.width() - width - 9.) / 8.4) as usize),
                        FontId::monospace(14.),
                        fg,
                    );
                    text(
                        &p,
                        row.right_center() - vec2(9., 0.),
                        Align2::RIGHT_CENTER,
                        label,
                        14.,
                        color,
                    );
                    if active
                        && ui
                            .input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp))
                    {
                        click.scroll_to_me(None);
                    }
                    if click
                        .on_hover_text(format!(
                            "{}\n{} UTC   •   {} ago",
                            m.key,
                            clock(m.last_t),
                            age(m.last_t)
                        ))
                        .clicked()
                    {
                        self.select(i);
                    }
                }
            });
    }
    fn plot(&self, ui: &mut Ui, r: Rect) {
        panel(ui, r, DARK, false);
        let p = ui.painter_at(r);
        let Some(m) = self.selected() else {
            text(
                &p,
                r.center(),
                Align2::CENTER_CENTER,
                match self.state() {
                    "CONNECTING" => "Connecting to collector…",
                    "OFFLINE" => "Offline   •   F5 to retry",
                    _ => "No series available",
                },
                16.,
                WHITE,
            );
            return;
        };
        let top = r.left_top() + vec2(16., 21.);
        p.text(
            top,
            Align2::LEFT_CENTER,
            m.label(),
            FontId::proportional(20.),
            WHITE,
        );
        let current = if stale(m.last_t) || self.err.is_some() {
            GOLD
        } else {
            GREEN
        };
        text(
            &p,
            r.right_top() + vec2(-16., 22.),
            Align2::RIGHT_CENTER,
            m.format(m.last_v),
            22.,
            current,
        );
        text(
            &p,
            top + vec2(0., 27.),
            Align2::LEFT_CENTER,
            format!("{}   /   {}", m.source(), m.field),
            13.,
            Color32::LIGHT_GRAY,
        );
        text(
            &p,
            r.right_top() + vec2(-16., 48.),
            Align2::RIGHT_CENTER,
            format!("{} ago", age(m.last_t)),
            13.,
            current,
        );
        let Some(h) = self.history() else {
            text(
                &p,
                r.center(),
                Align2::CENTER_CENTER,
                if self.err.is_some() {
                    "Unavailable"
                } else {
                    "Loading…"
                },
                16.,
                WHITE,
            );
            return;
        };
        let area = Rect::from_min_max(
            r.left_top() + vec2(111., 78.),
            r.right_bottom() - vec2(42., 122.),
        );
        let (low, high) = h.scale();
        let x = |t| area.left() + area.width() * h.fraction(t);
        let y = |v: f64| area.bottom() - area.height() * ((v - low) / (high - low)) as f32;
        for i in 0..=8 {
            let f = i as f32 / 8.;
            let xx = area.left() + area.width() * f;
            let yy = area.bottom() - area.height() * f;
            line(&p, pos2(xx, area.top()), pos2(xx, area.bottom()), GRID);
            line(&p, pos2(area.left(), yy), pos2(area.right(), yy), GRID);
            if i % 2 == 0 {
                let t = h.from + (h.to - h.from) * (i as u64) / 8;
                text(
                    &p,
                    pos2(xx, area.bottom() + 17.),
                    Align2::CENTER_CENTER,
                    clock(t),
                    13.,
                    Color32::LIGHT_GRAY,
                );
                text(
                    &p,
                    pos2(area.left() - 9., yy),
                    Align2::RIGHT_CENTER,
                    m.format(low + (high - low) * f as f64),
                    13.,
                    Color32::LIGHT_GRAY,
                );
            }
        }
        let graph = p.with_clip_rect(area.expand(4.));
        let mut prev = None;
        for point in &h.samples {
            let v = pos2(x(point.t), y(point.avg));
            if let Some((t, a)) = prev
                && point.t.saturating_sub(t) <= 90_000.max(2 * h.step)
            {
                graph.line_segment([a, v], Stroke::new(2.0_f32, GREEN));
            }
            if h.step > 0 {
                graph.line_segment(
                    [pos2(v.x, y(point.min)), pos2(v.x, y(point.max))],
                    Stroke::new(2.0_f32, Color32::LIGHT_BLUE),
                );
            }
            if h.samples.len() < 80 {
                graph.circle_filled(v, 2.6, GREEN);
            }
            prev = Some((point.t, v));
        }
        if h.samples.is_empty() {
            text(
                &p,
                area.center(),
                Align2::CENTER_CENTER,
                "No readings in this range",
                15.,
                GOLD,
            );
        }
        let mut pick = h.samples.last();
        if let Some(mouse) = ui
            .ctx()
            .pointer_hover_pos()
            .filter(|pos| area.contains(*pos))
        {
            pick = h.samples.iter().min_by(|a, b| {
                (x(a.t) - mouse.x)
                    .abs()
                    .total_cmp(&(x(b.t) - mouse.x).abs())
            });
            if let Some(sample) = pick {
                line(
                    &p,
                    pos2(x(sample.t), area.top()),
                    pos2(x(sample.t), area.bottom()),
                    GOLD,
                );
                p.circle_filled(pos2(x(sample.t), y(sample.avg)), 4., GOLD);
            }
        }
        let legend = r.left_bottom() + vec2(15., -69.);
        if let Some(sample) = pick {
            let s = if h.step == 0 {
                format!(
                    "{} UTC   {}   /   {} samples",
                    clock(sample.t),
                    m.format(sample.avg),
                    h.samples.len()
                )
            } else {
                format!(
                    "{} UTC   Avg {}   /   {} samples   /   {}s buckets",
                    clock(sample.t),
                    m.format(sample.avg),
                    sample.n,
                    h.step / 1000
                )
            };
            text(&p, legend, Align2::LEFT_CENTER, s, 14., GOLD);
        }
        line(
            &p,
            legend + vec2(0., 20.),
            r.right_bottom() - vec2(15., 49.),
            GRID,
        );
        let (min, max) = h.bounds();
        let stats = if h.samples.is_empty() {
            "Time axis in UTC".into()
        } else {
            format!(
                "Low {}    High {}    {}",
                m.format(min),
                m.format(max),
                if h.step > 0 { "Avg + range" } else { "Raw" }
            )
        };
        text(
            &p,
            legend + vec2(0., 44.),
            Align2::LEFT_CENTER,
            stats,
            14.,
            WHITE,
        );
    }
}
fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!(
            "{}…",
            s.chars().take(n.saturating_sub(1)).collect::<String>()
        )
    } else {
        s.into()
    }
}
