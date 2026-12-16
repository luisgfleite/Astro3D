use crate::appearance::{Material, Morph, Texture};
use crate::{
    Object, Scene, frame_all,
    mesh::{Mesh, Shape},
    rig::Skin,
    scene::Pose,
};
use anyhow::{Context, Result, bail, ensure};
use base64::Engine;
use glam::{Mat4, Quat, Vec3, Vec4};
use gltf::{
    animation::{Interpolation, util::ReadOutputs},
    buffer::Source,
};
use std::{fs, path::Path, sync::Arc};

pub fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn open(path: &Path, clip: usize) -> Result<Scene> {
    let mut scene = match extension(path).as_str() {
        "astro" | "json" => return Scene::load(path),
        "glb" | "gltf" => load_gltf(path, clip)?,
        "fbx" => crate::fbx::read(path, clip)?,
        "rbxm" | "rbxmx" => crate::roblox::read(path, clip)?,
        _ => Scene {
            objects: crate::import(path)?,
            ..Default::default()
        },
    };
    scene.validate()?;
    frame_all(&mut scene, 0., None);
    scene.validate()?;
    Ok(scene)
}
/// Replace the current rig's animation without replacing geometry or bind data.
/// Restrict transfers to matching local spaces. No automatic retargeting.
pub fn apply_clip(path: &Path, scene: &mut Scene, clip: usize) -> Result<()> {
    if matches!(extension(path).as_str(), "rbxm" | "rbxmx") {
        return crate::roblox::apply_clip(path, scene, clip);
    }
    let source = open(path, clip)?;
    let mut next = scene.clone();
    let mut targets = std::collections::HashMap::new();
    for (i, o) in next.objects.iter_mut().enumerate().filter(|(_, o)| o.joint) {
        ensure!(
            targets.insert(o.name.clone(), i).is_none(),
            "Há ossos de mesmo nome na cena"
        );
        o.keys.clear();
    }
    ensure!(
        !targets.is_empty(),
        "Abra um rig antes de aplicar a animação"
    );
    if next.camera_keys.is_empty() && next.objects.iter().all(|o| o.last_key().is_none()) {
        next.fps = source.fps;
    }
    let convert = |f: u32| (f * next.fps + source.fps / 2) / source.fps;
    next.end = convert(source.end).max(1).max(
        next.objects
            .iter()
            .filter_map(|o| o.last_key().copied())
            .chain(next.camera_keys.keys().next_back().copied())
            .max()
            .unwrap_or(1),
    );
    let mut applied = std::collections::HashSet::new();
    for o in source.objects.iter().filter(|o| !o.keys.is_empty()) {
        if !o.joint && !targets.contains_key(&o.name) {
            ensure!(
                o.keys
                    .values()
                    .all(|p| p.matrix().abs_diff_eq(o.pose.matrix(), 0.0002)),
                "Movimento externo ao esqueleto em {}. Abra a cena inteira",
                o.name
            );
            continue;
        }
        let &i = targets
            .get(&o.name)
            .with_context(|| format!("Osso {} ausente", o.name))?;
        ensure!(applied.insert(i), "Osso repetido no clipe");
        let to = &next.objects[i];
        let from_parent = o.parent.map(|j| &source.objects[j].name);
        let to_parent = to.parent.map(|j| &next.objects[j].name);
        ensure!(
            from_parent == to_parent && o.pose.matrix().abs_diff_eq(to.pose.matrix(), 0.001),
            "Pose de repouso ou hierarquia incompatível em {}",
            o.name
        );
        let to = &mut next.objects[i];
        to.curve = o.curve;
        to.keys = o.keys.iter().map(|(&f, &p)| (convert(f), p)).collect();
    }
    ensure!(
        !applied.is_empty(),
        "O clipe não tem animação de ossos compatível"
    );
    next.validate()?;
    *scene = next;
    Ok(())
}

pub fn write(scene: &Scene, path: &Path) -> Result<()> {
    match extension(path).as_str() {
        "glb" | "gltf" => crate::export::glb(scene, path),
        "fbx" => crate::fbx::write(scene, path),
        "rbxm" | "rbxmx" => crate::roblox::write(scene, path),
        _ => bail!("Use GLB, glTF, FBX, RBXM ou RBXMX"),
    }
}

