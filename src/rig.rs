use crate::{Scene, mesh::Mesh};
use anyhow::{Result, ensure};
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Joint indices in each vertex address the local palette, not the scene directly.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Skin {
    pub joints: Vec<usize>,
    pub inverse_bind: Vec<Mat4>,
    pub indices: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}
impl Skin {
    pub fn deform(&self, mesh: &Mesh, worlds: &[Mat4]) -> Mesh {
        let palette: Vec<_> = self
            .joints
            .iter()
            .zip(&self.inverse_bind)
            .map(|(&j, &bind)| {
                let m = worlds[j] * bind;
                (m, m.inverse().transpose())
            })
            .collect();
        let mut out = mesh.clone();
        for i in 0..mesh.vertices.len() {
            let (mut v, mut n) = (Vec3::ZERO, Vec3::ZERO);
            for (&j, &w) in self.indices[i].iter().zip(&self.weights[i]) {
                if w == 0. {
                    continue;
                }
                let (t, r) = palette[j as usize];
                v += w * t.transform_point3(mesh.vertices[i]);
                n += w * r.transform_vector3(mesh.normals[i]);
            }
            out.vertices[i] = v;
            out.normals[i] = n.normalize_or_zero();
        }
        out
    }
}
impl Scene {
    pub(crate) fn validate_rig(&self) -> Result<()> {
        let mut keys = 0;
        for o in &self.objects {
            let mut parent = o.parent;
            let mut depth = 0;
            while let Some(i) = parent {
                ensure!(
                    i < self.objects.len() && depth < 256,
                    "Hierarquia cíclica, inválida ou muito profunda"
                );
                parent = self.objects[i].parent;
                depth += 1;
            }
            keys += o.keys.len() + o.morph_keys.len();
            ensure!(keys <= 2_000_000, "Limite de 2 milhões de poses");
            if let Some(s) = &o.skin {
                let n = s.joints.len();
                ensure!(
                    n > 0
                        && n == s.inverse_bind.len()
                        && s.joints
                            .iter()
                            .all(|&i| self.objects.get(i).is_some_and(|j| j.joint))
                        && s.inverse_bind
                            .iter()
                            .all(|m| m.is_finite() && m.inverse().is_finite()),
                    "Esqueleto inválido em {}",
                    o.name
                );
                ensure!(
                    o.mesh
                        .as_ref()
                        .is_some_and(|m| m.vertices.len() == s.indices.len())
                        && s.indices.len() == s.weights.len()
                        && s.indices.iter().flatten().all(|&i| (i as usize) < n)
                        && s.weights.iter().all(|w| w.iter().all(|&v| v >= 0.)
                            && (w.iter().sum::<f32>() - 1.).abs() < 0.001),
                    "Pesos inválidos em {}",
                    o.name
                );
                ensure!(
                    o.twist == 0. && o.taper == 0.,
                    "Modificadores incompatíveis com skin"
                );
            }
        }
        Ok(())
    }

    pub fn worlds(&self, frame: f32) -> Vec<Mat4> {
        let mut result = vec![Mat4::IDENTITY; self.objects.len()];
        let mut done = vec![false; result.len()];
        let mut chain = Vec::new();
        for i in 0..result.len() {
            let mut cursor = Some(i);
            while let Some(j) = cursor {
                if done[j] {
                    break;
                }
                done[j] = true;
                chain.push(j);
                cursor = self.objects[j].parent;
            }
            while let Some(j) = chain.pop() {
                let o = &self.objects[j];
                let parent = o.parent.map_or(Mat4::IDENTITY, |k| result[k]);
                result[j] = parent * o.at(frame).matrix();
            }
        }
        result
    }

    pub fn geometry(&self, i: usize, worlds: &[Mat4]) -> (Mesh, Mat4) {
        self.geometry_at(i, worlds, 0.)
    }
    pub fn geometry_at(&self, i: usize, worlds: &[Mat4], frame: f32) -> (Mesh, Mat4) {
        let o = &self.objects[i];
        let base = Mesh::generate(o);
        let m = o.morphed(&base, frame).unwrap_or(base);
        if let Some(s) = &o.skin {
            (s.deform(&m, worlds), Mat4::IDENTITY)
        } else {
            (m, worlds[i])
        }
    }

    fn remap(&mut self, f: impl Fn(usize) -> usize) {
        for o in &mut self.objects {
            o.parent = o.parent.map(&f);
            if let Some(s) = &mut o.skin {
                for j in &mut Arc::make_mut(s).joints {
                    *j = f(*j);
                }
            }
        }
    }
    pub fn remove_object(&mut self, i: usize) -> Result<()> {
        ensure!(
            i < self.objects.len()
                && !self.objects.iter().any(|o| o.parent == Some(i)
                    || o.skin.as_ref().is_some_and(|s| s.joints.contains(&i))),
            "O osso ou grupo ainda está em uso"
        );
        self.objects.remove(i);
        self.remap(|j| if j > i { j - 1 } else { j });
        Ok(())
    }
    pub fn merge(&mut self, mut other: Scene) -> Result<usize> {
        other.validate()?;
        let offset = self.objects.len();
        let mut next = self.clone();
        if offset == 0 {
            next.style = other.style;
            next.camera_keys = std::mem::take(&mut other.camera_keys);
            next.camera_curve = other.camera_curve;
            next.fps = other.fps;
            next.end = other.end;
        }
        if next.fps != other.fps {
            let convert = |f: u32| (f * next.fps + other.fps / 2) / other.fps;
            other.end = convert(other.end).max(1);
            for o in &mut other.objects {
                o.morph_keys = std::mem::take(&mut o.morph_keys)
                    .into_iter()
                    .map(|(f, v)| (convert(f), v))
                    .collect();
                o.keys = std::mem::take(&mut o.keys)
                    .into_iter()
                    .map(|(f, p)| (convert(f), p))
                    .collect();
            }
        }
        next.end = next.end.max(other.end);
        other.remap(|j| j + offset);
        next.objects.extend(other.objects);
        next.validate()?;
        *self = next;
        Ok(offset)
    }
}
