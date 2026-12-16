use eframe::egui::*;
use std::sync::Arc;

pub fn gray(i: u8) -> Color32 {
    Color32::from_gray(i)
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}
pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn theme(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    let mut bold_fonts = defs.families[&FontFamily::Proportional].clone();
    for (name, path, strong) in [
        ("segoe", "C:/Windows/Fonts/segoeui.ttf", false),
        ("semibold", "C:/Windows/Fonts/seguisb.ttf", true),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            defs.font_data
                .insert(name.into(), Arc::new(FontData::from_owned(bytes)));
            if strong {
                bold_fonts.insert(0, name.into());
            } else {
                defs.families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(0, name.into());
            }
        }
    }
    defs.families
        .insert(FontFamily::Name("strong".into()), bold_fonts);
    ctx.set_fonts(defs);
    let mut style = Style {
        visuals: Visuals::dark(),
        ..Default::default()
    };
    let v = &mut style.visuals;
    v.window_fill = gray(29);
    v.panel_fill = gray(25);
    v.extreme_bg_color = gray(18);
    v.faint_bg_color = gray(32);
    v.selection.bg_fill = gray(85);
    v.selection.stroke = Stroke::new(1_f32, gray(249));
    v.window_stroke = Stroke::new(1_f32, gray(66));
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, gray(54));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1_f32, gray(206));
    for (s, bg, fg) in [
        (&mut v.widgets.inactive, 39, 210),
        (&mut v.widgets.hovered, 56, 255),
        (&mut v.widgets.active, 73, 255),
        (&mut v.widgets.open, 64, 244),
    ] {
        s.bg_fill = gray(bg);
        s.weak_bg_fill = gray(bg);
        s.bg_stroke = Stroke::NONE;
        s.fg_stroke = Stroke::new(1_f32, gray(fg));
        s.corner_radius = CornerRadius::same(5);
    }
    style.spacing.item_spacing = vec2(6., 5.);
    style.spacing.button_padding = vec2(10., 5.);
    style.spacing.interact_size = vec2(32., 27.);
    style.text_styles.insert(TextStyle::Body, font(13.));
    style.text_styles.insert(TextStyle::Button, font(13.));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(12.));
    ctx.set_style(style);
}

