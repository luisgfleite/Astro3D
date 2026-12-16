use super::*;
use astro3d::scene::Curve;
use glam::Vec3;
impl Studio {
    fn add_menu(&mut self, ui: &mut Ui) {
        if ui.button("Câmera da cena   C").clicked() {
            ui.close_menu();
            self.camera_view = true;
            if self.scene.camera_keys.is_empty() {
                self.record_camera(self.scene.camera);
            }
            self.redraw = true;
        }
        ui.separator();
        for kind in Primitive::BUILTINS {
            if ui.button(kind.label()).clicked() {
                let mut obj = Object::new(kind);
                obj.pose.position = self.scene.camera.target;
                self.add(obj);
                ui.close_menu();
            }
        }
        ui.separator();
        if ui.button("Importar rig ou malha…").clicked() {
            ui.close_menu();
            self.import();
        }
    }
    fn export_menu(&mut self, ui: &mut Ui) {
        for (text, kind) in [
            ("Cena e rig   .glb", Format::Glb),
            ("glTF incorporado   .gltf", Format::Gltf),
            ("FBX via Blender   .fbx", Format::Fbx),
            ("Animação Roblox   .rbxm", Format::Rbxm),
            ("Animação Roblox XML   .rbxmx", Format::Rbxmx),
            ("Vídeo 1920 × 1080   .mp4", Format::Mp4),
            ("Animação 800 × 500   .gif", Format::Gif),
            ("Pose atual   .obj", Format::Obj),
            ("Imagem 1920 × 1080   .png", Format::Png),
        ] {
            if ui.button(text).clicked() {
                ui.close_menu();
                self.export(kind);
            }
        }
    }
    pub fn header(&mut self, ctx: &Context) {
        TopBottomPanel::top("top")
            .exact_height(52.)
            .frame(
                Frame::new()
                    .fill(gray(20))
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(ctx, |ui| {
                let r = ui.max_rect();
                ui.horizontal_centered(|ui| {
                    icon(
                        ui.painter(),
                        r.left_center() + vec2(13., 0.),
                        "logo",
                        26.,
                        gray(248),
                    );
                    ui.add_space(27.);
                    ui.label(RichText::new("Astro3D").font(bold(18.)).color(gray(245)));
                    ui.add_space(12.);
                    ui.menu_button("Arquivo", |ui| {
                        for (s, a) in [
                            ("Novo projeto     Ctrl+N", Action::New),
                            ("Abrir…                 Ctrl+O", Action::Open),
                            ("Cena de exemplo", Action::Demo),
                        ] {
                            if ui.button(s).clicked() {
                                ui.close_menu();
                                self.request(a);
                            }
                        }
                        ui.separator();
                        if ui.button("Salvar                 Ctrl+S").clicked() {
                            ui.close_menu();
                            self.save(false);
                        }
                        if ui.button("Salvar como…").clicked() {
                            ui.close_menu();
                            self.save(true);
                        }
                        ui.separator();
                        if ui.button("Importar…").clicked() {
                            ui.close_menu();
                            self.import();
                        }
                        ui.menu_button("Exportar", |ui| self.export_menu(ui));
                    });
                    ui.menu_button("Editar", |ui| {
                        if ui.button("Desfazer     Ctrl+Z").clicked() {
                            ui.close_menu();
                            self.restore(false);
                        }
                        if ui.button("Refazer        Ctrl+Y").clicked() {
                            ui.close_menu();
                            self.restore(true);
                        }
                        ui.separator();
                        if ui.button("Duplicar      Ctrl+D").clicked() {
                            ui.close_menu();
                            self.duplicate();
                        }
                        if ui.button("Excluir              Del").clicked() {
                            ui.close_menu();
                            self.delete();
                        }
                    });
                    ui.menu_button("Adicionar", |ui| self.add_menu(ui));
                    ui.menu_button("Rig", |ui| {
                        ui.checkbox(&mut self.bones, "Mostrar ossos     B");
                        ui.menu_button("Poses", |ui| self.pose_actions(ui));
                        ui.separator();
                        if ui.button("Importar rig…").clicked() {
                            ui.close_menu();
                            self.import();
                        }
                        ui.horizontal(|ui| {
                            ui.label("Índice do clipe");
                            ui.add(DragValue::new(&mut self.clip_index).range(0..=999));
                        });
                        ui.separator();
                        for kind in ["R15", "R6"] {
                            if ui.button(format!("Adicionar Roblox {kind}")).clicked() {
                                ui.close_menu();
                                self.insert_scene(astro3d::roblox::template(kind));
                            }
                        }
                        if ui
                            .button("Aplicar animação ao rig…")
                            .on_hover_text("Substitui os quadros dos ossos. Ctrl+Z desfaz.")
                            .clicked()
                        {
                            ui.close_menu();
                            self.apply_clip();
                        }
                        ui.separator();
                        if ui.button("Exportar rig   .glb").clicked() {
                            ui.close_menu();
                            self.export(Format::Glb);
                        }
                        if ui.button("Exportar animação   .rbxm").clicked() {
                            ui.close_menu();
                            self.export(Format::Rbxm);
                        }
                    });
                    ui.menu_button("Render", |ui| {
                        let style = &mut self.scene.style;
                        ui.checkbox(&mut style.cel, "Cel shading");
                        ui.add_enabled(
                            style.cel,
                            Slider::new(&mut style.bands, 2..=6).text("Tons"),
                        );
                        ui.separator();
                        ui.checkbox(&mut style.outlines, "Contornos");
                        ui.add_enabled(
                            style.outlines,
                            Slider::new(&mut style.width, 1..=5)
                                .text("Espessura")
                                .suffix(" px"),
                        );
                    });
                    if ui.button("Atalhos").clicked() {
                        self.help = true;
                    }
                    if r.width() > 1240. {
                        let mut text = self.name.chars().take(34).collect::<String>();
                        if self.scene != self.saved {
                            text.push_str("  •");
                        }
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            text,
                            bold(13.),
                            gray(182),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.scope(|ui| {
                            ui.style_mut().visuals.widgets.inactive.weak_bg_fill = gray(237);
                            ui.style_mut().visuals.widgets.hovered.weak_bg_fill = gray(255);
                            ui.style_mut().visuals.widgets.open.weak_bg_fill = gray(214);
                            ui.spacing_mut().button_padding = vec2(14., 7.);
                            let res = ui.menu_button(
                                RichText::new("Exportar      ")
                                    .font(bold(13.))
                                    .color(gray(18)),
                                |ui| {
                                    ui.set_style(ctx.style());
                                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                        self.export_menu(ui)
                                    });
                                },
                            );
                            icon(
                                ui.painter(),
                                res.response.rect.right_center() - vec2(16., 0.),
                                "down",
                                15.,
                                gray(18),
                            );
                            res.response.on_hover_text("Exportar cena ou imagem");
                        });
                        if tool(ui, "save", "Salvar projeto  ·  Ctrl+S", false, 32.).clicked() {
                            self.save(false);
                        }
                        if tool(ui, "open", "Abrir projeto  ·  Ctrl+O", false, 32.).clicked() {
                            self.request(Action::Open);
                        }
                        ui.add_space(4.);
                        ui.separator();
                        if tool(ui, "redo", "Refazer  ·  Ctrl+Y", false, 30.).clicked() {
                            self.restore(true);
                        }
                        if tool(ui, "undo", "Desfazer  ·  Ctrl+Z", false, 30.).clicked() {
                            self.restore(false);
                        }
                    });
                });
            });
    }
    pub fn status(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("foot").exact_height(26.).frame(Frame::new().fill(gray(18)).inner_margin(Margin::symmetric(14,0))).show(ctx,|ui|{
            ui.horizontal_centered(|ui|{
                if self.message.as_ref().is_some_and(|(_,t)|t.elapsed().as_secs()>=7){self.message=None;}
                if let Some((msg,_))=&self.message {
                    ui.label(RichText::new(msg.chars().take(125).collect::<String>()).size(12.).color(gray(244))).on_hover_text(msg);
                    ctx.request_repaint_after(Duration::from_secs(1));
                }else{
                    let hint=if self.camera_view {
                        "C  Vista livre      •      Botão direito  Orbitar      •      Shift + direito  Deslocar      •      Roda  Zoom      •      I  Gravar"
                    } else {
                        "Botão direito  Orbitar      •      Shift + direito  Deslocar      •      Roda  Zoom      •      F  Enquadrar      •      C  Câmera"
                    };
                    ui.label(RichText::new(hint).size(11.5).color(gray(160)));
                }
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    let (v,f)=self.renderer.stats();
                    ui.label(RichText::new(format!("{v} vértices      {f} triângulos      |      v{}",env!("CARGO_PKG_VERSION"))).size(11.5).color(gray(155)));
                });
            });
        });
    }
    pub fn inspector(&mut self, ctx: &Context) {
        SidePanel::right("inspector")
            .default_width(304.)
            .width_range(284.0..=420.)
            .frame(
                Frame::new()
                    .fill(gray(26))
                    .inner_margin(Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    title(ui, "layers", "Cena");
                    let count = self.scene.objects.len();
                    ui.label(RichText::new(format!("  {count}")).color(gray(140)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.menu_button(RichText::new("+").size(16.), |ui| self.add_menu(ui))
                            .response
                            .on_hover_text("Adicionar objeto");
                        if ui.selectable_label(self.camera_view,"Câmera").on_hover_text("Câmera e vista livre · C").clicked(){self.toggle_camera();}
                    });
                });
                ui.add_space(4.);
                let h = (ui.available_height() * 0.24).clamp(132., 242.);
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), h),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt("objects")
                            .max_height(h)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 2.;
                                let worlds=self.scene.worlds(self.frame);
                                let mut rows=Vec::new();
                                let mut stack:Vec<_>=self.scene.objects.iter().enumerate().rev().filter(|(_,o)|o.parent.is_none()).map(|(i,_)|(i,0usize)).collect();
                                while let Some((i,d))=stack.pop(){
                                    rows.push((i,d));
                                    stack.extend(self.scene.objects.iter().enumerate().rev().filter(|(_,o)|o.parent==Some(i)).map(|(j,_)|(j,d+1)));
                                }
                                for (idx,depth) in rows{
                                    let obj=&mut self.scene.objects[idx];
                                    let indent=depth.min(6) as f32*8.;
                                    let selected = !self.camera_view && self.selected == Some(idx);
                                    let (r, _) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 30.),
                                        Sense::hover(),
                                    );
                                    let btn = ui.interact(
                                        Rect::from_min_max(r.min, r.max - vec2(32., 0.)),
                                        Id::new(("obj", idx)),
                                        Sense::click(),
                                    );
                                    if btn.clicked() {
                                        self.camera_view=false;
                                        self.selected = Some(idx);
                                    }
                                    if btn.double_clicked() {
                                        self.camera_view=false;
                                        self.selected = Some(idx);
                                        self.scene.camera.target = worlds[idx].w_axis.truncate();
                                    }
                                    let p = ui.painter();
                                    if selected || btn.hovered() {
                                        p.rect_filled(r, 5, gray(if selected { 57 } else { 39 }));
                                    }
                                    let color = gray(if obj.hidden {
                                        110
                                    } else if selected {
                                        255
                                    } else {
                                        204
                                    });
                                    icon(
                                        p,
                                        r.left_center() + vec2(16.+indent, 0.),
                                        if obj.joint{"key"}else{shape_icon(obj.shape)},
                                        17.,
                                        color,
                                    );
                                    let txt = Rect::from_min_max(
                                        r.min + vec2(33.+indent, 0.),
                                        r.max - vec2(56., 0.),
                                    );
                                    p.with_clip_rect(txt.intersect(ui.clip_rect())).text(
                                        txt.left_center(),
                                        Align2::LEFT_CENTER,
                                        &obj.name,
                                        font(13.),
                                        color,
                                    );
                                    if obj.last_key().is_some() {
                                        icon(
                                            p,
                                            r.right_center() - vec2(44., 0.),
                                            "key",
                                            11.,
                                            gray(164),
                                        );
                                    }
                                    let eye = r.right_center() - vec2(16., 0.);
                                    let show = ui.interact(
                                        Rect::from_center_size(eye, Vec2::splat(24.)),
                                        Id::new(("eye", idx)),
                                        Sense::click(),
                                    );
                                    icon(
                                        p,
                                        eye,
                                        if obj.hidden { "hide" } else { "show" },
                                        17.,
                                        if show.hovered() { gray(255) } else { gray(154) },
                                    );
                                    if show.on_hover_text("Mostrar ou ocultar").clicked() {
                                        obj.hidden = !obj.hidden;
                                    }
                                }
                                if self.scene.objects.is_empty() {
                                    ui.weak("Adicione um objeto para começar.");
                                }
                            });
                    },
                );
                line(ui);
                ui.add_space(3.);
                if self.camera_view {
                    self.camera_panel(ui);
                    return;
                }
                ui.horizontal(|ui| {
                    title(ui, "sliders", "Propriedades");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tool(ui, "trash", "Excluir  ·  Del", false, 28.).clicked() {
                            self.delete();
                        }
                        if tool(ui, "duplicate", "Duplicar  ·  Ctrl+D", false, 28.).clicked() {
                            self.duplicate();
                        }
                    });
                });
                let Some(i) = self.selected else {
                    ui.weak("Selecione um objeto na cena.");
                    return;
                };
                if self.scene.objects[i].joint || self.scene.objects[i].skin.is_some() {
                    self.pose_actions(ui);
                    line(ui);
                }
                let f = self.current();
                let o = &mut self.scene.objects[i];
                let mut pose = o.at(self.frame);
                let mut changed = false;
                let mut appearance_result=Ok(false);
                ScrollArea::vertical().id_salt("props").show(ui, |ui| {
                    ui.add_space(3.);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Nome").color(gray(161)));
                        ui.add_space(5.);
                        ui.add(
                            TextEdit::singleline(&mut o.name)
                                .desired_width(ui.available_width())
                                .margin(Margin::symmetric(8, 6))
                                .char_limit(60),
                        );
                    });
                    ui.add_space(6.);
                    line(ui);
                    if let Some(skin)=&o.skin{
                        ui.label(format!("Malha ligada a {} ossos",skin.joints.len()));
                        ui.weak("Selecione uma junta para editar a pose.");
                    }else{
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if o.joint{"Pose local"}else{"Transformação"})
                                .font(bold(13.))
                                .color(gray(225)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if tool(ui, "rotate", "Redefinir transformação", false, 24.).clicked()
                            {
                                pose = if o.joint{o.pose}else{Default::default()};
                                changed = true;
                            }
                        });
                    });
                    for (idx, (label, v)) in [
                        ("Posição", &mut pose.position),
                        ("Rotação", &mut pose.rotation),
                        ("Escala", &mut pose.scale),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui.label(RichText::new(label).size(12.).color(gray(165)));
                        changed |= vector(ui, v, idx);
                        ui.add_space(2.);
                    }
                    ui.add_space(2.);
                    line(ui);
                    ui.add_space(3.);
                    }
                    if o.joint{
                        ui.weak("As poses gravam chaves automaticamente. B mostra ou oculta o esqueleto.");
                    }
                    if o.shape!=Primitive::Group {
                    appearance_result=appearance(ui,o,f,self.frame);
                    if o.skin.is_none(){
                    ui.label(RichText::new("Geometria").font(bold(13.)).color(gray(229)));
                    if !matches!(
                        o.shape,
                        Primitive::Plane | Primitive::Mesh | Primitive::Cube
                    ) {
                        param(
                            ui,
                            "Segmentos",
                            DragValue::new(&mut o.segments).range(3..=128),
                        );
                    }
                    if matches!(o.shape, Primitive::Torus | Primitive::Knot) {
                        param(
                            ui,
                            "Espessura",
                            DragValue::new(&mut o.thickness)
                                .speed(0.004)
                                .range(0.01..=1.)
                                .fixed_decimals(3),
                        );
                    }
                    if o.shape != Primitive::Plane {
                        param(
                            ui,
                            "Torção",
                            DragValue::new(&mut o.twist)
                                .speed(1.)
                                .range(-720.0..=720.)
                                .suffix("°"),
                        );
                        param(
                            ui,
                            "Afunilamento",
                            DragValue::new(&mut o.taper)
                                .speed(0.01)
                                .range(-0.95..=0.95)
                                .fixed_decimals(2),
                        );
                    }
                    ui.add_space(5.);
                    line(ui);
                    ui.add_space(3.);
                    }
                    ui.label(RichText::new("Material").font(bold(13.)).color(gray(229)));
                    for (label, val) in [("Tonalidade", &mut o.tone), ("Metálico", &mut o.metal)] {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [77., 25.],
                                Label::new(RichText::new(label).color(gray(170)))
                                    .halign(Align::Min),
                            );
                            ui.spacing_mut().slider_width = ui.available_width() - 56.;
                            ui.add(Slider::new(val, 0.0..=1.).fixed_decimals(2));
                        });
                    }
                    ui.add_space(7.);
                    line(ui);
                    ui.add_space(3.);
                    }
                    ui.label(RichText::new("Animação").font(bold(13.)).color(gray(229)));
                    ui.horizontal(|ui| {
                        ui.label("Interpolação");
                        ComboBox::from_id_salt("curve")
                            .selected_text(o.curve.label())
                            .show_ui(ui, |ui| {
                                for c in [Curve::Linear, Curve::Smooth, Curve::Step] {
                                    ui.selectable_value(&mut o.curve, c, c.label());
                                }
                            });
                    });
                });
                if changed {o.edit(f, pose, self.auto);}
                match appearance_result {
                    Ok(edited) if edited || changed => self.seek(f),
                    Err(e)=>self.notify(format!("{e:#}")),
                    _=>{}
                }
            });
    }
}
fn appearance(ui: &mut Ui, o: &mut Object, frame: u32, time: f32) -> anyhow::Result<bool> {
    use astro3d::appearance::{Material, Texture};
    let mut keyed = false;
    if o.shape == Primitive::Mesh {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Morph targets").font(bold(13.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button("Adicionar alvo…")
                    .on_hover_text("Malha com a mesma topologia e ordem de vértices")
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Malha de expressão", &["obj", "glb", "gltf", "astro"])
                        .pick_file()
                {
                    let scene = astro3d::interchange::open(&path, 0)?;
                    let mut matches = scene.objects.iter().filter(|t| {
                        t.mesh
                            .as_ref()
                            .is_some_and(|m| m.faces == o.mesh.as_ref().unwrap().faces)
                    });
                    let target = matches
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("Nenhuma malha compatível"))?;
                    anyhow::ensure!(
                        matches.next().is_none(),
                        "Use um arquivo com uma única malha compatível"
                    );
                    let name = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    o.add_morph(name, &astro3d::mesh::Mesh::generate(target))?;
                }
                Ok::<(), anyhow::Error>(())
            })
            .inner
        })
        .inner?;
        if !o.morphs.is_empty() {
            let mut weights = o.weights_at(time);
            let mut remove = None;
            for (i, (m, w)) in o.morphs.iter().zip(&mut weights).enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([95., 22.], Label::new(&m.name).truncate())
                            .on_hover_text(&m.name);
                        ui.spacing_mut().slider_width = (ui.available_width() - 89.).max(48.);
                        keyed |= ui
                            .add(
                                Slider::new(w, 0.0..=1.)
                                    .clamping(SliderClamping::Never)
                                    .fixed_decimals(2),
                            )
                            .changed();
                        if ui.small_button("×").on_hover_text("Excluir alvo").clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Gravar pesos").clicked() {
                    keyed = true;
                }
                if ui.button("Zerar").clicked() {
                    weights.fill(0.);
                    keyed = true;
                }
                if ui
                    .add_enabled(
                        o.morph_keys.contains_key(&frame),
                        Button::new("Apagar chave"),
                    )
                    .clicked()
                {
                    o.morph_keys.remove(&frame);
                }
            });
            if keyed {
                o.key_weights(frame, weights);
            }
            if let Some(i) = remove {
                o.morphs.remove(i);
                for values in o.morph_keys.values_mut() {
                    values.remove(i);
                }
                if o.morphs.is_empty() {
                    o.morph_keys.clear();
                }
            }
        }
        line(ui);
    }
    let mut default = Material::default();
    let slots = o.materials.len().max(1);
    for i in 0..slots {
        let mat = o.materials.get_mut(i).unwrap_or(&mut default);
        ui.push_id(("material", i), |ui| {
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut mat.tint)
                    .on_hover_text("Cor base");
                let name = if slots > 1 {
                    format!("Textura {}…", i + 1)
                } else {
                    "Textura…".to_owned()
                };
                if ui.button(name).on_hover_text("Abrir PNG ou JPEG").clicked()
                    && let Some(file) = rfd::FileDialog::new()
                        .add_filter("Textura", &["png", "jpg", "jpeg"])
                        .pick_file()
                {
                    mat.texture = Some(Arc::new(Texture::decode(std::fs::read(file)?)?));
                }
                if let Some(tex) = &mat.texture {
                    let (w, h) = tex.size();
                    ui.weak(format!("{w} × {h}"));
                    if ui
                        .small_button("×")
                        .on_hover_text("Remover textura")
                        .clicked()
                    {
                        mat.texture = None;
                    }
                }
                Ok::<(), anyhow::Error>(())
            })
            .inner
        })
        .inner?;
    }
    if o.materials.is_empty() && default != Material::default() {
        o.materials.push(default);
    }
    Ok(keyed)
}

fn vector(ui: &mut Ui, v: &mut Vec3, idx: usize) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 12.) / 3.;
        for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            let range = match idx {
                2 => 0.001..=10000.,
                1 => -1e6..=1e6,
                _ => -1e5..=1e5,
            };
            let edit = DragValue::new(&mut v[i])
                .speed(if idx == 1 { 0.5 } else { 0.01 })
                .fixed_decimals(if idx == 1 { 1 } else { 2 })
                .range(range)
                .prefix(format!("{axis}  "))
                .suffix(if idx == 1 { "°" } else { "" });
            changed |= ui.add_sized([w, 28.], edit).changed();
        }
    });
    changed
}
fn param(ui: &mut Ui, label: &str, value: DragValue<'_>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(gray(170)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_sized([110., 25.], value);
        });
    });
}
