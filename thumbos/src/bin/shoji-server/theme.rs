use eframe::egui::*;
pub const TEAL: Color32 = Color32::from_rgb(0, 119, 121);
pub const NAVY: Color32 = Color32::from_rgb(1, 27, 116);
pub const SILVER: Color32 = Color32::from_rgb(203, 205, 207);
pub const WHITE: Color32 = Color32::WHITE;
pub const BLACK: Color32 = Color32::from_rgb(20, 23, 31);

pub fn setup(ctx: &Context) {
    ctx.set_visuals(Visuals::light());
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(6., 6.);
        s.spacing.button_padding = vec2(10., 5.);
        s.spacing.interact_size.y = 27.;
        s.visuals.override_text_color = Some(BLACK);
        s.visuals.window_corner_radius = CornerRadius::ZERO;
        s.visuals.window_fill = SILVER;
        s.visuals.extreme_bg_color = WHITE;
        s.visuals.selection.bg_fill = NAVY;
        s.visuals.selection.stroke = Stroke::new(1.0_f32, WHITE);
        for (style, size) in [
            (TextStyle::Body, 15.),
            (TextStyle::Button, 15.),
            (TextStyle::Small, 13.),
            (TextStyle::Monospace, 14.),
        ] {
            if style == TextStyle::Monospace {
                s.text_styles.insert(style, FontId::monospace(size));
            } else {
                s.text_styles.insert(style, FontId::proportional(size));
            }
        }
        let w = &mut s.visuals.widgets;
        for a in [
            &mut w.inactive,
            &mut w.hovered,
            &mut w.active,
            &mut w.open,
            &mut w.noninteractive,
        ] {
            a.corner_radius = CornerRadius::ZERO;
            a.expansion = 0.;
        }
    });
}
pub fn bevel(p: &Painter, r: Rect, down: bool) {
    let (light, shadow) = if down {
        (BLACK, WHITE)
    } else {
        (WHITE, Color32::from_gray(69))
    };
    p.line(
        vec![r.left_bottom(), r.left_top(), r.right_top()],
        Stroke::new(1.6_f32, light),
    );
    p.line(
        vec![r.right_top(), r.right_bottom(), r.left_bottom()],
        Stroke::new(1.6_f32, shadow),
    );
}
pub fn button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    if let Some(era) = super::fusuma::era(ui.ctx()) {
        use super::Era;
        if era.dos() {
            let (bg, fg) = match era {
                Era::Commander => (Color32::from_rgb(0, 0, 158), WHITE),
                Era::Turbo => (Color32::from_rgb(0, 125, 99), WHITE),
                _ => (WHITE, BLACK),
            };
            let b = Button::new(RichText::new(label).font(FontId::monospace(14.)).color(fg))
                .fill(bg)
                .stroke(Stroke::NONE);
            let response = ui.add_enabled(enabled, b);
            let r = response.rect;
            if response.hovered() || response.has_focus() {
                ui.painter().rect_stroke(
                    r.shrink(1.),
                    0.,
                    Stroke::new(1_f32, Color32::GOLD),
                    StrokeKind::Inside,
                );
            }
            if !response.is_pointer_button_down_on() {
                ui.painter()
                    .hline(r.x_range(), r.bottom(), Stroke::new(2_f32, BLACK));
            }
            return response;
        }
        if matches!(era, Era::W1 | Era::W2) {
            let bg = if era == Era::W1 {
                Color32::from_rgb(255, 255, 105)
            } else {
                Color32::from_rgb(123, 255, 255)
            };
            return ui.add_enabled(
                enabled,
                Button::new(RichText::new(label).color(BLACK))
                    .fill(bg)
                    .stroke(Stroke::new(1_f32, BLACK)),
            );
        }
    }
    let b = Button::new(RichText::new(label).color(BLACK))
        .fill(SILVER)
        .stroke(Stroke::NONE);
    let res = ui.add_enabled(enabled, b);
    bevel(ui.painter(), res.rect, res.is_pointer_button_down_on());
    if res.hovered() || res.has_focus() {
        ui.painter().rect_stroke(
            res.rect.shrink(3.),
            0.,
            Stroke::new(1.0_f32, NAVY),
            StrokeKind::Inside,
        );
    }
    res
}
pub fn icon(ui: &Ui, origin: Pos2, kind: &str) {
    let p = ui.painter();
    let block = |x: f32, y: f32, w: f32, h: f32, color| {
        p.rect_filled(
            Rect::from_min_size(origin + vec2(x, y), vec2(w, h)),
            0.,
            color,
        );
    };
    match kind {
        "calendar" => {
            block(1., 2., 20., 19., BLACK);
            block(2., 3., 18., 17., WHITE);
            block(2., 3., 18., 4., Color32::from_rgb(190, 27, 53));
            for x in [5., 15.] {
                block(x, 0., 2., 5., BLACK);
            }
            for y in [9., 13., 17.] {
                for x in [4., 8., 12., 16.] {
                    block(x, y, 2., 2., NAVY);
                }
            }
            block(11., 12., 4., 4., Color32::from_rgb(201, 24, 46));
        }
        "disk" => {
            block(0., 3., 22., 15., BLACK);
            block(1., 4., 20., 12., SILVER);
            block(2., 5., 18., 5., WHITE);
            block(3., 12., 10., 2., BLACK);
            block(16., 12., 3., 2., Color32::from_rgb(0, 160, 76));
        }
        "folder" => {
            block(0., 3., 10., 6., BLACK);
            block(0., 6., 22., 13., BLACK);
            block(1., 4., 8., 4., Color32::GOLD);
            block(1., 7., 20., 11., Color32::from_rgb(255, 203, 61));
            block(2., 8., 18., 2., Color32::from_rgb(255, 247, 160));
        }
        "chart" => {
            block(0., 0., 22., 20., BLACK);
            block(1., 1., 20., 18., WHITE);
            block(1., 1., 20., 3., NAVY);
            for (x, h, col) in [
                (3., 5., TEAL),
                (9., 11., NAVY),
                (15., 8., Color32::from_rgb(187, 43, 30)),
            ] {
                block(x, 17. - h, 4., h, col);
            }
        }
        "fleet" => {
            block(2., 9., 18., 2., BLACK);
            block(10., 5., 2., 11., BLACK);
            for (x, y) in [(5., 0.), (0., 12.), (12., 12.)] {
                block(x, y, 10., 8., BLACK);
                block(x + 1., y + 1., 8., 6., SILVER);
                block(x + 2., y + 2., 6., 3., TEAL);
            }
        }
        "logo" => {
            block(1., 0., 20., 20., WHITE);
            for x in [3., 12.] {
                for y in [2., 11.] {
                    block(x, y, 7., 7., TEAL);
                }
            }
        }
        _ => {
            block(3., 1., 15., 19., BLACK);
            block(4., 2., 13., 17., WHITE);
            for y in [6., 9., 12.] {
                block(6., y, 9., 1., NAVY);
            }
        }
    }
}
pub fn bytes(n: u64) -> String {
    let mut f = n as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB"] {
        if f < 1024. || unit == "TiB" {
            return if unit == "B" {
                format!("{n} B")
            } else {
                format!("{f:.1} {unit}")
            };
        }
        f /= 1024.;
    }
    unreachable!()
}
