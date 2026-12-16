use crate::{
    mesh::Mesh,
    scene::{Camera, Object, Scene},
};
use glam::{Mat3, Vec2, Vec3};
use rayon::prelude::*;
use std::path::Path;

pub struct View {
    pub right: Vec3,
    pub up: Vec3,
    pub back: Vec3,
    eye: Vec3,
    center: Vec2,
    focal: f32,
    ortho: f32,
    grid_step: f32,
}
impl View {
    pub fn is_orthographic(&self) -> bool {
        self.ortho > 0.
    }
    pub fn new(cam: Camera, w: usize, h: usize) -> Self {
        let [right, up, back] = cam.basis();
        let zoom = if cam.ortho {
            1.
        } else {
            (Camera::default_fov().to_radians() * 0.5).tan() / (cam.fov.to_radians() * 0.5).tan()
        };
        Self {
            right,
            up,
            back,
            eye: cam.target + back * cam.distance,
            center: Vec2::new(w as f32, h as f32) * 0.5,
            focal: (h as f32 * 1.37).min(w as f32 * 1.09) * zoom,
            ortho: if cam.ortho { cam.distance } else { 0. },
            grid_step: 2_f32.powf((cam.distance / 20.).log2().round()),
        }
    }
    pub fn project(&self, world: Vec3) -> Vec3 {
        let d = world - self.eye;
        let z = -self.back.dot(d);
        let factor = self.scale(z);
        (self.center + Vec2::new(d.dot(self.right), -d.dot(self.up)) * factor).extend(z)
    }
    pub fn scale(&self, z: f32) -> f32 {
        self.focal
            / if self.ortho > 0. {
                self.ortho
            } else {
                z.max(0.01)
            }
    }
    fn background(&self, x: f32, y: f32, grid: bool, shadows: &[(Vec2, f32, f32)]) -> f32 {
        let p = (Vec2::new(x, y) - self.center) / self.focal;
        let base = 27. + (1. - p.length_squared() * 1.9).max(0.) * 22. + 8. * p.y;
        let offset = p.x * self.right - p.y * self.up;
        let origin = self.eye + offset * self.ortho;
        let ray = if self.ortho > 0. {
            -self.back
        } else {
            offset - self.back
        };
        if ray.y.abs() < 1e-5 {
            return base;
        }
        let t = -origin.y / ray.y;
        if t <= 0. {
            return base;
        }
        let hit = origin + ray * t;
        let coord = Vec2::new(hit.x, hit.z);
        let mut value = base;
        if grid {
            let px = (1. / self.scale(t)).max(0.0001);
            let size = self.grid_step;
            let dist = |a: f32, s: f32| (a / s - (a / s).round()).abs() * s;
            let width = Vec2::new(
                1. + ray.x.abs() / ray.y.abs(),
                1. + ray.z.abs() / ray.y.abs(),
            ) * px;
            let line = |s| (1. - (dist(hit.x, s) / width.x).min(dist(hit.z, s) / width.y)).max(0.);
            let axis = (1. - (hit.x.abs() / width.x).min(hit.z.abs() / width.y)).max(0.);
            let fade = (ray.y.abs() * 3.6).min(1.) * (1. - (p.y - 0.29).abs() * 1.48).max(0.);
            value += fade * (22. * line(size) + 7. * line(5. * size) + 15. * axis);
        }
        for &(center, inv, power) in shadows {
            let d = (1. - coord.distance_squared(center) * inv).max(0.);
            value *= 1. - power * d * d;
        }
        value
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Mode {
    #[default]
    Solid,
    Wire,
    Flat,
}

#[derive(Default)]
pub struct Buffer {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
    pub rgb: bool,
    pub ids: Vec<u16>,
}
impl Buffer {
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        self.write_png(file)
    }
    pub fn write_png(&self, file: impl std::io::Write) -> anyhow::Result<()> {
        let mut enc = png::Encoder::new(file, self.w as u32, self.h as u32);
        enc.set_color(if self.rgb {
            png::ColorType::Rgb
        } else {
            png::ColorType::Grayscale
        });
        let mut writer = enc.write_header()?;
        writer.write_image_data(&self.pixels)?;
        writer.finish()?;
        Ok(())
    }
    pub fn pick(&self, x: f32, y: f32) -> Option<usize> {
        let i = (y * self.h as f32) as usize * self.w + (x * self.w as f32) as usize;
        self.ids.get(i).and_then(|&id| (id as usize).checked_sub(1))
    }
}

#[derive(Default)]
pub struct Renderer {
    cache: Vec<(Object, Mesh)>,
}
fn same_model(a: &Object, b: &Object) -> bool {
    a.shape == b.shape
        && a.mesh == b.mesh
        && a.segments == b.segments
        && a.thickness == b.thickness
        && a.twist == b.twist
        && a.taper == b.taper
}
#[derive(Clone, Copy)]
struct Sample {
    z: f32,
    normal: Vec3,
    id: u16,
    wire_edge: bool,
    albedo: [u8; 3],
}

const BACKGROUND: Sample = Sample {
    z: f32::INFINITY,
    normal: Vec3::ZERO,
    id: 0,
    wire_edge: false,
    albedo: [255; 3],
};

// Keep empty spans implicit. With 2x supersampling a full HD frame has
// more than eight million samples, many of which are just background.
const BLOCK_SIZE: usize = 128;
struct Samples {
    blocks: Vec<Option<Box<[Sample; BLOCK_SIZE]>>>,
}

impl Samples {
    fn new(len: usize) -> Self {
        Self {
            blocks: vec![None; len.div_ceil(BLOCK_SIZE)],
        }
    }