pub fn icon(p: &Painter, c: Pos2, id: &str, size: f32, col: Color32) {
    let k = size / 24.;
    let q = |x: f32, y: f32| c + vec2(x - 12., y - 12.) * k;
    let st = Stroke::new((1.7 * k).clamp(1.15, 2.), col);
    let line = |a: &[(f32, f32)]| {
        p.add(Shape::line(a.iter().map(|&(x, y)| q(x, y)).collect(), st));
    };
    let disk = |x: f32, y: f32, r: f32| {
        p.circle_filled(q(x, y), r * k, col);
    };
    let ring = |x: f32, y: f32, r: f32| {
        p.circle_stroke(q(x, y), r * k, st);
    };
    let fill = |a: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(
            a.iter().map(|&(x, y)| q(x, y)).collect(),
            col,
            Stroke::NONE,
        ));
    };
    match id {
        "logo" => {
            fill(&[(1., 21.), (10.5, 2.), (14., 2.), (7., 21.)]);
            fill(&[(15., 6.), (23., 21.), (17., 21.), (12.7, 12.)]);
            disk(11.3, 19., 2.);
        }
        "open" => {
            line(&[
                (2., 9.),
                (2., 5.),
                (9., 5.),
                (11., 7.),
                (20., 7.),
                (20., 10.),
            ]);
            line(&[(2., 9.), (22., 9.), (19., 20.), (4., 20.), (2., 9.)]);
        }
        "save" => {
            line(&[
                (4., 3.),
                (17., 3.),
                (21., 7.),
                (21., 21.),
                (3., 21.),
                (3., 3.),
                (4., 3.),
            ]);
            line(&[(8., 3.), (8., 9.), (16., 9.), (16., 3.)]);
            line(&[(7., 21.), (7., 14.), (17., 14.), (17., 21.)]);
        }
        "export" => {
            line(&[(4., 14.), (4., 20.), (20., 20.), (20., 14.)]);
            line(&[(12., 15.), (12., 3.)]);
            line(&[(6., 9.), (12., 3.), (18., 9.)]);
        }
        "cube" => {
            line(&[
                (12., 2.),
                (21., 7.),
                (21., 17.),
                (12., 22.),
                (3., 17.),
                (3., 7.),
                (12., 2.),
                (21., 7.),
                (12., 12.),
                (3., 7.),
            ]);
            line(&[(12., 12.), (12., 22.)]);
        }
        "sphere" => {
            ring(12., 12., 9.);
            line(&[(3., 11.), (7., 14.), (12., 15.), (17., 14.), (21., 11.)]);
        }
        "cyl" => {
            line(&[
                (4., 6.),
                (4., 18.),
                (7., 20.),
                (12., 21.),
                (17., 20.),
                (20., 18.),
                (20., 6.),
            ]);
            p.add(epaint::EllipseShape::stroke(
                q(12., 6.),
                vec2(8., 3.) * k,
                st,
            ));
        }
        "knot" => {
            let pts = (0..=80)
                .map(|i| {
                    let t = i as f32 * std::f32::consts::TAU / 80.;
                    q(
                        12. + 3.6 * (t.sin() + 2. * (2. * t).sin()),
                        11. + 3.6 * (t.cos() - 2. * (2. * t).cos()),
                    )
                })
                .collect();
            p.add(Shape::line(pts, st));
        }
        "camera" => {
            line(&[(2., 6.), (15., 6.), (15., 18.), (2., 18.), (2., 6.)]);
            line(&[(15., 10.), (22., 6.), (22., 18.), (15., 14.)]);
        }
        "layers" => {
            line(&[(2., 8.), (12., 3.), (22., 8.), (12., 13.), (2., 8.)]);
            for y in [12., 16.] {
                line(&[(2., y), (12., y + 5.), (22., y)]);
            }
        }
        "down" => line(&[(6., 9.), (12., 15.), (18., 9.)]),
        "add" => {
            line(&[(12., 4.), (12., 20.)]);
            line(&[(4., 12.), (20., 12.)]);
        }
        "duplicate" => {
            line(&[(8., 8.), (21., 8.), (21., 21.), (8., 21.), (8., 8.)]);
            line(&[(5., 16.), (3., 16.), (3., 3.), (16., 3.), (16., 5.)]);
        }
        "trash" => {
            line(&[(3., 6.), (21., 6.)]);
            line(&[(6., 6.), (7., 21.), (17., 21.), (18., 6.)]);
            line(&[(9., 3.), (15., 3.)]);
            line(&[(10., 10.), (10., 17.)]);
            line(&[(14., 10.), (14., 17.)]);
        }
        "show" | "hide" => {
            line(&[
                (2., 12.),
                (5., 8.),
                (9., 6.),
                (15., 6.),
                (19., 8.),
                (22., 12.),
                (19., 16.),
                (15., 18.),
                (9., 18.),
                (5., 16.),
                (2., 12.),
            ]);
            ring(12., 12., 3.);
            if id == "hide" {
                line(&[(3., 3.), (21., 21.)]);
            }
        }
        "select" => fill(&[(4., 3.), (21., 11.), (13., 13.), (10., 21.)]),
        "move" => {
            line(&[(12., 2.), (12., 22.)]);
            line(&[(2., 12.), (22., 12.)]);
            for i in 0..4 {
                let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_2);
                p.add(Shape::line(
                    vec![
                        c + (v * 6. + v.rot90() * 4.) * k,
                        c + v * 10. * k,
                        c + (v * 6. - v.rot90() * 4.) * k,
                    ],
                    st,
                ));
            }
        }
        "rotate" => {
            p.add(Shape::line(
                (0..=32)
                    .map(|i| c + Vec2::angled(i as f32 * 0.17 - 2.25) * 9. * k)
                    .collect(),
                st,
            ));
            line(&[(5., 2.), (5., 6.), (10., 6.)]);
        }
        "extrude" => {
            line(&[
                (3., 15.),
                (12., 19.),
                (21., 15.),
                (21., 19.),
                (12., 23.),
                (3., 19.),
                (3., 15.),
                (9., 12.),
            ]);
            line(&[(15., 12.), (21., 15.)]);
            line(&[(12., 15.), (12., 2.)]);
            line(&[(7., 7.), (12., 2.), (17., 7.)]);
        }
        "scale" => {
            line(&[(4., 8.), (4., 20.), (16., 20.)]);
            line(&[(9., 15.), (20., 4.)]);
            line(&[(11., 4.), (20., 4.), (20., 13.)]);
        }
        "focus" => {
            for i in 0..4 {
                let a = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_2);
                let b = a.rot90();
                p.add(Shape::line(
                    vec![
                        c + (9. * a + 3. * b) * k,
                        c + (9. * a + 9. * b) * k,
                        c + (3. * a + 9. * b) * k,
                    ],
                    st,
                ));
            }
            disk(12., 12., 2.5);
        }
        "grid" => {
            for v in [8., 16.] {
                line(&[(v, 2.), (v, 22.)]);
                line(&[(2., v), (22., v)]);
            }
        }
        "solid" => {
            ring(12., 12., 9.);
            disk(12., 12., 6.5);
        }
        "flat" => {
            ring(12., 12., 9.);
            fill(&[(12., 3.), (18., 6.), (21., 12.), (18., 18.), (12., 21.)]);
        }
        "play" => fill(&[(6., 3.), (21., 12.), (6., 21.)]),
        "pause" => {
            for x in [8., 16.] {
                p.line_segment([q(x, 4.), q(x, 20.)], Stroke::new(4. * k, col));
            }
        }
        "start" | "end" | "prev" | "next" => {
            let d = if matches!(id, "start" | "prev") {
                -1.
            } else {
                1.
            };
            let x = 12. + d * 8.;
            line(&[(x, 4.), (x, 20.)]);
            fill(&[(12. - 6. * d, 4.), (12. + 5. * d, 12.), (12. - 6. * d, 20.)]);
        }
        "key" | "key_on" => {
            let pts = [(12., 3.), (21., 12.), (12., 21.), (3., 12.), (12., 3.)];
            if id == "key_on" {
                fill(&pts);
            } else {
                line(&pts);
            }
        }
        "auto" => {
            ring(12., 12., 9.);
            disk(12., 12., 4.);
        }
        "undo" | "redo" => {
            let x = |x| if id == "undo" { x } else { 24. - x };
            line(&[(x(8.), 4.), (x(3.), 9.), (x(8.), 14.)]);
            line(&[
                (x(3.), 9.),
                (x(13.), 9.),
                (x(18.), 11.),
                (x(20.), 15.),
                (x(20.), 19.),
            ]);
        }
        "loop" => {
            line(&[(3., 13.), (3., 8.), (5., 6.), (19., 6.), (15., 2.)]);
            line(&[(21., 11.), (21., 16.), (19., 18.), (5., 18.), (9., 22.)]);
        }
        "sliders" => {
            for (y, x) in [(5., 9.), (12., 16.), (19., 7.)] {
                line(&[(2., y), (x - 2., y)]);
                line(&[(x + 2., y), (22., y)]);
                ring(x, y, 2.);
            }
        }
        "clock" => {
            ring(12., 12., 9.);
            line(&[(12., 6.), (12., 12.), (17., 14.)]);
        }
        _ => {}
    }
}
pub fn tool(ui: &mut Ui, id: &str, tooltip: &str, active: bool, size: f32) -> Response {
    let (r, res) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if active || res.hovered() || res.has_focus() {
        ui.painter()
            .rect_filled(r, 5, gray(if active { 230 } else { 60 }));
    }
    icon(
        ui.painter(),
        r.center(),
        id,
        size * 0.60,
        gray(if active {
            20
        } else if res.hovered() {
            255
        } else {
            193
        }),
    );
    res.on_hover_text(tooltip)
}
pub fn title(ui: &mut Ui, id: &str, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(18., 22.), Sense::hover());
    icon(ui.painter(), r.center(), id, 17., gray(194));
    ui.label(RichText::new(text).font(bold(14.)).color(gray(233)));
}
pub fn line(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.top(), Stroke::new(1_f32, gray(49)));
}
pub fn shape_icon(s: astro3d::mesh::Shape) -> &'static str {
    use astro3d::mesh::Shape::*;
    match s {
        Knot | Torus => "knot",
        Sphere => "sphere",
        Cylinder | Cone => "cyl",
        _ => "cube",
    }
}
