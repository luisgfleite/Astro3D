use super::*;
use astro3d::{
    render::{Options, View},
    scene::Curve,
};

impl Studio {
    pub fn toggle_camera(&mut self) {
        self.seek(self.current());
        self.camera_view = !self.camera_view;
    }

    pub fn record_camera(&mut self, camera: Camera) {
        let f = self.current();
        self.seek(f);
        if self.scene.camera_keys.is_empty() && f > 0 {
            self.scene.camera_keys.insert(0, self.scene.camera);
        }
        self.scene.camera_keys.insert(f, camera);
    }

    pub fn frame_view(&mut self, selection: Option<usize>) {
        if self.camera_view {
            let mut saved = self.scene.camera_at(self.frame);
            std::mem::swap(&mut saved, &mut self.scene.camera);
            frame_all(&mut self.scene, self.frame, selection);
            std::mem::swap(&mut saved, &mut self.scene.camera);
            self.record_camera(saved);
        } else {
            frame_all(&mut self.scene, self.frame, selection);
        }
    }

    pub fn camera_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            title(ui, "camera", "Câmera");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Vista livre   C").clicked() {
                    self.toggle_camera();
                }
            });
        });
        let frame = self.current();
        let current = self.scene.camera_at(self.frame);
        let mut cam = current;
        let keyed = self.scene.camera_keys.contains_key(&frame);
        ScrollArea::vertical()
            .id_salt("camera_props")
            .show(ui, |ui| {
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    if ui.button("Gravar chave   I").clicked() {
                        self.key();
                    }
                    if ui
                        .add_enabled(keyed, Button::new("Apagar chave"))
                        .on_hover_text("Shift+I")
                        .clicked()
                    {
                        self.unkey();
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .button("Usar vista livre")
                        .on_hover_text("Gravar o enquadramento da vista livre neste quadro")
                        .clicked()
                    {
                        self.record_camera(self.scene.camera);
                    }
                    if ui.button("Enquadrar tudo").clicked() {
                        self.frame_view(None);
                    }
                });
                ui.add_space(6.);
                line(ui);
                ui.label(RichText::new("Projeção").font(bold(13.)));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut cam.ortho, false, "Perspectiva");
                    ui.selectable_value(&mut cam.ortho, true, "Ortográfica");
                });
                if !cam.ortho {
                    ui.label("Campo de visão vertical");
                    ui.spacing_mut().slider_width = ui.available_width() - 80.;
                    ui.add(
                        Slider::new(&mut cam.fov, 1.0..=179.)
                            .suffix("°")
                            .fixed_decimals(1),
                    );
                }
                ui.horizontal(|ui| {
                    ui.label("Distância");
                    ui.add(
                        DragValue::new(&mut cam.distance)
                            .speed(0.035)
                            .range(0.1..=100000.)
                            .fixed_decimals(3),
                    );
                });
                ui.label("Alvo");
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 16.) / 3.;
                    for (value, label) in cam.target.as_mut().iter_mut().zip(["X", "Y", "Z"]) {
                        ui.add_sized(
                            [w, 26.],
                            DragValue::new(value)
                                .speed(0.01)
                                .range(-1e5..=1e5)
                                .prefix(format!("{label} "))
                                .fixed_decimals(2),
                        );
                    }
                });
                for (label, value) in [
                    ("Órbita", &mut cam.yaw),
                    ("Inclinação", &mut cam.pitch),
                    ("Giro lateral", &mut cam.roll),
                ] {
                    ui.horizontal(|ui| {
                        ui.add_sized([110., 24.], Label::new(label).halign(Align::Min));
                        let mut degrees = value.to_degrees();
                        if ui
                            .add(
                                DragValue::new(&mut degrees)
                                    .speed(0.25)
                                    .suffix("°")
                                    .fixed_decimals(2),
                            )
                            .changed()
                        {
                            *value = degrees.to_radians();
                        }
                    });
                }
                line(ui);
                ui.horizontal(|ui| {
                    ui.label("Interpolação");
                    ComboBox::from_id_salt("camera_curve")
                        .selected_text(self.scene.camera_curve.label())
                        .show_ui(ui, |ui| {
                            for curve in [Curve::Smooth, Curve::Linear, Curve::Step] {
                                ui.selectable_value(
                                    &mut self.scene.camera_curve,
                                    curve,
                                    curve.label(),
                                );
                            }
                        });
                });
                ui.weak("Ajustar a câmera grava uma chave no quadro atual.");
            });
        if cam != current {
            self.record_camera(cam);
        }
    }

    pub fn camera_preview(&mut self, ui: &mut Ui) {
        let area = ui.max_rect();
        let bounds = area.shrink2(vec2(14., 36.));
        let unit = (bounds.width() / 16.).min(bounds.height() / 9.).max(1.);
        let rect = Rect::from_center_size(area.center(), vec2(16., 9.) * unit);
        let response = ui.interact(rect, Id::new("camera_frame"), Sense::click_and_drag());
        let mut cam = self.scene.camera_at(self.frame);
        let rotating = response.dragged_by(PointerButton::Secondary)
            || response.dragged_by(PointerButton::Middle);
        let wheel = if response.hovered() {
            ui.input(|i| i.smooth_scroll_delta.y)
        } else {
            0.
        };
        if self.camera_view && (rotating || wheel != 0.) {
            if rotating {
                let delta = ui.input(|i| i.pointer.delta());
                if ui.input(|i| i.modifiers.shift) {
                    let view = View::new(cam, rect.width() as usize, rect.height() as usize);
                    cam.target -=
                        (delta.x * view.right - delta.y * view.up) / view.scale(cam.distance);
                    cam.target = cam
                        .target
                        .clamp(glam::Vec3::splat(-1e5), glam::Vec3::splat(1e5));
                } else {
                    cam.yaw -= delta.x * 0.009;
                    cam.pitch = (cam.pitch + delta.y * 0.009).clamp(-1.57, 1.57);
                }
            }
            cam.distance = (cam.distance * (-wheel * 0.003).exp()).clamp(0.1, 100000.);
            self.record_camera(cam);
        }
        let moving = self.playing || rotating || wheel != 0.;
        let size = (unit.ceil() as usize).min(if moving { 54 } else { 104 });
        let (w, h) = (size * 16, size * 9);
        if self.redraw || self.buffer.w != w || self.buffer.h != h {
            let mut options = Options::output(w, h);
            options.aa = !moving;
            self.buffer = self.renderer.render(&self.scene, self.frame, options);
            self.upload_view(ui.ctx());
            self.redraw = moving;
        }
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0., gray(14));
        painter.image(
            self.texture.as_ref().unwrap().id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        painter.rect_stroke(rect, 0., Stroke::new(1_f32, gray(85)), StrokeKind::Outside);
        let at = rect.left_top() - vec2(-9., 18.);
        icon(&painter, at, "camera", 16., gray(219));
        painter.text(
            at + vec2(16., 0.),
            Align2::LEFT_CENTER,
            "Câmera   ·   16:9",
            bold(13.),
            gray(219),
        );
        let lens = if cam.ortho {
            "Ortográfica".to_owned()
        } else {
            format!("{:.1}°", cam.fov)
        };
        painter.text(
            rect.right_top() - vec2(0., 18.),
            Align2::RIGHT_CENTER,
            lens,
            font(13.),
            gray(186),
        );
        painter.text(
            rect.left_bottom() + vec2(0., 18.),
            Align2::LEFT_CENTER,
            format!("Quadro {}   /   {}", self.current(), self.scene.end),
            font(12.),
            gray(167),
        );
    }
}
