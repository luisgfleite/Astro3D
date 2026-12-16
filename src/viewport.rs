use super::*;
use astro3d::render::View;
use astro3d::{
    extrude::{Extrusion, pick_face},
    mesh::Mesh,
};
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

fn screen_dir(view: &View, axis: Vec3) -> Vec2 {
    vec2(view.right.dot(axis), -view.up.dot(axis))
}
fn axes() -> [Vec3; 3] {
    [Vec3::X, Vec3::Y, Vec3::Z]
}
fn projection(r: Rect, view: &View, p: Vec3) -> Pos2 {
    let pos = view.project(p);
    r.min + vec2(pos.x, pos.y)
}
fn gizmo_for(
    scene: &Scene,
    selected: Option<usize>,
    frame: f32,
    view: &View,
    rect: Rect,
    worlds: &[glam::Mat4],
    tool: Tool,
) -> Option<gizmo::Gizmo> {
    let i = selected?;
    let o = &scene.objects[i];
    let pivot = worlds[i].w_axis.truncate();
    if o.hidden || o.skin.is_some() || tool == Tool::Extrude || view.project(pivot).z <= 0.01 {
        return None;
    }
    let mut orientation = o.at(frame).quat();
    let mut parent = o.parent;
    while let Some(j) = parent {
        let node = &scene.objects[j];
        orientation = node.at(frame).quat() * orientation;
        parent = node.parent;
    }
    Some(gizmo::Gizmo::new(
        view,
        projection(rect, view, pivot),
        orientation.normalize(),
        tool,
        o.joint,
    ))
}

