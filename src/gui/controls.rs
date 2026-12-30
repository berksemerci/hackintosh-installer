// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use egui::{Pos2, Rect, Response, Sense, pos2};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Glyph {
    Folder,
    Save,
    Refresh,
    Back,
    Next,
    Search,
    Close,
    Check,
    Up,
    Home,
    Version,
    Disk,
    FolderPlus,
    Settings,
}
pub(super) fn glyph(p: &egui::Painter, c: Pos2, symbol: Glyph, color: C) {
    let stroke = Stroke::new(1.65_f32, color);
    let point = |x, y| c + vec2(x, y);
    let lines = |xy: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            xy.iter().map(|&(x, y)| point(x, y)).collect(),
            stroke,
        ));
    };
    match symbol {
        Glyph::Settings => {
            for (y, x) in [(-6., -3.), (0., 4.), (6., -2.)] {
                lines(&[(-9., y), (x - 2.5, y)]);
                lines(&[(x + 2.5, y), (9., y)]);
                p.circle_stroke(c + vec2(x, y), 2.4, stroke);
            }
        }
        Glyph::Folder | Glyph::FolderPlus => {
            lines(&[
                (-9., -6.),
                (-3., -6.),
                (0., -3.),
                (9., -3.),
                (9., 7.),
                (-9., 7.),
                (-9., -6.),
            ]);
            if symbol == Glyph::FolderPlus {
                lines(&[(-3., 2.), (3., 2.)]);
                lines(&[(0., -1.), (0., 5.)]);
            }
        }
        Glyph::Save => {
            lines(&[(0., -8.), (0., 3.)]);
            lines(&[(-4., -1.), (0., 3.), (4., -1.)]);
            lines(&[(-8., 3.), (-8., 8.), (8., 8.), (8., 3.)]);
        }
        Glyph::Refresh => {
            p.add(egui::Shape::line(
                (0..=25)
                    .map(|i| {
                        let t = i as f32 * 0.2 + 0.63;
                        point(7. * t.cos(), 7. * t.sin())
                    })
                    .collect(),
                stroke,
            ));
            lines(&[(6., -9.), (6., -4.), (1., -4.)]);
        }
        Glyph::Back | Glyph::Next => {
            let d = if symbol == Glyph::Next { 1. } else { -1. };
            lines(&[(-7. * d, 0.), (7. * d, 0.)]);
            lines(&[(1. * d, -6.), (7. * d, 0.), (1. * d, 6.)]);
        }
        Glyph::Search => {
            p.circle_stroke(point(-2., -2.), 5.75, stroke);
            lines(&[(2., 2.), (8., 8.)]);
        }
        Glyph::Close => {
            lines(&[(-5., -5.), (5., 5.)]);
            lines(&[(5., -5.), (-5., 5.)]);
        }
        Glyph::Check => lines(&[(-6., 0.), (-2., 4.), (6., -5.)]),
        Glyph::Up => {
            lines(&[(0., 7.), (0., -7.)]);
            lines(&[(-6., -1.), (0., -7.), (6., -1.)]);
        }
        Glyph::Home => {
            lines(&[(-9., 0.), (0., -8.), (9., 0.)]);
            lines(&[(-6., -2.), (-6., 7.), (6., 7.), (6., -2.)]);
        }
        Glyph::Version => {
            for y in [-5., 0., 5.] {
                lines(&[(-7., y), (7., y)]);
                p.circle_filled(point(if y == 0. { 3. } else { -3. }, y), 2.3, color);
            }
        }
        Glyph::Disk => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(17., 14.)),
                3,
                stroke,
                egui::StrokeKind::Middle,
            );
            lines(&[(-8., 1.), (8., 1.)]);
        }
    }
}
pub(super) fn button(ui: &mut Ui, label: &str, symbol: Glyph, primary: bool) -> Response {
    let font = if primary { bold(15.) } else { medium(14.) };
    let galley = ui.painter().layout_no_wrap(label.into(), font, TEXT);
    let width = if label.is_empty() {
        38.
    } else {
        galley.size().x + if primary { 70. } else { 55. }
    };
    let (r, resp) =
        ui.allocate_exact_size(vec2(width, if primary { 44. } else { 38. }), Sense::click());
    let hot = resp.hovered() || resp.has_focus();
    let fill = match (primary, hot, resp.is_pointer_button_down_on()) {
        (true, _, true) => C::from_rgb(60, 45, 171),
        (true, true, _) => C::from_rgb(104, 89, 237),
        (true, _, _) => MINT,
        (_, _, true) => BG,
        (_, true, _) => C::from_rgb(235, 234, 255),
        _ => C::from_rgb(255, 255, 255),
    };
    let p = ui.painter();
    let fg = if primary {
        C::from_rgb(255, 255, 255)
    } else {
        TEXT
    };
    p.rect_filled(r, 11, fill);
    let border = if resp.has_focus() {
        MINT
    } else if hot {
        BLUE
    } else {
        C::from_rgb(209, 214, 228)
    };
    if !primary || resp.has_focus() {
        p.rect_stroke(r, 11, Stroke::new(1_f32, border), egui::StrokeKind::Inside);
    }
    let right = primary && symbol == Glyph::Next;
    let x = if label.is_empty() {
        r.center().x
    } else if right {
        r.right() - 24.
    } else {
        r.left() + 21.
    };
    glyph(
        p,
        pos2(x, r.center().y),
        symbol,
        if primary {
            fg
        } else if hot {
            MINT
        } else {
            BLUE
        },
    );
    let text_pos = pos2(
        r.center().x - galley.size().x * 0.5 + if right { -13. } else { 13. },
        r.center().y - galley.size().y * 0.5,
    );
    p.galley_with_override_text_color(text_pos, galley, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn field_box(
    ui: &mut Ui,
    value: &mut String,
    placeholder: &str,
    symbol: Glyph,
    width: f32,
    bad: bool,
) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width.max(110.), 40.), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 10, BG);
    let editor = Rect::from_min_max(
        rect.left_center() + vec2(38., -11.),
        rect.right_center() + vec2(-32., 11.),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(editor)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let mut response = child.add(
        egui::TextEdit::singleline(value)
            .frame(false)
            .font(egui::FontId::proportional(15.))
            .hint_text(RichText::new(placeholder).color(MUTED))
            .desired_width(editor.width())
            .vertical_align(Align::Center),
    );
    if ui.rect_contains_pointer(rect)
        && ui.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|pos| pos.x < rect.right() - 32.)
        })
    {
        response.request_focus();
    }
    let focus = response.has_focus();
    let hovered = ui.rect_contains_pointer(rect);
    let color = if bad {
        RED
    } else if focus {
        MINT
    } else if hovered {
        BLUE
    } else {
        C::from_rgb(194, 201, 220)
    };
    p.rect_stroke(
        rect,
        10,
        Stroke::new(if focus { 1.7_f32 } else { 1_f32 }, color),
        egui::StrokeKind::Inside,
    );
    glyph(
        &p,
        rect.left_center() + vec2(19., 0.),
        symbol,
        if focus { MINT } else { MUTED },
    );
    if !value.is_empty() {
        let c = rect.right_center() - vec2(18., 0.);
        let clear = ui
            .interact(
                Rect::from_center_size(c, vec2(26., 26.)),
                response.id.with("clear"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(crate::lang::pick("Temizle", "Clear"));
        if clear.hovered() {
            p.circle_filled(c, 11., LINE);
        }
        glyph(&p, c, Glyph::Close, MUTED);
        if clear.clicked() {
            value.clear();
            response.mark_changed();
            response.request_focus();
        }
    }
    response
}

pub(super) fn confirm(ui: &mut Ui, value: &mut bool, label: &str) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        *value = !*value;
    }
    let c = r.left_center() + vec2(22., 0.);
    let p = ui.painter();
    let fill = if *value {
        MINT
    } else if response.hovered() {
        MUTED
    } else {
        LINE
    };
    let t = ui.ctx().animate_bool(response.id, *value);
    p.rect_filled(Rect::from_center_size(c, vec2(42., 24.)), 12, fill);
    p.circle_filled(c + vec2(-9. + t * 18., 0.), 9., C::WHITE);
    if response.has_focus() {
        p.rect_stroke(r, 8, Stroke::new(1_f32, MINT), egui::StrokeKind::Inside);
    }
    p.text(
        c + vec2(35., 0.),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.5),
        TEXT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enter_turkish_text_and_clear() {
        let ctx = Context::default();
        style(&ctx);
        let mut value = String::new();
        let mut frame = |events: Vec<egui::Event>, focus: bool| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = field_box(ui, &mut value, "Dosya adı", Glyph::Save, 300., false);
                    if focus {
                        r.request_focus();
                    }
                });
            });
            value.clone()
        };
        frame(vec![], true);
        assert_eq!(
            frame(vec![egui::Event::Text("Ölçüm ŞĞİı".into())], false),
            "Ölçüm ŞĞİı"
        );
        let pos = pos2(290., 28.);
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos), pointer(true)], false);
        assert_eq!(frame(vec![pointer(false)], false), "");
    }
}
