use crate::scene::Object;
use anyhow::{Context, Result, ensure};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    f32::consts::{PI, TAU},
    path::Path,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Cube,
    Sphere,
    Cylinder,
    Cone,
    Torus,
    Knot,
    Plane,
    Mesh,
    Group,
}
impl Shape {
    pub const BUILTINS: [Self; 7] = [
        Self::Cube,
        Self::Sphere,
        Self::Cylinder,
        Self::Cone,
        Self::Torus,
        Self::Knot,
        Self::Plane,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Cube => "Cubo",
            Self::Sphere => "Esfera",
            Self::Cylinder => "Cilindro",
            Self::Cone => "Cone",
            Self::Torus => "Toro",
            Self::Knot => "Nó",
            Self::Plane => "Plano",
            Self::Mesh => "Malha",
            Self::Group => "Grupo",
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub faces: Vec<[u32; 3]>,
}
impl Mesh {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.faces.is_empty()
                && self.normals.len() == self.vertices.len()
                && self
                    .vertices
                    .iter()
                    .chain(&self.normals)
                    .all(|v| v.is_finite() && v.abs().max_element() < 1e8)
                && self
                    .faces
                    .iter()
                    .flatten()
                    .all(|&i| (i as usize) < self.vertices.len()),
            "Malha inválida"
        );
        Ok(())
    }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.vertices.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), &p| (lo.min(p), hi.max(p)),
        )
    }
    pub(crate) fn normals(&mut self) {
        self.normals = vec![Vec3::ZERO; self.vertices.len()];
        for &f in &self.faces {
            let [a, b, c] = f.map(|i| self.vertices[i as usize]);
            let n = (b - a).cross(c - a);
            for i in f {
                self.normals[i as usize] += n;
            }
        }
        for n in &mut self.normals {
            *n = n.try_normalize().unwrap_or(Vec3::Y);
        }
    }
    fn grid(
        &mut self,
        u: u32,
        v: u32,
        wrap_u: bool,
        wrap_v: bool,
        func: impl Fn(f32, f32) -> Vec3,
    ) {
        let start = self.vertices.len() as u32;
        let w = u + u32::from(!wrap_u);
        let h = v + u32::from(!wrap_v);
        for y in 0..h {
            for x in 0..w {
                self.vertices
                    .push(func(x as f32 / u as f32, y as f32 / v as f32));
                if x < u && y < v {
                    let index = |a, b| start + (b % h) * w + (a % w);
                    let (a, b, c, d) = (
                        index(x, y),
                        index(x + 1, y),
                        index(x + 1, y + 1),
                        index(x, y + 1),
                    );
                    self.faces.extend([[a, b, c], [a, c, d]]);
                }
            }
        }
    }
    fn revolve(&mut self, n: u32, profile: &[(f32, f32)]) {
        self.grid(n, profile.len() as u32 - 1, true, false, |u, v| {
            let (r, y) = profile[(v * (profile.len() - 1) as f32).round() as usize];
            Vec3::new(r * (u * TAU).cos(), y, -r * (u * TAU).sin())
        });
    }
    pub fn generate(o: &Object) -> Self {
        let mut m = Self::default();
        let n = o.segments;
        let r = o.thickness;
        match o.shape {
            Shape::Group => return m,
            Shape::Mesh => m = o.mesh.as_deref().unwrap().clone(),
            Shape::Cube | Shape::Plane => {
                let steps = if o.twist == 0. { 1 } else { n };
                for (a, b) in [
                    (Vec3::X, Vec3::NEG_Z),
                    (Vec3::X, Vec3::Z),
                    (Vec3::X, Vec3::Y),
                    (Vec3::NEG_X, Vec3::Y),
                    (Vec3::Z, Vec3::Y),
                    (Vec3::NEG_Z, Vec3::Y),
                ] {
                    let center = if o.shape == Shape::Plane {
                        Vec3::ZERO
                    } else {
                        a.cross(b)
                    };
                    m.grid(
                        1,
                        if b == Vec3::Y { steps } else { 1 },
                        false,
                        false,
                        |u, v| center + a * (u * 2. - 1.) + b * (v * 2. - 1.),
                    );
                    if o.shape == Shape::Plane {
                        break;
                    }
                }
            }
            Shape::Sphere => {
                let rings = n.div_ceil(2);
                let profile: Vec<_> = (0..=rings)
                    .map(|i| {
                        let t = PI * (i as f32 / rings as f32 - 0.5);
                        (t.cos().max(0.), t.sin())
                    })
                    .collect();
                m.revolve(n, &profile);
                m.normals = m.vertices.clone();
            }
            Shape::Cylinder | Shape::Cone => {
                let upper = if o.shape == Shape::Cone { 0. } else { 1. };
                m.revolve(n, &[(0., -1.), (1., -1.)]);
                let steps = if o.twist == 0. { 1 } else { n };
                let wall: Vec<_> = (0..=steps)
                    .map(|i| {
                        let t = i as f32 / steps as f32;
                        (1. - (1. - upper) * t, 2. * t - 1.)
                    })
                    .collect();
                m.revolve(n, &wall);
                if upper > 0. {
                    m.revolve(n, &[(1., 1.), (0., 1.)]);
                }
            }
            Shape::Torus => m.grid(n, n / 2 + 2, true, true, |u, v| {
                let d = 1. + r * (v * TAU).cos();
                Vec3::new(
                    d * (u * TAU).cos(),
                    r * (v * TAU).sin(),
                    -d * (u * TAU).sin(),
                )
            }),
            Shape::Knot => {
                let center = |t: f32| {
                    let a = 1.02 + 0.46 * (t * 3.).cos();
                    Vec3::new(
                        a * (2. * t).cos(),
                        a * (2. * t).sin(),
                        0.61 * (3. * t).sin(),
                    )
                };
                m.grid((n * 2).max(48), n * 6, true, true, |u, v| {
                    let t = v * TAU;
                    let tangent = (center(t + 0.001) - center(t - 0.001)).normalize();
                    let a = tangent.cross(Vec3::Z).normalize();
                    let b = tangent.cross(a);
                    let (s, c) = (u * TAU).sin_cos();
                    let groove = ((u * TAU * 12. + t * 6.).cos() * 0.5 + 0.5).powi(3);
                    center(t) + (a * c + b * s) * r * (1. - 0.055 * groove)
                });
            }
        }
        if o.twist != 0. || o.taper != 0. {
            let (lo, hi) = m.bounds();
            for p in &mut m.vertices {
                let y = (p.y - lo.y) / (hi.y - lo.y).max(1e-5) - 0.5;
                let k = 1. + y * 2. * o.taper;
                *p = Quat::from_rotation_y(o.twist.to_radians() * y) * (*p * Vec3::new(k, 1., k));
            }
            m.normals.clear();
        }
        if o.shape != Shape::Mesh {
            let verts = &m.vertices;
            m.faces.retain(|&[a, b, c]| {
                let p = verts[a as usize];
                (verts[b as usize] - p)
                    .cross(verts[c as usize] - p)
                    .length_squared()
                    > 1e-18
            });
        }
        if m.normals.is_empty() {
            m.normals();
        }
        m
    }
}