fn buffer_uri(parent: &Path, uri: &str) -> Result<Vec<u8>> {
    if uri.starts_with("data:") {
        let (kind, data) = uri.split_once(',').context("Data URI inválida")?;
        ensure!(kind.ends_with(";base64"), "Buffer sem base64");
        return Ok(base64::engine::general_purpose::STANDARD.decode(data)?);
    }
    let uri = uri.replace("%20", " ");
    ensure!(
        !uri.contains([':', '\\'])
            && Path::new(&uri).components().all(|c| matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )),
        "Use buffers locais na pasta do glTF"
    );
    let path = parent.join(uri).canonicalize()?;
    ensure!(
        path.starts_with(parent)
            && path.is_file()
            && fs::metadata(&path)?.len() <= 512 * 1024 * 1024,
        "Buffer externo inválido"
    );
    Ok(fs::read(path)?)
}
pub(crate) fn load_gltf(path: &Path, clip: usize) -> Result<Scene> {
    ensure!(
        fs::metadata(path)?.len() <= 512 * 1024 * 1024,
        "Limite de 512 MiB"
    );
    // Invalid third-party accessor offsets can panic in the gltf iterator.
    std::panic::catch_unwind(|| parse(path, clip))
        .map_err(|_| anyhow::anyhow!("Dados glTF inválidos"))?
}
fn parse(path: &Path, clip: usize) -> Result<Scene> {
    let mut doc = gltf::Gltf::open(path).context("glTF ou GLB inválido")?;
    let abs = path.canonicalize()?;
    let parent = abs.parent().context("Pasta inválida")?;
    let mut data = Vec::new();
    let mut bytes = 0;
    for b in doc.document.buffers() {
        let buf = match b.source() {
            Source::Bin => doc.blob.take().context("GLB sem buffer binário")?,
            Source::Uri(uri) => buffer_uri(parent, uri)?,
        };
        bytes += buf.len();
        ensure!(
            b.length() <= buf.len() && bytes <= 512 * 1024 * 1024,
            "Buffer glTF inválido ou grande demais"
        );
        data.push(buf);
    }
    let get = |b: gltf::Buffer<'_>| data.get(b.index()).map(Vec::as_slice);
    ensure!(
        (1..=1025).contains(&doc.nodes().len()),
        "Use entre 1 e 1024 nós"
    );
    for a in doc.accessors() {
        ensure!(a.count() <= 12_000_000, "Accessor grande demais");
    }
    let mut scene = Scene {
        objects: vec![Object::new(Shape::Group); doc.nodes().len()],
        fps: 30,
        ..Default::default()
    };
    let mut joint_flags = vec![false; scene.objects.len()];
    let extras = |e: &gltf::json::Extras| -> serde_json::Value {
        e.as_ref()
            .and_then(|s| serde_json::from_str(s.get()).ok())
            .unwrap_or_default()
    };
    let meta = extras(&doc.as_json().extras);
    if let Some(style) = meta.get("astroStyle") {
        scene.style = serde_json::from_value(style.clone())?;
    }
    let mut images = vec![None; doc.images().len()];
    let mut vertices = 0;
    let mut deltas = 0usize;
    for node in doc.nodes() {
        let i = node.index();
        for child in node.children() {
            ensure!(
                scene.objects[child.index()].parent.replace(i).is_none(),
                "Nó com vários pais"
            );
        }
        let o = &mut scene.objects[i];
        o.name = node
            .name()
            .filter(|n| !n.trim().is_empty())
            .map_or_else(|| format!("Node {i}"), str::to_owned);
        joint_flags[i] |= extras(node.extras())["astroJoint"] == true;
        let (t, r, s) = node.transform().decomposed();
        o.pose = Pose {
            position: Vec3::from(t),
            rotation: Pose::angles(Quat::from_array(r)),
            scale: Vec3::from(s),
        };
        let Some(mesh) = node.mesh() else { continue };
        let mut skin = Skin::default();
        if let Some(s) = node.skin() {
            skin.joints = s.joints().map(|j| j.index()).collect();
            for &j in &skin.joints {
                joint_flags[j] = true;
            }
            skin.inverse_bind = if s.inverse_bind_matrices().is_some() {
                s.reader(get)
                    .read_inverse_bind_matrices()
                    .context("Matrizes de repouso inválidas")?
                    .map(|m| Mat4::from_cols_array_2d(&m))
                    .collect()
            } else {
                vec![Mat4::IDENTITY; skin.joints.len()]
            };
        }
        let mut m = Mesh::default();
        let mut normals = true;
        let names = extras(mesh.extras());
        let weights = node.weights().or_else(|| mesh.weights());
        let mut uvs = Vec::new();
        let mut any_uv = false;
        let mut shared = None;
        for primitive in mesh.primitives() {
            ensure!(
                primitive.mode() == gltf::mesh::Mode::Triangles,
                "Converta a malha em triângulos"
            );
            let read = primitive.reader(get);
            let pbr = primitive.material().pbr_metallic_roughness();
            let color = pbr.base_color_factor();
            let texture = pbr.base_color_texture();
            let set = texture.as_ref().map_or(0, |info| info.tex_coord());
            let map = if let Some(info) = texture {
                let source = info.texture().source();
                let entry = &mut images[source.index()];
                if entry.is_none() {
                    let bytes = match source.source() {
                        gltf::image::Source::View { view, .. } => {
                            let buf = get(view.buffer()).context("Imagem sem buffer")?;
                            buf.get(view.offset()..view.offset() + view.length())
                                .context("Imagem incompleta")?
                                .to_vec()
                        }
                        gltf::image::Source::Uri { uri, .. } => buffer_uri(parent, uri)?,
                    };
                    *entry = Some(Arc::new(Texture::decode(bytes)?));
                }
                entry.clone()
            } else {
                None
            };
            let mut mat = Material {
                first_face: m.faces.len(),
                texture: map,
                tint: std::array::from_fn(|i| (color[i].powf(1. / 2.2) * 255.).round() as u8),
            };
            let props = extras(primitive.material().extras());
            if let Some(tint) = props.get("astroTint") {
                mat.tint = serde_json::from_value(tint.clone())?;
                o.tone = props["astroTone"].as_f64().unwrap_or(1.) as f32;
            } else {
                o.tone = 1.;
            }
            o.metal = pbr.metallic_factor();
            o.materials.push(mat);
            // Reuse vertex data when multiple draw ranges share every accessor.
            let layout = (
                primitive
                    .attributes()
                    .map(|(key, a)| (key, a.index()))
                    .collect::<Vec<_>>(),
                set,
                primitive
                    .morph_targets()
                    .map(|t| {
                        (
                            t.positions().map(|a| a.index()),
                            t.normals().map(|a| a.index()),
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            let reuse = shared.as_ref() == Some(&layout);
            let base = if reuse { 0 } else { m.vertices.len() as u32 };
            let count = read.read_positions().context("Malha sem posições")?.len();
            if !reuse {
                if base == 0 {
                    shared = Some(layout);
                }
                let uv = read.read_tex_coords(set);
                any_uv |= uv.is_some();
                if let Some(uv) = uv {
                    uvs.extend(uv.into_f32().map(glam::Vec2::from));
                } else {
                    uvs.resize(uvs.len() + count, glam::Vec2::ZERO);
                }
                ensure!(uvs.len() == base as usize + count, "UVs incompletos");
                let targets = primitive.morph_targets().count();
                deltas += targets * count;
                ensure!(
                    deltas <= 16_000_000 && (base == 0 || targets == o.morphs.len()),
                    "Quantidade de morph targets incompatível"
                );
                if let Some(w) = weights {
                    ensure!(w.len() == targets, "Pesos de expressão incompletos");
                }
                for (index, (pos, normal, _)) in read.read_morph_targets().enumerate() {
                    if base == 0 {
                        o.morphs.push(Morph {
                            name: names["targetNames"][index]
                                .as_str()
                                .map(str::to_owned)
                                .unwrap_or_else(|| format!("Morph {}", index + 1)),
                            positions: Arc::default(),
                            normals: normal.as_ref().map(|_| Arc::default()),
                            weight: weights.map_or(0., |w| w[index]),
                        });
                    }
                    let target = &mut o.morphs[index];
                    let positions = Arc::make_mut(&mut target.positions);
                    if let Some(p) = pos {
                        positions.extend(p.map(Vec3::from));
                    } else {
                        positions.resize(positions.len() + count, Vec3::ZERO);
                    }
                    if let (Some(ns), Some(d)) = (normal, &mut target.normals) {
                        Arc::make_mut(d).extend(ns.map(Vec3::from));
                    } else {
                        target.normals = None;
                    }
                }
                m.vertices.extend(
                    read.read_positions()
                        .context("Malha sem posições")?
                        .map(Vec3::from),
                );
                vertices += count;
                ensure!(vertices <= 4_000_000, "Limite de 4 milhões de vértices");
                if let Some(ns) = read.read_normals() {
                    m.normals.extend(ns.map(Vec3::from));
                } else {
                    normals = false;
                }
            }
            let indices: Vec<u32> = if primitive.indices().is_some() {
                read.read_indices()
                    .context("Índices inválidos")?
                    .into_u32()
                    .collect()
            } else {
                (0..count as u32).collect()
            };
            ensure!(
                indices.len().is_multiple_of(3) && indices.iter().all(|&k| (k as usize) < count),
                "Índice de triângulo inválido"
            );
            m.faces.extend(
                indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|a| [a[0] + base, a[1] + base, a[2] + base]),
            );
            if !reuse && node.skin().is_some() {
                ensure!(
                    read.read_joints(1).is_none() && read.read_weights(1).is_none(),
                    "Limite o rig a quatro influências por vértice antes de importar"
                );
                skin.indices.extend(
                    read.read_joints(0)
                        .context("Malha sem JOINTS_0")?
                        .into_u16(),
                );
                for mut w in read
                    .read_weights(0)
                    .context("Malha sem WEIGHTS_0")?
                    .into_f32()
                {
                    let sum = w.iter().sum::<f32>();
                    ensure!(sum.is_finite() && sum > 0., "Vértice sem peso válido");
                    for x in &mut w {
                        *x /= sum;
                    }
                    skin.weights.push(w);
                }
                ensure!(
                    skin.indices.len() == m.vertices.len()
                        && skin.weights.len() == m.vertices.len(),
                    "Pesos incompletos"
                );
            }
        }
        if any_uv {
            o.uv = Some(Arc::new(uvs));
        }
        if !normals {
            m.normals();
        }
        o.mesh = Some(Arc::new(m));
        o.shape = Shape::Mesh;
        if node.skin().is_some() {
            o.skin = Some(Arc::new(skin));
        }
    }
    for (o, j) in scene.objects.iter_mut().zip(joint_flags) {
        o.joint = j;
    }
    if let Some(anim) = doc.animations().nth(clip) {
        let mut tracks = vec![];
        for channel in anim.channels() {
            let read = channel.reader(get);
            let times: Vec<f32> = read.read_inputs().context("Faltam os tempos")?.collect();
            ensure!(
                !times.is_empty()
                    && times.iter().all(|t| t.is_finite() && *t >= 0.)
                    && times.windows(2).all(|w| w[0] < w[1]),
                "Tempos inválidos"
            );
            let (kind, values): (Kind, Vec<Vec4>) = match read
                .read_outputs()
                .context("Faltam os dados de animação")?
            {
                ReadOutputs::Translations(v) => {
                    (Kind::Move, v.map(|x| Vec3::from(x).extend(0.)).collect())
                }
                ReadOutputs::Scales(v) => {
                    (Kind::Scale, v.map(|x| Vec3::from(x).extend(0.)).collect())
                }
                ReadOutputs::Rotations(v) => (Kind::Rotate, v.into_f32().map(Vec4::from).collect()),
                ReadOutputs::MorphTargetWeights(v) => {
                    let node = channel.target().node().index();
                    let count = scene.objects[node].morphs.len();
                    let mode = channel.sampler().interpolation();
                    let stride = if mode == Interpolation::CubicSpline {
                        3
                    } else {
                        1
                    };
                    let raw = v.into_f32().collect::<Vec<_>>();
                    ensure!(
                        count > 0
                            && raw.len() == times.len() * count * stride
                            && raw.len() <= 6_000_000,
                        "Canal de expressão inválido"
                    );
                    for i in 0..count {
                        let values = raw.chunks_exact(count).map(|v| Vec4::splat(v[i])).collect();
                        tracks.push(Track {
                            node,
                            times: times.clone(),
                            kind: Kind::Weight(i),
                            values,
                            mode,
                        });
                    }
                    continue;
                }
            };
            let mode = channel.sampler().interpolation();
            ensure!(
                values.len()
                    == times.len()
                        * if mode == Interpolation::CubicSpline {
                            3
                        } else {
                            1
                        },
                "Canal de animação incompleto"
            );
            tracks.push(Track {
                node: channel.target().node().index(),
                times,
                kind,
                values,
                mode,
            });
        }
        let duration = tracks
            .iter()
            .map(|t| *t.times.last().unwrap())
            .fold(0., f32::max);
        let fps = meta["astroFps"]
            .as_u64()
            .filter(|f| (1..=120).contains(f))
            .map(|f| f as u32)
            .unwrap_or_else(|| {
                [30, 24, 25, 60, 48, 50, 120]
                    .into_iter()
                    .find(|&fps| {
                        tracks.iter().all(|t| {
                            t.times
                                .iter()
                                .all(|s| (s * fps as f32 - (s * fps as f32).round()).abs() < 0.002)
                        })
                    })
                    .unwrap_or(60)
            });
        scene.fps = fps;
        scene.end = ((duration * fps as f32).round() as u32).max(1);
        ensure!(
            scene.end <= 36000 && tracks.len() * (scene.end as usize + 1) <= 6_000_000,
            "Animação longa demais"
        );
        for track in tracks {
            let o = &mut scene.objects[track.node];
            for f in 0..=scene.end {
                let v = track.sample(f as f32 / fps as f32);
                if let Kind::Weight(i) = track.kind {
                    o.morph_keys
                        .entry(f)
                        .or_insert_with(|| vec![0.; o.morphs.len()])[i] = v.x;
                    continue;
                }
                let p = o.keys.entry(f).or_insert(o.pose);
                match track.kind {
                    Kind::Weight(_) => unreachable!(),
                    Kind::Move => p.position = v.truncate(),
                    Kind::Scale => p.scale = v.truncate(),
                    Kind::Rotate => p.rotation = Pose::angles(Quat::from_array(v.to_array())),
                }
            }
        }
    } else {
        ensure!(clip == 0, "Clipe inexistente");
        if let (Some(fps), Some(end)) = (meta["astroFps"].as_u64(), meta["astroEnd"].as_u64()) {
            scene.fps = u32::try_from(fps)?;
            scene.end = u32::try_from(end)?;
        }
    }
    if let Some(node) = doc.nodes().find(|n| n.camera().is_some()) {
        let i = node.index();
        if let Some(track) = meta.get("astroCamera")
            && i + 1 == scene.objects.len()
            && node.name() == Some("Astro3D Camera")
            && node.mesh().is_none()
            && node.children().next().is_none()
            && !scene.objects[i].joint
        {
            scene.camera_keys = serde_json::from_value(track["keys"].clone())?;
            scene.camera_curve = serde_json::from_value(track["curve"].clone())?;
            scene.objects.pop();
        } else {
            scene.validate()?;
            let mut camera = crate::scene::Camera::default();
            match node.camera().unwrap().projection() {
                gltf::camera::Projection::Perspective(p) => {
                    camera.fov = p.yfov().to_degrees().clamp(1., 179.);
                    camera.distance = 1.;
                }
                gltf::camera::Projection::Orthographic(p) => {
                    camera.ortho = true;
                    camera.distance = (p.ymag() * 2.74).clamp(0.1, 100000.);
                }
            }
            let moving = std::iter::successors(Some(i), |&id| scene.objects[id].parent)
                .any(|id| !scene.objects[id].keys.is_empty());
            for f in 0..=if moving { scene.end } else { 0 } {
                let world = scene.worlds(f as f32)[i];
                let (_, q, eye) = world.to_scale_rotation_translation();
                let (yaw, pitch, roll) = q.to_euler(glam::EulerRot::YXZ);
                camera.yaw = yaw;
                camera.pitch = -pitch;
                camera.roll = roll;
                camera.target = eye - q * Vec3::Z * camera.distance;
                scene.camera_keys.insert(f, camera);
            }
            scene.camera_curve = crate::scene::Curve::Linear;
        }
    }
    scene.validate()?;
    Ok(scene)
}
enum Kind {
    Weight(usize),
    Move,
    Scale,
    Rotate,
}
struct Track {
    node: usize,
    times: Vec<f32>,
    kind: Kind,
    values: Vec<Vec4>,
    mode: Interpolation,
}
impl Track {
    fn sample(&self, t: f32) -> Vec4 {
        let i = self.times.partition_point(|&s| s <= t).saturating_sub(1);
        let j = (i + 1).min(self.times.len() - 1);
        let dt = self.times[j] - self.times[i];
        let u = if dt > 0. {
            ((t - self.times[i]) / dt).clamp(0., 1.)
        } else {
            0.
        };
        let v = &self.values;
        match self.mode {
            Interpolation::Step => v[i],
            Interpolation::Linear if matches!(self.kind, Kind::Rotate) => {
                let q = |k: usize| Quat::from_array(v[k].to_array()).normalize();
                Vec4::from_array(q(i).slerp(q(j), u).to_array())
            }
            Interpolation::Linear => v[i].lerp(v[j], u),
            Interpolation::CubicSpline => {
                let u2 = u * u;
                let u3 = u2 * u;
                v[i * 3 + 1] * (2. * u3 - 3. * u2 + 1.)
                    + v[i * 3 + 2] * dt * (u3 - 2. * u2 + u)
                    + v[j * 3 + 1] * (3. * u2 - 2. * u3)
                    + v[j * 3] * dt * (u3 - u2)
            }
        }
    }
}