impl Studio {
    pub fn upload_view(&mut self, ctx: &Context) {
        let size = [self.buffer.w, self.buffer.h];
        let image = if self.buffer.rgb {
            ColorImage::from_rgb(size, &self.buffer.pixels)
        } else {
            ColorImage::from_gray(size, &self.buffer.pixels)
        };
        if let Some(texture) = &mut self.texture {
            texture.set(image, TextureOptions::LINEAR);
        } else {
            self.texture = Some(ctx.load_texture("viewport", image, TextureOptions::LINEAR));
        }
    }
    pub fn viewport(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::new().fill(gray(30)))
            .show(ctx, |ui| {
                if self.camera_view || (self.playing && !self.scene.camera_keys.is_empty()){
                    self.camera_preview(ui);
                    return;
                }
                let r = ui.max_rect();
                let response = ui.interact(r, Id::new("view"), Sense::click_and_drag());
                let view = View::new(self.scene.camera, r.width() as usize, r.height() as usize);
                let worlds=self.scene.worlds(self.frame);

                let cam = &mut self.scene.camera;
                let delta = ui.input(|i| i.pointer.delta());
                let pan = ui.input(|i| i.modifiers.shift);
                let ctrl = ui.input(|i| i.modifiers.ctrl);
                if response.hovered() {
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll != 0. {
                        cam.distance = (cam.distance * (-scroll * 0.003).exp()).clamp(0.1, 100000.);
                    }
                }
                let rotate = response.dragged_by(PointerButton::Secondary)
                    || response.dragged_by(PointerButton::Middle);
                if rotate {
                    if pan {
                        cam.target -=
                            (delta.x * view.right - delta.y * view.up) / view.scale(cam.distance);
                    } else {
                        cam.yaw -= delta.x * 0.009;
                        cam.pitch = (cam.pitch + delta.y * 0.009).clamp(-1.57, 1.57);
                    }
                }
                let gizmo=if self.playing {None}else{gizmo_for(&self.scene,self.selected,self.frame,&view,r,&worlds,self.tool)};
                let hovered=response.hover_pos().and_then(|pos|gizmo.as_ref()?.hit(pos));
                if hovered.is_some(){ctx.set_cursor_icon(CursorIcon::Grab);}
                if response.clicked()
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    let center_of=|i:usize|projection(r,&view,worlds[i].w_axis.truncate());
                    let joint=self.scene.objects.iter().enumerate().filter(|(i,o)|self.bones && o.joint && !o.hidden && center_of(*i).distance(pos)<11.).min_by(|(i,_),(j,_)|center_of(*i).distance(pos).total_cmp(&center_of(*j).distance(pos))).map(|(i,_)|i);
                    if hovered.is_none() || joint.is_some(){
                    self.selected = joint.or_else(||self.buffer.pick(
                        (pos.x - r.left()) / r.width(),
                        (pos.y - r.top()) / r.height(),
                    ));
                    }
                }
                if response.drag_started_by(PointerButton::Primary) {
                    self.extrusion=None;
                    if self.tool==Tool::Extrude && let Some(pos)=ui.input(|i|i.pointer.press_origin()){
                        self.seek(self.current());
                        let rel=pos-r.min;
                        if let Some(i)=self.buffer.pick(rel.x/r.width(),rel.y/r.height()){
                            self.selected=Some(i);
                            let obj=&self.scene.objects[i];
                            let mesh=Mesh::generate(obj);
                            let point=glam::Vec2::new(rel.x,rel.y);
                            if obj.skin.is_none() && obj.morphs.is_empty() && let Some(face)=pick_face(&mesh,&view,worlds[i],point)
                                && let Some(extrusion)=Extrusion::begin(mesh,face){
                                self.extrusion=Some((i,extrusion,obj.clone(),pos));
                            }
                        }
                    }
                    self.handle=ui.input(|i|i.pointer.press_origin()).and_then(|pos|gizmo.as_ref()?.start(pos));
                }
                let transform=response.dragged_by(PointerButton::Primary)
                    && (self.tool!=Tool::Select || self.handle.is_some());
                if transform && self.tool==Tool::Extrude{
                    if let Some((i,op,original,origin))=&self.extrusion
                        && let Some(pos)=response.interact_pointer_pos()
                        && let Some(obj)=self.scene.objects.get_mut(*i){
                        let amount=(origin.y-pos.y)/view.scale(self.scene.camera.distance);
                        if amount.abs()<0.0001{*obj=original.clone();}else{obj.uv=original.uv.clone();op.apply(obj,amount);}
                    }
                }else if transform && let Some(i) = self.selected && self.scene.objects[i].skin.is_none(){
                    let frame = self.current();
                    self.seek(frame);
                    let obj = &mut self.scene.objects[i];
                    let mut pose = obj.at(self.frame);
                    let mut movement = delta;
                    if pan {
                        movement *= 0.1;
                    }
                    let amount = movement.x - movement.y;
                    if let Some(drag)=&mut self.handle && let Some(pos)=response.interact_pointer_pos(){
                        ctx.set_cursor_icon(CursorIcon::Grabbing);
                        let axis=axes()[drag.handle.axis];
                        let parent_scale=obj.parent.map_or(1.,|p|worlds[p].transform_vector3(pose.quat()*axis).length());
                        let pixels=view.scale(view.project(worlds[i].w_axis.truncate()).z);
                        drag.apply(&mut pose,pos,pan,1./(parent_scale*pixels).max(1e-6));
                    }else{
                    match self.tool {
                        Tool::Move => {
                            let scale = view.scale(view.project(worlds[i].w_axis.truncate()).z);
                            let mut d = (movement.x * view.right - movement.y * view.up) / scale;
                            if let Some(a) = self.axis {
                                let axis = axes()[a];
                                let dir = screen_dir(&view, axis);
                                d =
                                    axis * (if dir.length() < 0.1 {
                                        amount
                                    } else {
                                        movement.dot(dir) / dir.length_sq()
                                    }) / scale;
                            }
                            pose.position += obj.parent.map_or(d,|p|worlds[p].inverse().transform_vector3(d));
                            pose.position =
                                pose.position.clamp(Vec3::splat(-1e5), Vec3::splat(1e5));
                        }
                        Tool::Rotate => {
                            if let Some(a) = self.axis {
                                pose.rotation[a] += amount * 0.65;
                            } else {
                                pose.rotation += Vec3::new(movement.y, movement.x, 0.) * 0.65;
                            }
                        }
                        Tool::Scale => {
                            let k = (amount * 0.009).exp();
                            if let Some(a) = self.axis {
                                pose.scale[a] *= k;
                            } else {
                                pose.scale *= k;
                            }
                            pose.scale = pose.scale.clamp(Vec3::splat(0.001), Vec3::splat(1e4));
                        }
                        Tool::Select | Tool::Extrude => {}
                    }
                    }
                    obj.edit(frame, pose, self.auto);
                }
                if response.drag_stopped() {
                    self.extrusion=None;
                    self.handle = None;
                    self.redraw = true;
                }
                let moving = rotate
                    || transform
                    || self.playing
                    || ui.input(|i| i.pointer.any_down() || i.smooth_scroll_delta != Vec2::ZERO);
                let factor = if moving {
                    (860. / r.width()).min(1.)
                } else {
                    (1650. / r.width()).min(1.)
                };
                let (w, h) = (
                    (r.width() * factor) as usize,
                    (r.height() * factor) as usize,
                );
                if self.redraw || self.buffer.w != w || self.buffer.h != h || rotate || transform {
                    self.buffer = self.renderer.render_view(
                        &self.scene,
                        self.frame,
                        self.scene.camera,
                        Options {
                            width: w,
                            height: h,
                            mode: self.mode,
                            grid: self.grid,
                            selected: self.selected,
                            aa: !moving,
                        },
                    );
                    self.upload_view(ctx);
                    self.redraw = false;
                }
                let painter = ui.painter_at(r);
                painter.image(
                    self.texture.as_ref().unwrap().id(),
                    r,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
                let view=View::new(self.scene.camera,r.width() as usize,r.height() as usize);
                let worlds=self.scene.worlds(self.frame);
                let center_of=|i:usize|projection(r,&view,worlds[i].w_axis.truncate());
                if self.bones {
                    for (i,o) in self.scene.objects.iter().enumerate().filter(|(_,o)|o.joint && !o.hidden){
                        if let Some(p)=o.parent.filter(|&j|self.scene.objects[j].joint && !self.scene.objects[j].hidden){
                            let line=[center_of(p),center_of(i)];
                            let selected=self.selected==Some(i);
                            painter.line_segment(line,Stroke::new(4_f32,gray(23)));
                            painter.line_segment(line,Stroke::new(if selected{2.6_f32}else{1.4_f32},gray(if selected{255}else{185})));
                        }
                    }
                    for (i,o) in self.scene.objects.iter().enumerate().filter(|(_,o)|o.joint && !o.hidden){
                        let selected=self.selected==Some(i);
                        let pos=center_of(i);
                        painter.circle(pos,if selected{6.}else{4.},gray(if selected{255}else{27}),Stroke::new(1.5_f32,gray(if selected{20}else{231})));
                        if !selected && response.hover_pos().is_some_and(|p|p.distance(pos)<10.){
                            let label=painter.layout_no_wrap(o.name.clone(),font(12.),gray(248));
                            let at=pos+vec2(12.,-label.size().y*0.5);
                            painter.rect_filled(Rect::from_min_size(at,label.size()).expand(4.),3.,gray(23));
                            painter.galley(at,label,gray(248));
                        }
                    }
                }
                if !self.playing && let Some(gizmo)=gizmo_for(&self.scene,self.selected,self.frame,&view,r,&worlds,self.tool){
                    let active=self.handle.as_ref().map(|drag|drag.handle).or(hovered);
                    gizmo.paint(&painter,active,self.axis);
                }
                let bar = Rect::from_min_size(r.min + vec2(17., 16.), vec2(39., 234.));
                painter.rect_filled(bar, 8, gray(24));
                painter.rect_stroke(bar, 8, Stroke::new(1_f32, gray(61)), StrokeKind::Inside);
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(bar.shrink(4.))
                        .layout(Layout::top_down(Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 6.;
                        for (id, tip, t) in [
                            ("select", "Selecionar e transformar  ·  Q", Tool::Select),
                            ("move", "Mover  ·  G", Tool::Move),
                            ("rotate", "Girar  ·  R", Tool::Rotate),
                            ("scale", "Escalar  ·  S", Tool::Scale),
                            ("extrude", "Extrudar face  ·  E\nArraste para cima ou para baixo. Converte o objeto em malha.",Tool::Extrude),
                        ] {
                            if tool(ui, id, tip, t == self.tool, 31.).clicked() {
                                self.tool = t;
                                self.axis = None;
                            }
                        }
                        ui.add_space(1.);
                        line(ui);
                        if tool(ui, "focus", "Enquadrar seleção  ·  F", false, 31.).clicked() {
                            frame_all(&mut self.scene, self.frame, self.selected);
                        }
                    },
                );
                let caption = if self.scene.camera.ortho {
                    "Ortográfica"
                } else {
                    "Perspectiva"
                };
                let caption_rect = Rect::from_min_size(r.min + vec2(70., 19.), vec2(110., 27.));
                painter.text(
                    caption_rect.left_center(),
                    Align2::LEFT_CENTER,
                    caption,
                    bold(13.),
                    gray(212),
                );
                icon(
                    &painter,
                    caption_rect.left_center() + vec2(80., 0.),
                    "down",
                    14.,
                    gray(200),
                );
                if self.tool==Tool::Extrude{
                    painter.text(caption_rect.left_bottom()+vec2(0.,8.),Align2::LEFT_TOP,"Extrusão  ·  Arraste uma face na vertical",font(13.),gray(230));
                }
                if ui
                    .interact(caption_rect, Id::new("ortho"), Sense::click())
                    .on_hover_text("Alternar projeção")
                    .clicked()
                {
                    self.scene.camera.ortho = !self.scene.camera.ortho;
                }
                let top = Rect::from_min_size(r.right_top() + vec2(-166., 14.), vec2(150., 35.));
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(top)
                        .layout(Layout::right_to_left(Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 4.;
                        for (m, id, txt) in [
                            (Mode::Wire, "cube", "Aramado"),
                            (Mode::Flat, "flat", "Fosco"),
                            (Mode::Solid, "solid", "Sólido"),
                        ] {
                            if tool(ui, id, txt, self.mode == m, 29.).clicked() {
                                self.mode = m;
                                self.redraw = true;
                            }
                        }
                        ui.add_space(5.);
                        if tool(ui, "grid", "Grade do chão", self.grid, 28.).clicked() {
                            self.grid = !self.grid;
                            self.redraw = true;
                        }
                    },
                );
                let origin = r.right_top() + vec2(-66., 113.);
                for (idx, axis) in axes().into_iter().enumerate() {
                    let dir = screen_dir(&view, axis);
                    let end = origin + dir * 35.;
                    painter
                        .line_segment([origin - dir * 25., origin], Stroke::new(1_f32, gray(91)));
                    painter.line_segment([origin, end], Stroke::new(1.2_f32, gray(184)));
                    painter.circle_filled(origin - dir * 25., 3., gray(97));
                    let res = ui.interact(
                        Rect::from_center_size(end, Vec2::splat(19.)),
                        Id::new(("orientation", idx)),
                        Sense::click(),
                    );
                    painter.circle_filled(end, 9., gray(if res.hovered() { 249 } else { 180 }));
                    painter.text(
                        end,
                        Align2::CENTER_CENTER,
                        ["X", "Y", "Z"][idx],
                        bold(10.),
                        gray(21),
                    );
                    if res.on_hover_text("Alinhar vista").clicked() {
                        let cam = &mut self.scene.camera;
                        (cam.yaw, cam.pitch) = match idx {
                            0 => (FRAC_PI_2, 0.),
                            1 => (0., FRAC_PI_2 - 0.001),
                            _ => (0., 0.),
                        };
                        if ctrl {
                            cam.yaw += PI;
                            cam.pitch = -cam.pitch;
                        }
                    }
                }
                if let Some(i) = self.selected {
                    let o = &self.scene.objects[i];
                    let at = r.left_bottom() + vec2(23., -24.);
                    icon(&painter, at, shape_icon(o.shape), 17., gray(200));
                    painter.text(
                        at + vec2(16., 0.),
                        Align2::LEFT_CENTER,
                        o.name.chars().take(36).collect::<String>(),
                        bold(13.),
                        gray(202),
                    );
                }
                let time = self.current() as f32 / self.scene.fps as f32;
                painter.text(
                    r.right_bottom() - vec2(19., 23.),
                    Align2::RIGHT_CENTER,
                    format!(
                        "{:02}:{:02}:{:02}",
                        time as u32 / 60,
                        time as u32 % 60,
                        self.current() % self.scene.fps
                    ),
                    FontId::monospace(12.),
                    gray(185),
                );
            });
    }
}
