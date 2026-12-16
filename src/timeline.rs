use super::*;

impl Studio {
    pub fn timeline(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("timeline")
            .default_height(202.)
            .height_range(134.0..=320.)
            .resizable(true)
            .frame(Frame::new().fill(gray(24)))
            .show(ctx, |ui| {
                let header =
                    Rect::from_min_size(ui.min_rect().min, vec2(ui.available_width(), 43.));
                let wide = header.width() > 840.;
                ui.allocate_ui_with_layout(
                    header.size(),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add_space(10.);
                        title(ui, "clock", if wide { "Linha do tempo" } else { "Tempo" });
                        ui.add_space(4.);
                        let mut f = self.current();
                        if ui
                            .add_sized([53., 26.], DragValue::new(&mut f).range(0..=self.scene.end))
                            .on_hover_text("Quadro atual")
                            .changed()
                        {
                            self.seek(f);
                        }
                        ui.spacing_mut().item_spacing.x = 3.;
                        let gap = header.center().x - ui.next_widget_position().x - 85.;
                        ui.add_space(gap.max(0.));
                        if tool(ui, "start", "Ir ao início", false, 27.).clicked() {
                            self.seek(0);
                        }
                        if tool(ui, "prev", "Quadro anterior", false, 27.).clicked() {
                            self.seek(self.current().saturating_sub(1));
                        }
                        if tool(
                            ui,
                            if self.playing { "pause" } else { "play" },
                            "Reproduzir ou pausar  ·  Espaço",
                            true,
                            30.,
                        )
                        .clicked()
                        {
                            self.play();
                        }
                        if tool(ui, "next", "Próximo quadro", false, 27.).clicked() {
                            self.seek(self.current() + 1);
                        }
                        if tool(ui, "end", "Ir ao final", false, 27.).clicked() {
                            self.seek(self.scene.end);
                        }
                        if wide && tool(ui, "loop", "Repetir animação", self.looping, 26.).clicked()
                        {
                            self.looping = !self.looping;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(9.);
                            let f = self.current();
                            let has_key = if self.camera_view {
                                self.scene.camera_keys.contains_key(&f)
                            } else {
                                self.selected.is_some_and(|i| {
                                    self.scene.objects[i].keys.contains_key(&f)
                                        || self.scene.objects[i].morph_keys.contains_key(&f)
                                })
                            };
                            if tool(
                                ui,
                                if has_key { "key_on" } else { "key" },
                                if has_key {
                                    "Excluir chave  ·  Shift+I"
                                } else {
                                    "Inserir chave  ·  I"
                                },
                                false,
                                29.,
                            )
                            .clicked()
                            {
                                if has_key {
                                    self.unkey();
                                } else {
                                    self.key();
                                }
                            }
                            if tool(
                                ui,
                                "auto",
                                "Criar a primeira chave ao editar",
                                self.auto,
                                28.,
                            )
                            .clicked()
                            {
                                self.auto = !self.auto;
                            }
                            ui.add_space(3.);
                            let min = self
                                .scene
                                .objects
                                .iter()
                                .filter_map(|o| o.last_key())
                                .chain(self.scene.camera_keys.keys().next_back())
                                .max()
                                .copied()
                                .unwrap_or(1)
                                .max(1);
                            if ui
                                .add_sized(
                                    [48., 26.],
                                    DragValue::new(&mut self.scene.end).range(min..=36000),
                                )
                                .on_hover_text("Último quadro")
                                .changed()
                            {
                                self.seek(self.current());
                            }
                            if wide {
                                ui.label(RichText::new("Fim ").color(gray(153)).size(12.));
                                ui.add_space(6.);
                            }
                            ui.add_sized(
                                [66., 26.],
                                DragValue::new(&mut self.scene.fps)
                                    .suffix(" fps")
                                    .range(1..=120),
                            )
                            .on_hover_text("Quadros por segundo");
                        });
                    },
                );
                ui.spacing_mut().item_spacing.y = 0.;
                let (r, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                let label_w = if wide { 173. } else { 130. };
                let start = r.left() + label_w + 17.;
                let end = r.right() - 23.;
                let step = (end - start) / self.scene.end as f32;
                let x = |f: f32| start + step * f;
                let tick = [
                    1, 2, 5, 10, 12, 15, 20, 30, 50, 60, 100, 200, 500, 1000, 2000, 5000, 10000,
                ]
                .into_iter()
                .find(|t| step * (*t as f32) > 49.)
                .unwrap_or(10000);
                let ruler = Rect::from_min_size(r.min, vec2(r.width(), 25.));
                let p = ui.painter_at(r);
                p.rect_filled(ruler, 0, gray(32));
                p.text(
                    ruler.left_center() + vec2(16., 0.),
                    Align2::LEFT_CENTER,
                    "Objetos",
                    font(12.),
                    gray(176),
                );
                for f in (0..=self.scene.end).step_by(tick) {
                    let xx = x(f as f32);
                    p.text(
                        pos2(xx, ruler.center().y - 1.),
                        Align2::CENTER_CENTER,
                        f.to_string(),
                        FontId::monospace(11.),
                        gray(172),
                    );
                    for k in 1..5 {
                        let dx = xx + step * tick as f32 * k as f32 / 5.;
                        if dx < end {
                            p.vline(
                                dx,
                                ruler.bottom() - 4.0..=ruler.bottom(),
                                Stroke::new(1_f32, gray(84)),
                            );
                        }
                    }
                }
                let scroll_rect = Rect::from_min_max(ruler.left_bottom(), r.max);
                let mut seek = None;
                let mut moved = None;
                let to_frame = |at: f32| {
                    ((at - start) / step)
                        .round()
                        .clamp(0., self.scene.end as f32) as u32
                };
                let ruler_res = ui.interact(
                    Rect::from_min_max(ruler.min + vec2(label_w, 0.), ruler.max),
                    Id::new("scrub"),
                    Sense::click_and_drag(),
                );
                if (ruler_res.is_pointer_button_down_on() || ruler_res.clicked())
                    && let Some(pos) = ruler_res.interact_pointer_pos()
                {
                    seek = Some(to_frame(pos.x));
                }
                ui.scope_builder(UiBuilder::new().max_rect(scroll_rect), |ui| {
                    ScrollArea::vertical()
                        .id_salt("tracks")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let camera_row = self.camera_view || !self.scene.camera_keys.is_empty();
                            let rows = camera_row
                                .then_some(None)
                                .into_iter()
                                .chain(self.scene.objects.iter().enumerate().map(Some));
                            for (row_index, entry) in rows.enumerate() {
                                let idx = entry.map(|(id, _)| id);
                                let (row, res) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 27.),
                                    Sense::click_and_drag(),
                                );
                                if !ui.is_rect_visible(row) {
                                    continue;
                                }
                                let active = if self.camera_view {
                                    idx.is_none()
                                } else {
                                    idx.is_some() && self.selected == idx
                                };
                                let p = ui.painter_at(row);
                                p.rect_filled(
                                    row,
                                    0,
                                    gray(if active {
                                        43
                                    } else if row_index % 2 == 1 {
                                        28
                                    } else {
                                        25
                                    }),
                                );
                                let mid = row.center().y;
                                icon(
                                    &p,
                                    pos2(row.left() + 23., mid),
                                    entry.map_or("camera", |(_, o)| {
                                        if o.joint { "key" } else { shape_icon(o.shape) }
                                    }),
                                    15.,
                                    gray(if active { 240 } else { 160 }),
                                );
                                let label =
                                    Rect::from_min_size(row.min, vec2(label_w - 4., row.height()));
                                p.with_clip_rect(label.intersect(ui.clip_rect())).text(
                                    pos2(row.left() + 39., mid),
                                    Align2::LEFT_CENTER,
                                    entry.map_or("Câmera", |(_, o)| o.name.as_str()),
                                    font(12.),
                                    gray(if active { 241 } else { 178 }),
                                );
                                for f in (0..=self.scene.end).step_by(tick) {
                                    p.vline(
                                        x(f as f32),
                                        row.y_range(),
                                        Stroke::new(1_f32, gray(if active { 56 } else { 38 })),
                                    );
                                }
                                let frames: std::collections::BTreeSet<u32> =
                                    if let Some((_, o)) = entry {
                                        o.keys.keys().chain(o.morph_keys.keys()).copied().collect()
                                    } else {
                                        self.scene.camera_keys.keys().copied().collect()
                                    };
                                if let (Some(a), Some(b)) = (frames.first(), frames.last()) {
                                    p.hline(
                                        x(*a as f32)..=x(*b as f32),
                                        mid,
                                        Stroke::new(1_f32, gray(if active { 115 } else { 74 })),
                                    );
                                }
                                for &key in &frames {
                                    icon(
                                        &p,
                                        pos2(x(key as f32), mid),
                                        "key_on",
                                        13.,
                                        gray(if active { 253 } else { 161 }),
                                    );
                                }
                                if let Some(pos) = res.interact_pointer_pos() {
                                    let nearest = |px: f32| {
                                        frames
                                            .iter()
                                            .copied()
                                            .find(|&k| (x(k as f32) - px).abs() < 7.)
                                    };
                                    if res.clicked() || res.drag_started() {
                                        self.camera_view = idx.is_none();
                                        if idx.is_some() {
                                            self.selected = idx;
                                        }
                                        let origin = if res.drag_started() {
                                            ui.input(|i| i.pointer.press_origin()).unwrap_or(pos)
                                        } else {
                                            pos
                                        };
                                        if origin.x > start - 10. {
                                            let k = nearest(origin.x);
                                            seek = Some(k.unwrap_or_else(|| to_frame(origin.x)));
                                            if res.drag_started() {
                                                self.drag_key = k.map(|k| (idx, k));
                                            }
                                        }
                                    }
                                    if res.dragged() && pos.x >= start - 10. {
                                        let dest = to_frame(pos.x);
                                        seek = Some(dest);
                                        if let Some((i, old)) = self.drag_key
                                            && i == idx
                                            && !frames.contains(&dest)
                                        {
                                            moved = Some((i, old, dest));
                                        }
                                    }
                                }
                            }
                        });
                });
                if let Some((i, old, dest)) = moved {
                    if let Some(index) = i {
                        let obj = &mut self.scene.objects[index];
                        if let Some(pose) = obj.keys.remove(&old) {
                            obj.keys.insert(dest, pose);
                        }
                        if let Some(weights) = obj.morph_keys.remove(&old) {
                            obj.morph_keys.insert(dest, weights);
                        }
                    } else if let Some(shot) = self.scene.camera_keys.remove(&old) {
                        self.scene.camera_keys.insert(dest, shot);
                    }
                    self.drag_key = Some((i, dest));
                }
                if !ui.input(|i| i.pointer.any_down()) {
                    self.drag_key = None;
                }
                if let Some(f) = seek {
                    self.seek(f);
                }
                p.vline(
                    r.left() + label_w,
                    r.y_range(),
                    Stroke::new(1_f32, gray(57)),
                );
                let xx = x(self.frame);
                p.vline(xx, r.y_range(), Stroke::new(1.4_f32, gray(236)));
                let tab = Rect::from_center_size(pos2(xx, ruler.center().y), vec2(31., 20.));
                p.rect_filled(tab, 4, gray(234));
                p.text(
                    tab.center(),
                    Align2::CENTER_CENTER,
                    self.current().to_string(),
                    FontId::monospace(11.),
                    gray(19),
                );
            });
    }
}
