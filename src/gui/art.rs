// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use egui::{Pos2, Rect};

pub(super) fn logo(p: &egui::Painter, c: Pos2, s: f32) {
    for (offset, color) in [
        (0.18, C::from_rgb(54, 104, 157)),
        (0., C::from_rgb(37, 170, 180)),
        (-0.18, MINT),
    ] {
        let anchor = c + vec2(0., offset * s);
        let pts = [(-0.48, 0.), (0., -0.26), (0.48, 0.), (0., 0.26)]
            .map(|(x, y)| anchor + vec2(x * s, y * s));
        p.add(egui::Shape::convex_polygon(
            pts.to_vec(),
            color,
            Stroke::new(1_f32, BG),
        ));
    }
}

pub(super) fn icon(p: &egui::Painter, c: Pos2, kind: &str, color: C) {
    let stroke = Stroke::new(1.55_f32, color);
    let line = |a, b, d, e| {
        p.line_segment([c + vec2(a, b), c + vec2(d, e)], stroke);
    };
    let rect = |w, h| {
        p.rect_stroke(
            Rect::from_center_size(c, vec2(w, h)),
            2,
            stroke,
            egui::StrokeKind::Middle,
        );
    };
    match kind {
        "CPU" => {
            rect(14., 14.);
            rect(7., 7.);
            for s in [-1., 1.] {
                for i in [-4., 0., 4.] {
                    line(7. * s, i, 10. * s, i);
                    line(i, 7. * s, i, 10. * s);
                }
            }
        }
        "GPU" => {
            rect(20., 13.);
            line(-4., 10., 4., 10.);
            line(0., 6., 0., 10.);
        }
        "RAM" => {
            rect(21., 11.);
            for i in [-6., -2., 2., 6.] {
                line(i, -2., i, 2.);
                line(i, 6., i, 8.);
            }
        }
        "SSD" => {
            rect(19., 15.);
            line(-9., 1., 9., 1.);
            line(-6., 4., -4., 4.);
            line(1., 4., 6., 4.);
        }
        "LAN" => {
            rect(19., 15.);
            for i in [-6., -2., 2., 6.] {
                line(i, -4., i, 0.);
            }
            line(-4., 4., 4., 4.);
        }
        "NET" => {
            for r in [5_f32, 9., 13.] {
                let v = (0..=20)
                    .map(|i| {
                        let a = i as f32 * 0.08 - 0.8;
                        c + vec2(a.sin() * r, 6. - a.cos() * r)
                    })
                    .collect();
                p.add(egui::Shape::line(v, stroke));
            }
            p.circle_filled(c + vec2(0., 6.), 1.75, color);
        }
        "MB" => {
            rect(17., 17.);
            line(-4., -4., 0., -4.);
            line(-4., 0., 0., 0.);
            line(4., -4., 4., 0.);
            line(-4., 4., 4., 4.);
        }
        _ => {
            rect(18., 15.);
            line(-5., -3., -2., 0.);
            line(-2., 0., -5., 3.);
            line(1., 3., 5., 3.);
        }
    }
}

pub(super) fn board(p: &egui::Painter, c: Pos2) {
    let pt = |x: f32, y: f32| c + vec2(x, y);
    let poly = |a: Vec<Pos2>, col| {
        p.add(egui::Shape::convex_polygon(a, col, Stroke::NONE));
    };
    for i in -6..=6 {
        let y = i as f32 * 17.;
        for side in [-1., 1.] {
            let a = pt(side * 64., y * 0.52);
            let b = pt(side * (93. + y.abs() * 0.22), y * 0.52);
            let d = b + vec2(side * 40., y.signum() * 22.);
            let end = d + vec2(side * (17. + (i * i % 4) as f32 * 11.), 0.);
            let col = C::from_white_alpha(62);
            p.add(egui::Shape::line(
                vec![a, b, d, end],
                Stroke::new(1.2_f32, col),
            ));
            p.circle_filled(end, 2.7, col);
        }
    }
    for (y, w, col, shade) in [
        (29., 107., [88, 81, 210], [48, 44, 153]),
        (6., 95., [165, 170, 255], [100, 101, 229]),
        (-19., 82., [242, 244, 255], [186, 194, 255]),
    ] {
        let l = pt(-w, y);
        let t = pt(0., y - w * 0.49);
        let r = pt(w, y);
        let b = pt(0., y + w * 0.49);
        let h = vec2(0., 9.);
        let rgb = |a: [u8; 3]| C::from_rgb(a[0], a[1], a[2]);
        poly(vec![l, b, b + h, l + h], rgb(shade));
        poly(vec![b, r, r + h, b + h], rgb(shade).gamma_multiply(0.88));
        poly(vec![l, t, r, b], rgb(col));
        p.add(egui::Shape::closed_line(
            vec![l, t, r, b],
            Stroke::new(1_f32, C::from_white_alpha(160)),
        ));
    }
    for i in [-1., 0., 1.] {
        let y = -19. + i * 8.;
        poly(
            vec![pt(-29., y), pt(0., y - 13.), pt(29., y), pt(0., y + 13.)],
            if i < 0. {
                MINT
            } else {
                C::from_rgb(143, 141, 255)
            },
        );
        p.line_segment([pt(-29., y), pt(0., y + 13.)], Stroke::new(2_f32, C::WHITE));
        p.line_segment([pt(0., y + 13.), pt(29., y)], Stroke::new(2_f32, C::WHITE));
    }
}