    fn get(&self, index: usize) -> Sample {
        match &self.blocks[index / BLOCK_SIZE] {
            Some(block) => block[index % BLOCK_SIZE],
            None => BACKGROUND,
        }
    }

    fn get_mut(&mut self, index: usize) -> &mut Sample {
        let block = self.blocks[index / BLOCK_SIZE]
            .get_or_insert_with(|| Box::new([BACKGROUND; BLOCK_SIZE]));
        &mut block[index % BLOCK_SIZE]
    }
}

fn shade(n: Vec3, tone: f32, metal: f32) -> f32 {
    // Diffuse dome and studio light cards in camera space.
    let light = Vec3::new(-0.53, 0.76, 0.38);
    let lambert = n.dot(light).max(0.);
    let diffuse = 0.32 + 0.21 * n.y + 0.57 * lambert.sqrt() + 0.12 * n.x.max(0.);
    let refl = 2. * n.z * n - Vec3::Z;
    let band = |a: f32, center: f32, width: f32| {
        let d = ((a - center) / width).abs();
        (1. - d * d).max(0.).powi(2)
    };
    let card = band(refl.x + 0.36 * refl.y, -0.60, 0.46) * (refl.y + 0.42).clamp(0., 1.);
    let strip = band(refl.x - 0.24 * refl.y, 0.83, 0.19);
    let ceiling = band(refl.y, 0.86, 0.52);
    let floor = band(refl.y, -0.81, 0.19);
    let env = 0.22 + 0.27 * refl.y + 0.84 * card + 0.59 * strip + 0.62 * ceiling + 0.32 * floor;
    let rim = (1. - n.z.abs()).powi(3);
    let spec = n.dot(Vec3::new(-0.317, 0.457, 0.831)).max(0.).powi(36);
    let c = tone * (diffuse * (1. - metal * 0.72) + env * (metal * 0.72))
        + (0.18 + metal * 0.29) * spec
        + (0.25 + metal * 0.34) * rim
        + metal * 0.07;
    255. * c
}
pub struct Options {
    pub width: usize,
    pub height: usize,
    pub grid: bool,
    pub mode: Mode,
    pub selected: Option<usize>,
    pub aa: bool,
}
impl Options {
    pub fn output(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            grid: false,
            mode: Mode::Solid,
            selected: None,
            aa: true,
        }
    }
}
impl Renderer {
    pub fn stats(&self) -> (usize, usize) {
        self.cache
            .iter()
            .filter(|(o, _)| !o.hidden)
            .fold((0, 0), |(v, f), (_, m)| {
                (v + m.vertices.len(), f + m.faces.len())
            })
    }
    pub fn render(&mut self, scene: &Scene, frame: f32, options: Options) -> Buffer {
        self.render_view(scene, frame, scene.camera_at(frame), options)
    }
    pub fn render_view(
        &mut self,
        scene: &Scene,
        frame: f32,
        camera: Camera,
        options: Options,
    ) -> Buffer {
        let Options {
            width,
            height,
            mode,
            grid,
            selected,
            aa,
        } = options;
        let factor = if aa { 2 } else { 1 };
        let (w, h) = (width * factor, height * factor);
        let view = View::new(camera, w, h);
        let mut samples = Samples::new(w * h);
        let mut shadows = vec![];
        let worlds = scene.worlds(frame);
        self.cache.truncate(scene.objects.len());
        for (index, obj) in scene.objects.iter().enumerate() {
            if self.cache.len() <= index {
                self.cache.push((obj.clone(), Mesh::generate(obj)));
            }
            let (prev, m) = &mut self.cache[index];
            if !same_model(prev, obj) {
                *m = Mesh::generate(obj);
                *prev = obj.clone();
            }
            prev.hidden = obj.hidden;
            if obj.hidden || m.faces.is_empty() {
                continue;
            }
            let uv = obj.texture_uvs(m);
            let morphed = obj.morphed(m, frame);
            let m = morphed.as_ref().unwrap_or(m);
            let deformed;
            let (m, transform) = if let Some(skin) = &obj.skin {
                deformed = skin.deform(m, &worlds);
                (&deformed, glam::Mat4::IDENTITY)
            } else {
                (m, worlds[index])
            };
            let normal = Mat3::from_cols(view.right, view.up, view.back).transpose()
                * Mat3::from_mat4(transform).inverse().transpose();
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = -lo;
            let pts: Vec<_> = m
                .vertices
                .iter()
                .zip(&m.normals)
                .map(|(&pos, &n)| {
                    let p = transform.transform_point3(pos);
                    lo = lo.min(p);
                    hi = hi.max(p);
                    (view.project(p), (normal * n).normalize_or_zero())
                })
                .collect();
            let r = (hi.x - lo.x).max(hi.z - lo.z) * 0.52;
            if r > 0. && lo.y >= -0.2 && shadows.len() < 16 {
                let center = Vec2::new(lo.x + hi.x, lo.z + hi.z) * 0.5;
                shadows.push((
                    center,
                    1. / (r * 1.55 + lo.y.abs() * 0.45).powi(2),
                    0.75 / (1. + lo.y.abs() / r),
                ));
            }
            let id = (index + 1) as u16;
            let mut material_idx = 0;
            for (face_index, face) in m.faces.iter().enumerate() {
                if obj
                    .materials
                    .get(material_idx + 1)
                    .is_some_and(|m| m.first_face == face_index)
                {
                    material_idx += 1;
                }
                let material = obj.materials.get(material_idx);
                let tint = material.map_or([255; 3], |m| m.tint);
                let map = material
                    .and_then(|m| m.texture.as_ref())
                    .zip(uv.as_ref())
                    .map(|(tex, uv)| (tex, face.map(|i| uv[i as usize])));
                let [(a, na), (b, nb), (c, nc)] = face.map(|i| pts[i as usize]);
                if a.z.min(b.z).min(c.z) <= 0.01 {
                    continue;
                }
                let min = a.min(b).min(c).floor().max(Vec3::ZERO);
                let max = a.max(b).max(c).ceil();
                let ab = (b - a).truncate();
                let ac = (c - a).truncate();
                let area = ab.perp_dot(ac);
                if area.abs() < 1e-6 {
                    continue;
                }
                let du = Vec2::new(ac.y, -ac.x) / area;
                let dv = Vec2::new(-ab.y, ab.x) / area;
                let distances = if mode == Mode::Wire {
                    Vec3::new(
                        du.length_recip(),
                        dv.length_recip(),
                        (du + dv).length_recip(),
                    )
                } else {
                    Vec3::ZERO
                };
                let zn = if view.ortho > 0. {
                    Vec3::new(a.z, b.z, c.z)
                } else {
                    Vec3::new(1. / a.z, 1. / b.z, 1. / c.z)
                };
                for y in min.y as usize..(max.y as usize).min(h) {
                    for x in min.x as usize..(max.x as usize).min(w) {
                        let delta = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                        let (u, v) = (du.dot(delta), dv.dot(delta));
                        let s = 1. - u - v;
                        if u.min(v).min(s) < -1e-5 {
                            continue;
                        }
                        let mut k = Vec3::new(s, u, v);
                        let mut z = k.dot(zn);
                        if view.ortho == 0. {
                            z = z.recip();
                            k = k * zn * z;
                        }
                        let pixel = samples.get_mut(y * w + x);
                        if z >= pixel.z {
                            continue;
                        }
                        let n = if mode == Mode::Flat {
                            na + nb + nc
                        } else {
                            na * k.x + nb * k.y + nc * k.z
                        };
                        *pixel = Sample {
                            z,
                            normal: n,
                            albedo: if let Some((tex, [a, b, c])) = map {
                                let color = tex.sample(a * k.x + b * k.y + c * k.z)
                                    * Vec3::from_array(tint.map(f32::from));
                                color.round().to_array().map(|v| v as u8)
                            } else {
                                tint
                            },
                            id,
                            wire_edge: mode == Mode::Wire
                                && (Vec3::new(u, v, s) * distances).min_element()
                                    < 0.49 * factor as f32,
                        };
                    }
                }
            }
        }
        let rgb = scene.objects.iter().any(|o| {
            !o.hidden
                && o.materials
                    .iter()
                    .any(|m| m.texture.is_some() || m.tint != [255; 3])
        });
        let channels = if rgb { 3 } else { 1 };
        let mut pixels = vec![0; width * height * channels];
        let mut ids = vec![0; width * height];
        let outline = selected.map(|i| (i + 1) as u16);
        let neighbor = |x: isize, y: isize| {
            samples.get(
                (y.clamp(0, h as isize - 1) as usize) * w + x.clamp(0, w as isize - 1) as usize,
            )
        };
        let color = |x: usize, y: usize| {
            let s = samples.get(y * w + x);
            let (i, j) = (x as isize, y as isize);
            let step = factor as isize;
            if let Some(id) = outline
                && s.id != id
                && [(step, 0), (-step, 0), (0, step), (0, -step)]
                    .iter()
                    .any(|&(dx, dy)| {
                        let p = neighbor(i + dx, j + dy);
                        p.id == id && p.z <= s.z + 0.03
                    })
            {
                return Vec3::splat(226.);
            }
            if s.id == 0 {
                return Vec3::splat(view.background(x as f32, y as f32, grid, &shadows));
            }
            if mode == Mode::Wire {
                return Vec3::splat(if s.wire_edge { 192. } else { 44. });
            }
            let obj = &scene.objects[s.id as usize - 1];
            let mut n = s.normal.normalize_or_zero();
            if n.z < 0. {
                n = -n;
            }
            if scene.style.outlines {
                let radius = scene.style.width as isize * step;
                for distance in 1..=radius {
                    for (dx, dy) in [(distance, 0), (-distance, 0), (0, distance), (0, -distance)] {
                        let other = neighbor(i + dx, j + dy);
                        if other.id == 0
                            || (other.id != s.id && other.z >= s.z)
                            || (other.z - s.z) * view.scale(s.z) > 5. * distance as f32
                            || (other.id == s.id
                                && n.dot(other.normal.normalize_or_zero()).abs() < 0.55)
                        {
                            return Vec3::splat(9.);
                        }
                    }
                }
            }
            let tint = Vec3::from_array(s.albedo.map(f32::from)) / 255.;
            if scene.style.cel {
                let light = n.dot(Vec3::new(-0.53, 0.76, 0.38)).clamp(-1., 1.);
                let bands = scene.style.bands as f32;
                let level = ((light * 0.68 + 0.49) * bands)
                    .floor()
                    .clamp(0., bands - 1.)
                    / (bands - 1.);
                return tint * (255. * obj.tone * (0.40 + level * 0.60));
            }
            let mut lum = shade(n, obj.tone, obj.metal);
            let mut occ = 0.;
            for (dx, dy) in [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (2, 2),
                (-2, -2),
                (2, -2),
                (-2, 2),
            ] {
                let d = (h / 96).max(1) as isize;
                let p = neighbor(i + d * dx, j + d * dy);
                let bias = (s.z - p.z) * view.scale(s.z) / d as f32;
                if bias > 1. && bias < 65. {
                    occ += (bias - 1.).min(1.) * (1. - bias / 65.);
                }
            }
            lum *= 1. - 0.065 * occ;
            tint * lum.clamp(4., 255.)
        };
        pixels
            .par_chunks_mut(width * channels)
            .zip(ids.par_chunks_mut(width))
            .enumerate()
            .for_each(|(y, (row, ids))| {
                for (x, v) in row.chunks_exact_mut(channels).enumerate() {
                    let (x0, y0) = (x * factor, y * factor);
                    ids[x] = samples.get(y0 * w + x0).id;
                    let mut val = color(x0, y0);
                    if aa {
                        val = (val + color(x0 + 1, y0) + color(x0, y0 + 1) + color(x0 + 1, y0 + 1))
                            * 0.25;
                    }
                    let [r, g, b] = val.round().to_array().map(|x| x as u8);
                    if rgb {
                        v.copy_from_slice(&[r, g, b])
                    } else {
                        v[0] = r
                    }
                }
            });
        Buffer {
            w: width,
            h: height,
            pixels,
            rgb,
            ids,
        }
    }
}
