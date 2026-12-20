//! Shared controls for the household consoles.
use super::*;

pub(super) const CA: &str = "../miniframework/apps/housemetrics/certs/household-ca.crt";
pub(super) const GREEN: Color32 = Color32::from_rgb(0, 100, 64);
pub(super) const RED: Color32 = Color32::from_rgb(165, 30, 20);

pub(super) fn console(ctx: &Context, title: &str, status: &str, body: impl FnOnce(&mut Ui)) {
    manager::remember_position(ctx);
    if let Some(era) = fusuma::era(ctx) {
        let face = if era.dos() {
            Color32::from_gray(195)
        } else {
            era.face()
        };
        CentralPanel::default()
            .frame(Frame::NONE.fill(face).inner_margin(8))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let footer = r.with_min_y(r.bottom() - 26.);
                if matches!(era, Era::W95 | Era::W311) {
                    bevel(ui.painter(), footer, true);
                } else {
                    ui.painter()
                        .rect_filled(footer, 0., if era.dos() { NAVY } else { BLACK });
                }
                ui.painter().with_clip_rect(footer).text(
                    footer.left_center() + vec2(6., 0.),
                    Align2::LEFT_CENTER,
                    status,
                    if era.dos() {
                        FontId::monospace(13.)
                    } else {
                        FontId::proportional(14.)
                    },
                    if matches!(era, Era::W95 | Era::W311) {
                        BLACK
                    } else {
                        WHITE
                    },
                );
                let content = r.with_max_y(footer.top() - 6.);
                ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
                    ui.shrink_clip_rect(content);
                    body(ui);
                });
            });
        return;
    }
    if ctx.cumulative_frame_nr() <= 1 {
        setup(ctx);
    }
    CentralPanel::default()
        .frame(Frame::NONE.fill(TEAL).inner_margin(14))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            let p = ui.painter();
            p.rect_filled(rect.translate(vec2(5., 5.)), 0., BLACK);
            p.rect_filled(rect, 0., SILVER);
            bevel(p, rect, false);
            let header = rect.shrink(4.).with_max_y(rect.min.y + 35.);
            p.rect_filled(header, 0., NAVY);
            p.text(
                header.left_center() + vec2(10., 0.),
                Align2::LEFT_CENTER,
                title,
                FontId::proportional(18.),
                WHITE,
            );
            p.text(
                header.right_center() - vec2(10., 0.),
                Align2::RIGHT_CENTER,
                "S H O J I",
                FontId::monospace(14.),
                WHITE,
            );
            let footer = rect.shrink(7.).with_min_y(rect.bottom() - 35.);
            bevel(p, footer, true);
            p.with_clip_rect(footer).text(
                footer.left_center() + vec2(7., 0.),
                Align2::LEFT_CENTER,
                status,
                FontId::proportional(14.),
                BLACK,
            );
            let content = rect
                .shrink(13.)
                .with_min_y(header.bottom() + 9.)
                .with_max_y(footer.top() - 7.);
            ui.scope_builder(UiBuilder::new().max_rect(content), body);
        });
}
fn dos(ui: &Ui) -> Option<Era> {
    fusuma::era(ui.ctx()).filter(|era| era.dos())
}
fn paper_color(era: Era) -> Color32 {
    match era {
        Era::Commander => Color32::from_rgb(0, 0, 151),
        Era::Turbo => Color32::from_rgb(0, 67, 113),
        _ => Color32::from_rgb(0, 32, 122),
    }
}
pub(super) fn paper(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    if let Some(era) = dos(ui) {
        let r = ui.available_rect_before_wrap();
        ui.painter().rect_filled(r, 0., paper_color(era));
        for inset in [2., 4.] {
            ui.painter().rect_stroke(
                r.shrink(inset),
                0.,
                Stroke::new(1_f32, Color32::LIGHT_BLUE),
                StrokeKind::Inside,
            );
            if era == Era::Cow {
                break;
            }
        }
        ui.scope_builder(UiBuilder::new().max_rect(r.shrink(9.)), |ui| {
            ui.visuals_mut().override_text_color = Some(WHITE);
            ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, body);
        });
        return;
    }
    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 0., WHITE);
    bevel(ui.painter(), rect, true);
    ui.scope_builder(UiBuilder::new().max_rect(rect.shrink(9.)), |ui| {
        ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, body);
    });
}
pub(super) fn row(
    ui: &mut Ui,
    label: &str,
    detail: &str,
    selected: bool,
    color: Color32,
    symbol: Option<&str>,
) -> Response {
    if let Some(era) = dos(ui) {
        let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::click());
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let hot = selected || res.hovered();
        p.rect_filled(
            r,
            0.,
            if hot {
                Color32::from_rgb(0, 198, 200)
            } else {
                paper_color(era)
            },
        );
        for (at, text, ink) in [
            (9., label, WHITE),
            (27., detail, Color32::from_rgb(107, 237, 255)),
        ] {
            p.text(
                r.left_top() + vec2(10., at),
                Align2::LEFT_CENTER,
                text,
                FontId::monospace(14.),
                if hot { BLACK } else { ink },
            );
        }
        return res;
    }
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 49.), Sense::click());
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(
        r,
        0.,
        if selected {
            NAVY
        } else if res.hovered() {
            Color32::from_rgb(223, 238, 248)
        } else {
            WHITE
        },
    );
    p.rect_filled(
        Rect::from_min_size(r.min + vec2(8., 10.), vec2(8., 28.)),
        0.,
        if selected { WHITE } else { color },
    );
    if let Some(symbol) = symbol {
        icon(ui, r.min + vec2(25., 14.), symbol);
    }
    for (y, s, sz, c) in [(14., label, 16., BLACK), (34., detail, 13., color)] {
        p.text(
            r.min + vec2(if symbol.is_some() { 58. } else { 24. }, y),
            Align2::LEFT_CENTER,
            s,
            FontId::proportional(sz),
            if selected { WHITE } else { c },
        );
    }
    res
}
pub(super) fn section(ui: &mut Ui, title: impl Into<String>) {
    ui.add_space(4.);
    let mut title = RichText::new(title).size(17.).strong().color(NAVY);
    if dos(ui).is_some() {
        title = title.monospace().size(15.);
    }
    ui.label(title);
    ui.separator();
}
pub(super) fn field(ui: &mut Ui, label: &str, value: impl Into<String>) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [130., 19.],
            Label::new(RichText::new(label).strong()).halign(Align::Min),
        );
        ui.label(value.into());
    });
}
