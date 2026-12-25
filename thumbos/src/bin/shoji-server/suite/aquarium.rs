//! Fixed cell previews for Shoji themes without color emoji fonts.
use super::*;
use egui::{Pos2, Rect, Vec2};

fn sprite(c: char) -> Option<([u8; 8], [u8; 3], &'static str)> {
    Some(match c {
        '🐟' => ([0, 8, 29, 127, 255, 126, 24, 0], [102, 215, 255], "Fish"),
        '🐠' => (
            [8, 28, 62, 127, 253, 126, 28, 8],
            [255, 178, 58],
            "Reef fish",
        ),
        '🐡' => (
            [40, 60, 126, 255, 255, 126, 60, 20],
            [255, 231, 93],
            "Puffer",
        ),
        '🦐' => ([3, 60, 126, 103, 48, 30, 54, 64], [255, 151, 121], "Shrimp"),
        '🦈' => ([8, 24, 25, 127, 255, 61, 8, 0], [181, 196, 225], "Shark"),
        '🐋' => ([20, 8, 0, 129, 254, 254, 124, 0], [128, 160, 255], "Whale"),
        '🐙' => (
            [60, 126, 126, 126, 60, 126, 165, 165],
            [245, 147, 244],
            "Octopus",
        ),
        '🦀' => ([0, 195, 165, 126, 60, 126, 165, 0], [255, 105, 93], "Crab"),
        _ => return None,
    })
}

pub(super) fn show(ui: &mut Ui, frame: &str) {
    let mut lines = frame.lines();
    ui.small(lines.next().unwrap_or_default());
    let size = (ui.available_width() / 8.).clamp(12., 29.).floor();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(8. * size, 5. * size), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0., Color32::from_rgb(9, 58, 100));
    let mut hint = None;
    for (y, line) in lines.take(5).enumerate() {
        for (x, c) in line.chars().skip(1).take(8).enumerate() {
            let at = rect.min + Vec2::new(x as f32 * size, y as f32 * size);
            let cell = Rect::from_min_size(at, Vec2::splat(size));
            if y == 0 {
                painter.rect_filled(cell, 0., Color32::from_rgb(48, 114, 151));
            }
            let center = cell.center();
            let name = match c {
                '🫧' => {
                    for (dx, dy, r) in [(-0.13, 0.10, 0.15), (0.12, -0.15, 0.1)] {
                        painter.circle_stroke(
                            center + Vec2::new(dx * size, dy * size),
                            r * size,
                            Stroke::new(1.4_f32, WHITE),
                        );
                    }
                    "Fresh bubbles"
                }
                '🔹' => {
                    painter.circle_filled(center, size * 0.08, Color32::from_rgb(93, 164, 193));
                    "Fading trail"
                }
                _ => {
                    let Some((bits, [r, g, b], name)) = sprite(c) else {
                        continue;
                    };
                    let pixel = (size / 9.).floor().max(1.);
                    let origin = center - Vec2::splat(4. * pixel);
                    for (i, row) in bits.iter().enumerate() {
                        for j in 0..8 {
                            if row & (128 >> j) != 0 {
                                let p = Pos2::new(
                                    origin.x + j as f32 * pixel,
                                    origin.y + i as f32 * pixel,
                                );
                                let ink = if i == 3 && j == 2 {
                                    Color32::BLACK
                                } else {
                                    Color32::from_rgb(r, g, b)
                                };
                                painter.rect_filled(
                                    Rect::from_min_size(p, Vec2::splat(pixel)),
                                    0.,
                                    ink,
                                );
                            }
                        }
                    }
                    name
                }
            };
            if response.hover_pos().is_some_and(|p| cell.contains(p)) {
                hint = Some(name);
            }
        }
    }
    if let Some(name) = hint {
        response.on_hover_text(name);
    }
}

#[test]
fn every_resident_has_a_sprite() {
    for c in "🐟🐠🐡🦐🦈🐋🐙🦀".chars() {
        assert!(sprite(c).is_some());
    }
    assert!(sprite('🫧').is_none());
}