pub fn load_obj(path: &Path) -> Result<Vec<Object>> {
    let mut reader = std::io::BufReader::new(std::fs::File::open(path)?);
    let (models, _) = tobj::load_obj_buf(
        &mut reader,
        &tobj::LoadOptions {
            triangulate: true,
            single_index: true,
            ignore_lines: true,
            ignore_points: true,
        },
        |_| Ok(Default::default()),
    )
    .context("Erro ao ler OBJ")?;
    let mut objects = Vec::new();
    for model in models {
        let src = model.mesh;
        if src.indices.is_empty() {
            continue;
        }
        let mut m = Mesh {
            vertices: src
                .positions
                .as_chunks::<3>()
                .0
                .iter()
                .copied()
                .map(Vec3::from_array)
                .collect(),
            normals: src
                .normals
                .as_chunks::<3>()
                .0
                .iter()
                .copied()
                .map(Vec3::from_array)
                .collect(),
            faces: src.indices.as_chunks::<3>().0.to_vec(),
        };
        let mut uv: Vec<_> = src
            .texcoords
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| glam::Vec2::new(p[0], 1. - p[1]))
            .collect();
        ensure!(
            uv.is_empty() || uv.len() == m.vertices.len(),
            "UVs incompletos"
        );
        if m.normals.is_empty() {
            let mut flat_uv = Vec::new();
            // OBJ without normals defaults to flat faces. Preserve the hard edges of CAD imports.
            let mut flat = Mesh::default();
            for face in &m.faces {
                let [a, b, c] = face.map(|i| m.vertices[i as usize]);
                let Some(n) = (b - a).cross(c - a).try_normalize() else {
                    continue;
                };
                let i = flat.vertices.len() as u32;
                if !uv.is_empty() {
                    flat_uv.extend(face.map(|i| uv[i as usize]));
                }
                flat.vertices.extend([a, b, c]);
                flat.normals.extend([n; 3]);
                flat.faces.push([i, i + 1, i + 2]);
            }
            uv = flat_uv;
            m = flat;
        }
        m.validate()?;
        let (lo, hi) = m.bounds();
        let center = (lo + hi) * 0.5;
        for p in &mut m.vertices {
            *p -= center;
        }
        let mut o = Object::new(Shape::Mesh);
        if !uv.is_empty() {
            o.uv = Some(Arc::new(uv));
        }
        o.mesh = Some(Arc::new(m));
        o.pose.position = center;
        if !model.name.trim().is_empty() {
            o.name = model.name;
        }
        objects.push(o);
    }
    ensure!(!objects.is_empty(), "OBJ sem faces");
    Ok(objects)
}
