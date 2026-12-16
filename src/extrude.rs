use crate::{
    mesh::{Mesh, Shape},
    render::View,
    scene::Object,
};
use glam::{Vec2, Vec3};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// Local face indices into a mesh captured at the start of a drag.
pub struct Extrusion {
    source: Mesh,
    normal: Vec3,
    region: Vec<usize>,
    boundary: Vec<[u32; 2]>,
}

pub fn pick_face(mesh: &Mesh, view: &View, pose: glam::Mat4, point: Vec2) -> Option<usize> {
    let points: Vec<_> = mesh
        .vertices
        .iter()
        .map(|&p| view.project(pose.transform_point3(p)))
        .collect();
    let mut nearest = f32::INFINITY;
    let mut index = None;
    for (i, face) in mesh.faces.iter().enumerate() {
        let [a, b, c] = face.map(|j| points[j as usize]);
        if a.z.min(b.z).min(c.z) <= 0.01 {
            continue;
        }
        let (e1, e2, q) = ((b - a).truncate(), (c - a).truncate(), point - a.truncate());
        let det = e1.perp_dot(e2);
        if det.abs() < 1e-6 {
            continue;
        }
        let u = q.perp_dot(e2) / det;
        let v = e1.perp_dot(q) / det;
        let w = 1. - u - v;
        if u.min(v).min(w) < -1e-5 {
            continue;
        }
        let z = if view.is_orthographic() {
            w * a.z + u * b.z + v * c.z
        } else {
            (w / a.z + u / b.z + v / c.z).recip()
        };
        if z < nearest {
            index = Some(i);
            nearest = z;
        }
    }
    index
}

impl Extrusion {
    pub fn begin(source: Mesh, face: usize) -> Option<Self> {
        let face_normal = |i: usize| {
            let [a, b, c] = source.faces[i].map(|j| source.vertices[j as usize]);
            (b - a).cross(c - a).normalize_or_zero()
        };
        let normal = face_normal(face);
        if normal == Vec3::ZERO {
            return None;
        }
        // OBJ seams and sharp normals can give coincident corners different indices.
        // Weld positions for adjacency only, keeping the original shading data.
        let mut weld = HashMap::new();
        let ids: Vec<u32> = source
            .vertices
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let key = v.to_array().map(|x| if x == 0. { 0 } else { x.to_bits() });
                *weld.entry(key).or_insert(i as u32)
            })
            .collect();
        let edges = |i: usize| {
            let [a, b, c] = source.faces[i];
            [[a, b], [b, c], [c, a]]
        };
        let key = |[a, b]: [u32; 2]| {
            let (a, b) = (ids[a as usize], ids[b as usize]);
            [a.min(b), a.max(b)]
        };
        let mut adjacent = HashMap::<_, Vec<usize>>::new();
        for i in 0..source.faces.len() {
            if face_normal(i).dot(normal) > 0.999999 {
                for e in edges(i) {
                    adjacent.entry(key(e)).or_default().push(i);
                }
            }
        }
        let mut seen = HashSet::from([face]);
        let mut region = vec![face];
        let mut boundary = vec![];
        let mut cursor = 0;
        while cursor < region.len() {
            for edge in edges(region[cursor]) {
                let neighbors = adjacent.get(&key(edge))?;
                if neighbors.len() == 1 {
                    boundary.push(edge);
                }
                for &n in neighbors {
                    if seen.insert(n) {
                        region.push(n);
                    }
                }
            }
            cursor += 1;
        }
        if boundary.is_empty() {
            return None;
        }
        Some(Self {
            source,
            normal,
            region,
            boundary,
        })
    }
    pub fn apply(&self, object: &mut Object, amount: f32) {
        let mut m = self.source.clone();
        let mut uv = object.texture_uvs(&m).map(|uv| (*uv).clone());
        let offset = amount * self.normal;
        let mut shifted = HashMap::new();
        for &i in &self.region {
            for j in &mut m.faces[i] {
                *j = *shifted.entry(*j).or_insert_with(|| {
                    if let Some(uv) = &mut uv {
                        uv.push(uv[*j as usize]);
                    }
                    m.vertices.push(self.source.vertices[*j as usize] + offset);
                    m.normals.push(self.normal);
                    m.vertices.len() as u32 - 1
                });
            }
        }
        for &[a, b] in &self.boundary {
            let p = m.vertices[a as usize];
            let q = m.vertices[b as usize];
            let n = (q - p).cross(offset).normalize_or_zero();
            let i = m.vertices.len() as u32;
            if let Some(uv) = &mut uv {
                uv.extend([Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y]);
            }
            m.vertices.extend([p, q, q + offset, p + offset]);
            m.normals.extend([n; 4]);
            m.faces.extend([[i, i + 1, i + 2], [i, i + 2, i + 3]]);
        }
        // Remove unused corners so bounds, framing and GLB accessors stay accurate.
        let mut remap = vec![u32::MAX; m.vertices.len()];
        let mut out = Mesh::default();
        let mut out_uv = Vec::new();
        for tri in m.faces {
            out.faces.push(tri.map(|j| {
                let old = j as usize;
                if remap[old] == u32::MAX {
                    remap[old] = out.vertices.len() as u32;
                    if let Some(uv) = &uv {
                        out_uv.push(uv[old]);
                    }
                    out.vertices.push(m.vertices[old]);
                    out.normals.push(m.normals[old]);
                }
                remap[old]
            }));
        }
        object.uv = uv.map(|_| Arc::new(out_uv));
        object.mesh = Some(Arc::new(out));
        object.shape = Shape::Mesh;
        object.twist = 0.;
        object.taper = 0.;
    }
}
