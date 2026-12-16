#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod camera;
mod design;
mod gizmo;
mod panels;
mod poses;
mod timeline;
mod viewport;
use astro3d::{
    Object, Scene, export, frame_all,
    mesh::Shape as Primitive,
    render::{Buffer, Mode, Options, Renderer},
    scene::Camera,
};
use design::*;
use eframe::egui::*;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Default)]
enum Tool {
    #[default]
    Select,
    Move,
    Rotate,
    Scale,
    Extrude,
}
#[derive(Clone, Copy)]
enum Action {
    New,
    Demo,
    Open,
    Quit,
}
#[derive(Clone, Copy)]
enum Format {
    Glb,
    Gltf,
    Fbx,
    Rbxm,
    Rbxmx,
    Mp4,
    Gif,
    Obj,
    Png,
}
struct AnimationJob {
    worker: std::thread::JoinHandle<anyhow::Result<String>>,
    progress: Arc<AtomicU32>,
}
struct Studio {
    extrusion: Option<(usize, astro3d::extrude::Extrusion, Object, Pos2)>,
    job: Option<AnimationJob>,
    scene: Scene,
    saved: Scene,
    path: Option<PathBuf>,
    name: String,
    selected: Option<usize>,
    frame: f32,
    playing: bool,
    looping: bool,
    auto: bool,
    last: Instant,
    renderer: Renderer,
    buffer: Buffer,
    texture: Option<TextureHandle>,
    redraw: bool,
    mode: Mode,
    grid: bool,
    bones: bool,
    clip_index: usize,
    tool: Tool,
    axis: Option<usize>,
    handle: Option<gizmo::Drag>,
    pose_scope: poses::Scope,
    copied_pose: Option<poses::Clipboard>,
    undo: Vec<(Scene, Option<usize>)>,
    redo: Vec<(Scene, Option<usize>)>,
    editing: bool,
    skip_history: bool,
    message: Option<(String, Instant)>,
    pending: Option<Action>,
    can_close: bool,
    help: bool,
    screenshot: Option<PathBuf>,
    frames: u32,
    camera_view: bool,
    drag_key: Option<(Option<usize>, u32)>,
}
impl Studio {
    fn new(ctx: &Context, mut args: impl Iterator<Item = std::ffi::OsString>) -> Self {
        theme(ctx);
        let arg = args.next();
        let mut screenshot = None;
        let mut path = None;
        let mut scene = Scene::demo();
        let mut err = None;
        let mut name = "Orbital.astro".to_string();
        let file = if arg.as_deref() == Some(std::ffi::OsStr::new("--screenshot")) {
            screenshot = args.next().map(PathBuf::from);
            args.next()
        } else {
            arg
        };
        if let Some(file) = file.map(PathBuf::from) {
            match astro3d::interchange::open(&file, 0) {
                Ok(s) => {
                    name = file
                        .with_extension("astro")
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    scene = s;
                    if matches!(
                        astro3d::interchange::extension(&file).as_str(),
                        "astro" | "json"
                    ) {
                        path = Some(file);
                    }
                }
                Err(e) => err = Some((format!("{e:#}"), Instant::now())),
            }
        }
        Self {
            job: None,
            extrusion: None,
            selected: (!scene.objects.is_empty()).then_some(0),
            camera_view: !scene.camera_keys.is_empty(),
            saved: scene.clone(),
            scene,
            path,
            name,
            frame: 0.,
            playing: false,
            looping: true,
            auto: false,
            last: Instant::now(),
            renderer: Default::default(),
            buffer: Default::default(),
            texture: None,
            redraw: true,
            mode: Mode::Solid,
            grid: true,
            bones: true,
            clip_index: 0,
            tool: Tool::Select,
            axis: None,
            handle: None,
            pose_scope: Default::default(),
            copied_pose: None,
            undo: vec![],
            redo: vec![],
            editing: false,
            skip_history: false,
            message: err,
            pending: None,
            can_close: false,
            help: false,
            screenshot,
            frames: 0,
            drag_key: None,
        }
    }
    fn notify(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), Instant::now()));
    }
    fn current(&self) -> u32 {
        self.frame.round() as u32
    }
    fn seek(&mut self, f: u32) {
        self.playing = false;
        self.frame = f.min(self.scene.end) as f32;
        self.redraw = true;
    }
    fn play(&mut self) {
        if self.playing {
            self.seek(self.current());
        } else {
            if self.frame >= self.scene.end as f32 {
                self.frame = 0.;
            }
            self.playing = true;
            self.last = Instant::now();
        }
    }
    fn key(&mut self) {
        let f = self.current();
        self.seek(f);
        if self.camera_view {
            self.record_camera(self.scene.camera_at(f as f32));
        } else if let Some(i) = self.selected {
            let o = &mut self.scene.objects[i];
            o.keys.insert(f, o.at(f as f32));
            if !o.morphs.is_empty() {
                o.morph_keys.insert(f, o.weights_at(f as f32));
            }
        }
    }
    fn unkey(&mut self) {
        let f = self.current();
        self.seek(f);
        if self.camera_view {
            self.scene.camera_keys.remove(&f);
        } else if let Some(i) = self.selected {
            self.scene.objects[i].remove_key(f);
        }
    }
    fn restore(&mut self, redo: bool) {
        let (source, dest) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some((scene, sel)) = source.pop() {
            dest.push((std::mem::replace(&mut self.scene, scene), self.selected));
            self.selected = sel;
            self.seek(self.current());
            self.skip_history = true;
        }
    }
    fn add(&mut self, mut obj: Object) {
        if self.scene.objects.len() >= 1024 {
            self.notify("Limite de 1024 objetos");
            return;
        }
        let base = obj.name.clone();
        let mut count = 1;
        while self.scene.objects.iter().any(|o| o.name == obj.name) {
            obj.name = format!("{base}.{count:03}");
            count += 1;
        }
        self.camera_view = false;
        self.selected = Some(self.scene.objects.len());
        self.scene.objects.push(obj);
        self.tool = Tool::Move;
        self.seek(self.current());
    }
    fn duplicate(&mut self) {
        if let Some(i) = self.selected {
            let mut obj = self.scene.objects[i].clone();
            if obj.joint || obj.skin.is_some() {
                self.notify("Para duplicar o rig completo, importe o arquivo de novo");
                return;
            }
            obj.pose.position.x += 0.5;
            for key in obj.keys.values_mut() {
                key.position.x += 0.5;
            }
            self.add(obj);
        }
    }
    fn delete(&mut self) {
        if let Some(i) = self.selected.take() {
            if let Err(e) = self.scene.remove_object(i) {
                self.selected = Some(i);
                self.notify(e.to_string());
                return;
            }
            self.selected = self.scene.objects.len().checked_sub(1).map(|j| i.min(j));
        }
    }
    fn request(&mut self, a: Action) {
        self.playing = false;
        if self.scene != self.saved {
            self.pending = Some(a);
        } else {
            self.perform(a);
        }
    }
    fn perform(&mut self, a: Action) {
        self.pending = None;
        let (scene, path, name) = match a {
            Action::Quit => {
                self.can_close = true;
                return;
            }
            Action::New => (
                Scene {
                    camera: Camera {
                        target: glam::Vec3::ZERO,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                None,
                "Sem título.astro".into(),
            ),
            Action::Demo => (Scene::demo(), None, "Orbital.astro".into()),
            Action::Open => {
                let Some(file) = rfd::FileDialog::new()
                    .add_filter(
                        "Projetos, rigs e animações",
                        &[
                            "astro", "json", "glb", "gltf", "fbx", "rbxm", "rbxmx", "obj", "forma",
                        ],
                    )
                    .pick_file()
                else {
                    return;
                };
                let s = match astro3d::interchange::open(&file, self.clip_index) {
                    Ok(s) => s,
                    Err(e) => {
                        self.notify(format!("{e:#}"));
                        return;
                    }
                };
                let n = file
                    .with_extension("astro")
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let project = matches!(
                    astro3d::interchange::extension(&file).as_str(),
                    "astro" | "json"
                );
                (s, project.then_some(file), n)
            }
        };
        self.name = name;
        self.path = path;
        self.saved = scene.clone();
        self.camera_view = !scene.camera_keys.is_empty();
        self.scene = scene;
        self.selected = (!self.scene.objects.is_empty()).then_some(0);
        self.seek(0);
        self.tool = Tool::Select;
        self.undo.clear();
        self.redo.clear();
        self.skip_history = true;
    }
    fn save(&mut self, as_new: bool) -> bool {
        let mut path = if as_new { None } else { self.path.clone() };
        if path.is_none() {
            path = rfd::FileDialog::new()
                .set_file_name(&self.name)
                .add_filter("Projeto Astro3D", &["astro"])
                .save_file();
        }
        let Some(mut file) = path else {
            return false;
        };
        if file.extension().is_none() {
            file.set_extension("astro");
        }
        match self.scene.save(&file) {
            Ok(()) => {
                self.name = file
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                self.path = Some(file);
                self.saved = self.scene.clone();
                self.notify("Projeto salvo");
                true
            }
            Err(e) => {
                self.notify(format!("Erro ao salvar • {e:#}"));
                false
            }
        }
    }
    fn insert_scene(&mut self, incoming: anyhow::Result<Scene>) {
        match incoming.and_then(|s| self.scene.merge(s)) {
            Ok(i) => {
                self.camera_view = i == 0 && !self.scene.camera_keys.is_empty();
                self.selected = (i < self.scene.objects.len()).then_some(i);
                self.seek(0);
                self.tool = Tool::Select;
                self.bones = true;
                frame_all(&mut self.scene, 0., None);
                self.notify("Importação concluída");
            }
            Err(e) => self.notify(format!("{e:#}")),
        }
    }
    fn import(&mut self) {
        self.playing = false;
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Cena, rig, malha ou script",
                &[
                    "glb", "gltf", "fbx", "rbxm", "rbxmx", "astro", "obj", "forma",
                ],
            )
            .pick_file()
        {
            self.insert_scene(astro3d::interchange::open(&path, self.clip_index));
        }
    }
    fn apply_clip(&mut self) {
        self.playing = false;
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Animação de esqueleto",
                &["glb", "gltf", "fbx", "astro", "rbxm", "rbxmx"],
            )
            .pick_file()
        {
            match astro3d::interchange::apply_clip(&path, &mut self.scene, self.clip_index) {
                Ok(()) => {
                    self.seek(0);
                    self.notify("Animação aplicada ao rig");
                }
                Err(e) => self.notify(format!("{e:#}")),
            }
        }
    }
    fn export(&mut self, format: Format) {
        self.seek(self.current());
        let ext = match format {
            Format::Glb => "glb",
            Format::Gltf => "gltf",
            Format::Fbx => "fbx",
            Format::Rbxm => "rbxm",
            Format::Rbxmx => "rbxmx",
            Format::Mp4 => "mp4",
            Format::Gif => "gif",
            Format::Obj => "obj",
            Format::Png => "png",
        };
        let name = PathBuf::from(&self.name).with_extension(ext);
        let Some(mut file) = rfd::FileDialog::new()
            .set_file_name(name.to_string_lossy())
            .add_filter(ext, &[ext])
            .save_file()
        else {
            return;
        };
        if file.extension().is_none() {
            file.set_extension(ext);
        }
        if self.path.as_ref() == Some(&file)
            || !file
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        {
            self.notify("Confira a extensão do arquivo");
            return;
        }
        let result = match format {
            Format::Glb | Format::Gltf | Format::Fbx | Format::Rbxm | Format::Rbxmx => {
                astro3d::interchange::write(&self.scene, &file)
            }
            Format::Gif | Format::Mp4 => {
                let scene = self.scene.clone();
                let progress = Arc::new(AtomicU32::new(0));
                let signal = progress.clone();
                let worker = std::thread::spawn(move || {
                    let update = |fraction: f32| {
                        let previous = signal.load(Ordering::Relaxed);
                        previous != u32::MAX
                            && signal
                                .compare_exchange(
                                    previous,
                                    (fraction * 100.) as u32,
                                    Ordering::Relaxed,
                                    Ordering::Relaxed,
                                )
                                .is_ok()
                    };
                    if matches!(format, Format::Mp4) {
                        export::mp4(&scene, &file, 1920, 1080, update)?;
                    } else {
                        export::animated_gif(&scene, &file, update)?;
                    }
                    Ok(format!("Exportado • {}", file.display()))
                });
                self.job = Some(AnimationJob { worker, progress });
                return;
            }
            Format::Obj => export::obj(&self.scene, self.frame, &file),
            Format::Png => self
                .renderer
                .render(&self.scene, self.frame, Options::output(1920, 1080))
                .save(&file),
        };
        self.notify(match result {
            Ok(()) => format!("Exportado • {}", file.display()),
            Err(e) => format!("{e:#}"),
        });
    }
    fn shortcuts(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input() || self.pending.is_some() || self.help || self.job.is_some() {
            return;
        }
        let pressed = |key| ctx.input(|i| i.key_pressed(key));
        let mods = ctx.input(|i| i.modifiers);
        if mods.alt {
            if pressed(Key::C) {
                self.copy_pose();
            }
            if pressed(Key::V) {
                self.paste_pose(mods.shift, false);
            }
            if pressed(Key::M) {
                self.paste_pose(true, true);
            }
            return;
        }
        if mods.command {
            if pressed(Key::S) {
                self.save(mods.shift);
            }
            if pressed(Key::O) {
                self.request(Action::Open);
            }
            if pressed(Key::N) {
                self.request(Action::New);
            }
            if pressed(Key::Z) {
                self.restore(mods.shift);
            }
            if pressed(Key::Y) {
                self.restore(true);
            }
            if pressed(Key::D) && !self.camera_view {
                self.duplicate();
            }
            return;
        }
        if pressed(Key::C) || (self.camera_view && pressed(Key::Escape)) {
            self.toggle_camera();
        }
        if pressed(Key::B) {
            self.bones = !self.bones;
        }
        if pressed(Key::Space) {
            self.play();
        }
        if pressed(Key::Home) {
            self.frame_view(None);
        }
        if pressed(Key::F) {
            self.frame_view(self.selected);
        }
        if pressed(Key::Delete) && !self.camera_view {
            self.delete();
        }
        if pressed(Key::I) {
            if mods.shift {
                self.unkey();
            } else {
                self.key();
            }
        }
        if pressed(Key::ArrowLeft) {
            self.seek(self.current().saturating_sub(1));
        }
        if pressed(Key::ArrowRight) {
            self.seek(self.current() + 1);
        }
        if pressed(Key::Escape) {
            self.axis = None;
            self.tool = Tool::Select;
        }
        for (k, t) in [
            (Key::Q, Tool::Select),
            (Key::G, Tool::Move),
            (Key::R, Tool::Rotate),
            (Key::S, Tool::Scale),
            (Key::E, Tool::Extrude),
        ] {
            if pressed(k) {
                self.tool = t;
                self.axis = None;
            }
        }
        for (i, k) in [Key::X, Key::Y, Key::Z].into_iter().enumerate() {
            if pressed(k) {
                self.axis = if self.axis == Some(i) { None } else { Some(i) };
            }
        }
    }
    fn dialogs(&mut self, ctx: &Context) {
        if let Some(job) = &self.job {
            if job.worker.is_finished() {
                let result = self.job.take().unwrap().worker.join();
                self.notify(match result {
                    Ok(Ok(msg)) => msg,
                    Ok(Err(e)) => format!("{e:#}"),
                    Err(_) => "Erro ao exportar a animação".into(),
                });
            } else {
                Modal::new(Id::new("exporting")).show(ctx, |ui| {
                    ui.set_width(300.);
                    ui.heading("Exportando animação");
                    let amount = job.progress.load(Ordering::Relaxed);
                    ui.add(
                        ProgressBar::new(amount.min(100) as f32 / 100.)
                            .show_percentage()
                            .fill(gray(135)),
                    );
                    if ui.button("Cancelar").clicked() {
                        job.progress.store(u32::MAX, Ordering::Relaxed);
                    }
                });
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
        if let Some(a) = self.pending {
            Modal::new(Id::new("unsaved")).show(ctx, |ui| {
                ui.heading("Salvar alterações?");
                ui.label(&self.name);
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    if ui.button("Cancelar").clicked() {
                        self.pending = None;
                    }
                    if ui.button("Descartar").clicked() {
                        self.perform(a);
                    }
                    if ui.button("Salvar").clicked() && self.save(false) {
                        self.perform(a);
                    }
                });
            });
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.pending = None;
            }
        }
        Window::new("Atalhos")
            .open(&mut self.help)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                Grid::new("keys").spacing([30., 8.]).show(ui, |ui| {
                    for (key, desc) in [
                        ("Botão direito ou central", "Orbitar"),
                        ("Shift + orbitar", "Deslocar vista"),
                        ("Roda", "Zoom"),
                        ("Q  G  R  S", "Selecionar, mover, girar e escalar"),
                        ("X  Y  Z", "Fixar ou soltar eixo"),
                        ("C", "Alternar câmera e vista livre"),
                        ("B", "Mostrar ou ocultar ossos"),
                        ("Alt+C  /  Alt+V", "Copiar ou colar pose"),
                        ("Alt+Shift+V", "Colar pose espelhada"),
                        ("Alt+M", "Espelhar pose atual"),
                        ("E + arraste vertical", "Extrudar face e converter em malha"),
                        ("F  /  Home", "Enquadrar seleção ou cena"),
                        ("Ctrl + D  /  Del", "Duplicar ou excluir"),
                        ("I  /  Shift + I", "Inserir ou excluir chave"),
                        ("Espaço", "Reproduzir ou pausar"),
                        ("←  /  →", "Quadro anterior ou seguinte"),
                        ("Ctrl + Z  /  Ctrl + Y", "Desfazer ou refazer"),
                        ("Ctrl + N  O  S", "Novo, abrir e salvar"),
                    ] {
                        ui.strong(key);
                        ui.label(desc);
                        ui.end_row();
                    }
                });
                ui.add_space(8.);
                ui.label("Objetos com chaves gravam cada nova pose automaticamente.");
            });
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.show(ctx);
    }
}
impl Studio {
    fn show(&mut self, ctx: &Context) {
        self.frames += 1;
        if self.can_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.job.is_some() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        } else if ctx.input(|i| i.viewport().close_requested()) && self.scene != self.saved {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.request(Action::Quit);
        }
        let before = self.scene.clone();
        let sel = self.selected;
        self.skip_history = false;
        if self.playing {
            self.frame += self.last.elapsed().as_secs_f32() * self.scene.fps as f32;
            if self.frame >= self.scene.end as f32 {
                if self.looping {
                    self.frame %= self.scene.end as f32;
                } else {
                    self.seek(self.scene.end);
                }
            }
            self.redraw = true;
            ctx.request_repaint();
        }
        self.last = Instant::now();
        self.shortcuts(ctx);
        self.header(ctx);
        self.status(ctx);
        self.inspector(ctx);
        self.timeline(ctx);
        self.viewport(ctx);
        self.dialogs(ctx);
        if self.can_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let holding = ctx.input(|i| i.pointer.any_down()) || ctx.wants_keyboard_input();
        if self.scene != before {
            if !self.skip_history && !self.editing {
                self.undo.push((before, sel));
                if self.undo.len() > 64 {
                    self.undo.remove(0);
                }
                self.redo.clear();
            }
            self.editing = holding;
            self.redraw = true;
            ctx.request_repaint();
        }
        if !holding {
            self.editing = false;
        }
        if self.selected != sel {
            self.redraw = true;
            ctx.request_repaint();
        }
        if let Some(path) = &self.screenshot {
            if self.frames == 5 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            ctx.input(|input| {
                for evt in &input.events {
                    if let Event::Screenshot { image, .. } = evt {
                        let file = std::fs::File::create(path).unwrap();
                        let mut enc =
                            png::Encoder::new(file, image.width() as u32, image.height() as u32);
                        enc.set_color(png::ColorType::Rgba);
                        let mut writer = enc.write_header().unwrap();
                        let bytes: Vec<u8> =
                            image.pixels.iter().flat_map(|p| p.to_array()).collect();
                        writer.write_image_data(&bytes).unwrap();
                        writer.finish().unwrap();
                        self.can_close = true;
                    }
                }
            });
            ctx.request_repaint();
        }
    }
}
fn main() -> eframe::Result<()> {
    let viewport = ViewportBuilder::default()
        .with_title("Astro3D")
        .with_inner_size([1440., 920.])
        .with_min_inner_size([980., 680.]);
    eframe::run_native(
        "Astro3D",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| {
            Ok(Box::new(Studio::new(
                &cc.egui_ctx,
                std::env::args_os().skip(1),
            )))
        }),
    )
}

#[cfg(test)]
mod ui_tests;
