use crate::{Object, mesh::Mesh, scene::Curve};
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{io::Cursor, sync::Arc};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub cel: bool,
    pub bands: u8,
    pub outlines: bool,
    pub width: u8,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            cel: false,
            bands: 3,
            outlines: false,
            width: 2,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Texture {
    pub bytes: Vec<u8>,
    rgb: image::RgbImage,
}
impl Texture {
    pub fn decode(bytes: Vec<u8>) -> Result<Self> {
        ensure!(bytes.len() <= 64 * 1024 * 1024, "Textura maior que 64 MiB");
        let mut reader = image::ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
        ensure!(
            matches!(
                reader.format(),
                Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
            ),
            "Escolha PNG ou JPEG"
        );
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        let rgb = reader.decode()?.into_rgb8();
        Ok(Self { bytes, rgb })
    }
    pub fn size(&self) -> (u32, u32) {
        self.rgb.dimensions()
    }
    pub fn sample(&self, uv: Vec2) -> Vec3 {
        let (w, h) = self.size();
        let at = |x: f32, n: u32| ((x.rem_euclid(1.) * n as f32) as u32).min(n - 1);
        Vec3::from_array(
            self.rgb
                .get_pixel(at(uv.x, w), at(uv.y, h))
                .0
                .map(|x| x as f32 / 255.),
        )
    }
}
impl Serialize for Texture {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(&self.bytes))
    }
}
impl<'de> Deserialize<'de> for Texture {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = STANDARD
            .decode(String::deserialize(deserializer)?)
            .map_err(serde::de::Error::custom)?;
        Self::decode(bytes).map_err(serde::de::Error::custom)
    }
}

// A material covers triangles up to the start of the next primitive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Material {
    pub first_face: usize,
    pub tint: [u8; 3],
    pub texture: Option<Arc<Texture>>,
}
impl Default for Material {
    fn default() -> Self {
        Self {
            first_face: 0,
            tint: [255; 3],
            texture: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Morph {
    pub name: String,
    pub positions: Arc<Vec<Vec3>>,
    pub normals: Option<Arc<Vec<Vec3>>>,
    pub weight: f32,
}

impl Object {
    pub fn last_key(&self) -> Option<&u32> {
        self.keys
            .keys()
            .next_back()
            .max(self.morph_keys.keys().next_back())
    }
    pub fn weights_at(&self, frame: f32) -> Vec<f32> {
        let f = frame.floor() as u32;
        let Some((&a, one)) = self.morph_keys.range(..=f).next_back() else {
            return self
                .morph_keys
                .values()
                .next()
                .cloned()
                .unwrap_or_else(|| self.morphs.iter().map(|m| m.weight).collect());
        };
        let Some((&b, two)) = self
            .morph_keys
            .range((std::ops::Bound::Excluded(f), std::ops::Bound::Unbounded))
            .next()
        else {
            return one.clone();
        };
        let t = (frame - a as f32) / (b - a) as f32;
        let t = match self.curve {
            Curve::Step => 0.,
            Curve::Linear => t,
            Curve::Smooth => t * t * (3. - 2. * t),
        };
        one.iter().zip(two).map(|(x, y)| x + (y - x) * t).collect()
    }
    pub fn key_weights(&mut self, f: u32, weights: Vec<f32>) {
        if f > 0 && self.morph_keys.is_empty() {
            self.morph_keys.insert(0, self.weights_at(0.));
        }
        self.morph_keys.insert(f, weights);
    }
    pub fn add_morph(&mut self, name: String, target: &Mesh) -> Result<()> {
        ensure!(self.mesh.is_some(), "Selecione uma malha");
        let base = Mesh::generate(self);
        ensure!(
            !base.faces.is_empty()
                && base.faces == target.faces
                && base.vertices.len() == target.vertices.len(),
            "O alvo precisa ter a mesma topologia e ordem de vértices"
        );
        let delta =
            |a: &[Vec3], b: &[Vec3]| Arc::new(a.iter().zip(b).map(|(x, y)| *x - *y).collect());
        self.morphs.push(Morph {
            name,
            weight: 0.,
            positions: delta(&target.vertices, &base.vertices),
            normals: Some(delta(&target.normals, &base.normals)),
        });
        for keys in self.morph_keys.values_mut() {
            keys.push(0.);
        }
        Ok(())
    }
    pub fn morphed(&self, base: &Mesh, frame: f32) -> Option<Mesh> {
        if self.morphs.is_empty() {
            return None;
        }
        let mut result = None;
        let mut rebuild = false;
        for (target, weight) in self.morphs.iter().zip(self.weights_at(frame)) {
            if weight == 0. {
                continue;
            }
            let mesh = result.get_or_insert_with(|| base.clone());
            for (p, d) in mesh.vertices.iter_mut().zip(target.positions.iter()) {
                *p += *d * weight;
            }
            if let Some(normals) = &target.normals {
                for (n, d) in mesh.normals.iter_mut().zip(normals.iter()) {
                    *n += *d * weight;
                }
            } else {
                rebuild = true
            }
        }
        if let Some(m) = &mut result {
            if rebuild {
                m.normals()
            } else {
                for n in &mut m.normals {
                    *n = n.normalize_or_zero()
                }
            }
        }
        result
    }
    pub(crate) fn validate_appearance(&self, end: u32) -> Result<()> {
        if !self.materials.is_empty() {
            ensure!(
                self.materials[0].first_face == 0
                    && self
                        .materials
                        .windows(2)
                        .all(|w| w[0].first_face < w[1].first_face)
                    && (self.materials.len() == 1
                        || self.mesh.as_ref().is_some_and(|m| self
                            .materials
                            .last()
                            .unwrap()
                            .first_face
                            < m.faces.len())),
                "Material inválido"
            );
        }
        let n = self.mesh.as_ref().map_or(0, |m| m.vertices.len());
        if let Some(uv) = &self.uv {
            ensure!(
                uv.len() == n && uv.iter().all(|v| v.is_finite()),
                "UVs inválidos"
            )
        }
        let valid = |d: &Vec<Vec3>| d.len() == n && d.iter().all(|v| v.is_finite());
        for t in &self.morphs {
            ensure!(
                n > 0
                    && valid(&t.positions)
                    && t.normals.as_deref().is_none_or(valid)
                    && t.weight.is_finite(),
                "Morph target inválido"
            );
        }
        ensure!(
            self.morph_keys.iter().all(|(f, v)| *f <= end
                && !v.is_empty()
                && v.len() == self.morphs.len()
                && v.iter().all(|x| x.is_finite())),
            "Chave de expressão inválida"
        );
        Ok(())
    }
    pub fn texture_uvs(&self, mesh: &Mesh) -> Option<Arc<Vec<Vec2>>> {
        if let Some(uv) = &self.uv {
            return Some(uv.clone());
        }
        if !self.materials.iter().any(|m| m.texture.is_some()) {
            return None;
        }
        let (lo, hi) = mesh.bounds();
        let size = (hi - lo).max(Vec3::splat(1e-6));
        Some(Arc::new(
            mesh.vertices
                .iter()
                .zip(&mesh.normals)
                .map(|(&v, n)| {
                    let p = (v - lo) / size;
                    let a = n.abs();
                    if a.y > a.x.max(a.z) {
                        Vec2::new(p.x, p.z)
                    } else if a.x > a.z {
                        Vec2::new(p.z, 1. - p.y)
                    } else {
                        Vec2::new(p.x, 1. - p.y)
                    }
                })
                .collect(),
        ))
    }
}
