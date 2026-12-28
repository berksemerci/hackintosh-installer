// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use egui::{Pos2, Rect, pos2};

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

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let k = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
fn hash(n: u32) -> f32 {
    let a = n.wrapping_mul(0x9e3779b9);
    let b = (a ^ (a >> 16)).wrapping_mul(0x85ebca6b);
    (b ^ (b >> 13)) as f32 / u32::MAX as f32
}
fn ridge(x: f32, seed: u32) -> f32 {
    let mut h = 0.;
    for i in 0..8 {
        let scale = (1 << i) as f32;
        let t = x * scale * 10.;
        let n = t.floor() as u32 + seed * 7000 + i * 1700;
        h += ((hash(n) - 0.5) * (1. - t.fract()) + (hash(n + 1) - 0.5) * t.fract()) * 0.27
            / scale.powf(0.77);
    }
    h
}

// A small original twilight landscape. The same texture is cached across pages.
pub(super) fn landscape(ctx: &Context) -> egui::TextureHandle {
    let (w, h) = (1440, 252);
    let mut img = egui::ColorImage::new([w, h], BG);
    for i in 0..w {
        let x = i as f32 / w as f32;
        let tops: [f32; 5] = std::array::from_fn(|k| {
            let shift = (x * 15. + k as f32 * 2.15).sin() * 0.10;
            0.47 + k as f32 * 0.103 + shift + ridge(x, k as u32 + 1)
        });
        for j in 0..h {
            let y = j as f32 / h as f32;
            let n = hash((i + j * w) as u32);
            let dist = (((x - 0.793) * 5.7).powi(2) + (y - 0.41).powi(2)).sqrt();
            let mut col = mix([34., 48., 99.], [243., 151., 142.], (y * 1.34).powf(1.35));
            col = mix(col, [255., 197., 143.], (1. - dist / 1.3).max(0.).powi(2));
            if n > 0.998 && y < 0.38 {
                col = mix(col, [240., 248., 255.], 0.64);
            }
            col = mix(col, [255., 234., 189.], (0.159 - dist) * 200.);
            for (k, top) in tops.iter().enumerate() {
                if y >= *top {
                    let base = [
                        [150., 113., 152.],
                        [105., 91., 143.],
                        [64., 75., 127.],
                        [39., 61., 100.],
                        [19., 41., 70.],
                    ][k];
                    col = mix(base, [185., 150., 196.], (y - top) * 0.52);
                }
            }
            let t = ((x - 0.44) * 3.1).clamp(0., 1.);
            col = mix([26., 39., 62.], col, t * t * (3. - 2. * t));
            let rgb = col.map(|v| (v + (n - 0.5) * 4.) as u8);
            img[(i, j)] = C::from_rgb(rgb[0], rgb[1], rgb[2]);
        }
    }
    ctx.load_texture("twilight", img, egui::TextureOptions::LINEAR)
}

pub(super) fn panorama(
    ui: &mut Ui,
    texture: &egui::TextureHandle,
    label: &str,
    heading: &str,
    note: &str,
    tint: C,
) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 149.), egui::Sense::hover());
    egui::Image::new(texture).corner_radius(15).paint_at(ui, r);
    let p = ui.painter();
    p.circle_filled(r.min + vec2(28., 30.), 4., tint);
    p.text(
        r.min + vec2(40., 30.),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.),
        tint,
    );
    let size = if w < 820. { 24. } else { 30. };
    p.text(
        r.min + vec2(24., 66.),
        egui::Align2::LEFT_CENTER,
        heading,
        egui::FontId::proportional(size),
        C::WHITE,
    );
    let galley = p.layout(
        note.to_owned(),
        egui::FontId::proportional(15.),
        C::from_rgb(216, 227, 246),
        w * 0.58,
    );
    p.galley(pos2(r.left() + 25., r.top() + 92.), galley, C::WHITE);
}
