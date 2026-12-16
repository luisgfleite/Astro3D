mod video;
pub use video::mp4;

use crate::{
    mesh::Mesh,
    scene::{Curve, Scene},
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

pub fn obj(scene: &Scene, frame: f32, path: &Path) -> Result<()> {
    ensure!(
        scene
            .objects
            .iter()
            .any(|o| !o.hidden && o.shape != crate::mesh::Shape::Group),
        "Nenhum objeto visível"
    );
    let mut file = BufWriter::new(File::create(path)?);
    let worlds = scene.worlds(frame);
    let mut start = 1;
    for (i, o) in scene
        .objects
        .iter()
        .enumerate()
        .filter(|(_, o)| !o.hidden && o.shape != crate::mesh::Shape::Group)
    {
        let (mesh, m) = scene.geometry_at(i, &worlds, frame);
        let n = m.inverse().transpose();
        writeln!(file, "o {}", o.name.replace(char::is_whitespace, "_"))?;
        for v in &mesh.vertices {
            let p = m.transform_point3(*v);
            writeln!(file, "v {} {} {}", p.x, p.y, p.z)?;
        }
        for v in &mesh.normals {
            let p = n.transform_vector3(*v).normalize_or_zero();
            writeln!(file, "vn {} {} {}", p.x, p.y, p.z)?;
        }
        for f in &mesh.faces {
            let [a, b, c] = f.map(|i| i + start);
            writeln!(file, "f {a}//{a} {b}//{b} {c}//{c}")?;
        }
        start += mesh.vertices.len() as u32;
    }
    file.flush()?;
    Ok(())
}

#[derive(Default)]
struct Binary {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}
impl Binary {
    fn append(
        &mut self,
        kind: &str,
        count: usize,
        data: impl Iterator<Item = [u8; 4]>,
        target: Option<u32>,
    ) -> usize {
        let offset = self.bytes.len();
        self.bytes.extend(data.flatten());
        let mut view = json!({"buffer":0,"byteOffset":offset,"byteLength":self.bytes.len()-offset});
        if let Some(t) = target {
            view["target"] = json!(t);
        }
        let index = self.views.len();
        self.views.push(view);
        let component = if target == Some(34963) { 5125 } else { 5126 };
        self.accessors
            .push(json!({"bufferView":index,"componentType":component,"count":count,"type":kind}));
        index
    }
}
pub fn glb(scene: &Scene, path: &Path) -> Result<()> {
    scene.validate()?;
    let mut bin = Binary::default();
    let (mut nodes, mut meshes, mut mats) = (vec![], vec![], vec![]);
    let (mut channels, mut samplers) = (vec![], vec![]);
    let mut skins = vec![];
    let mut textures = Vec::new();
    let default_mat = crate::appearance::Material::default();
    let mut image_sources = Vec::new();
    let mut texture_ids = std::collections::HashMap::new();
    let mut roots = vec![];
    let mut children = vec![vec![]; scene.objects.len()];
    let mut keep = vec![false; scene.objects.len()];
    for (i, o) in scene.objects.iter().enumerate() {
        if o.hidden {
            continue;
        }
        for j in std::iter::once(i).chain(o.skin.iter().flat_map(|s| s.joints.iter().copied())) {
            let mut cursor = Some(j);
            while let Some(k) = cursor {
                if keep[k] {
                    break;
                }
                keep[k] = true;
                cursor = scene.objects[k].parent;
            }
        }
    }
    let mut ids = vec![0; keep.len()];
    for (id, (i, _)) in keep.iter().enumerate().filter(|(_, k)| **k).enumerate() {
        ids[i] = id;
    }
    for (i, o) in scene.objects.iter().enumerate() {
        if !keep[i] {
            continue;
        }
        if let Some(j) = o.parent {
            children[j].push(ids[i]);
        } else {
            roots.push(ids[i]);
        }
    }
    for (i, o) in scene.objects.iter().enumerate() {
        if !keep[i] {
            continue;
        }
        let idx = ids[i];
        let p = o.pose;
        let mut node =
            json!({"name":o.name,"translation":p.position,"rotation":p.quat(),"scale":p.scale});
        if !children[i].is_empty() {
            node["children"] = json!(children[i]);
        }
        if o.joint {
            node["extras"] = json!({"astroJoint":true});
        }
        if !o.hidden && o.shape != crate::mesh::Shape::Group {
            let m = Mesh::generate(o);
            let pos = bin.append(
                "VEC3",
                m.vertices.len(),
                m.vertices
                    .iter()
                    .flat_map(|v| v.to_array())
                    .map(f32::to_le_bytes),
                Some(34962),
            );
            let (lo, hi) = m.bounds();
            bin.accessors[pos]["min"] = json!(lo);
            bin.accessors[pos]["max"] = json!(hi);
            let normal = bin.append(
                "VEC3",
                m.vertices.len(),
                m.normals
                    .iter()
                    .flat_map(|n| n.try_normalize().unwrap_or(glam::Vec3::Y).to_array())
                    .map(f32::to_le_bytes),
                Some(34962),
            );
            let mut attributes = json!({"POSITION":pos,"NORMAL":normal});
            if let Some(uv) = o.texture_uvs(&m) {
                attributes["TEXCOORD_0"] = json!(bin.append(
                    "VEC2",
                    uv.len(),
                    uv.iter().flat_map(|v| v.to_array()).map(f32::to_le_bytes),
                    Some(34962)
                ));
            }
            let mut targets = Vec::new();
            for morph in &o.morphs {
                let mut add_delta = |delta: &[glam::Vec3]| {
                    bin.append(
                        "VEC3",
                        delta.len(),
                        delta
                            .iter()
                            .flat_map(|v| v.to_array())
                            .map(f32::to_le_bytes),
                        Some(34962),
                    )
                };
                let position = add_delta(&morph.positions);
                let mut target = json!({"POSITION":position});
                if let Some(normals) = &morph.normals {
                    target["NORMAL"] = json!(add_delta(normals));
                }
                let (lo, hi) = morph
                    .positions
                    .iter()
                    .fold((glam::Vec3::MAX, glam::Vec3::MIN), |(lo, hi), &v| {
                        (lo.min(v), hi.max(v))
                    });
                bin.accessors[position]["min"] = json!(lo);
                bin.accessors[position]["max"] = json!(hi);
                targets.push(target);
            }
            if let Some(s) = &o.skin {
                let j = bin.append(
                    "VEC4",
                    s.indices.len(),
                    s.indices
                        .iter()
                        .flat_map(|v| [[v[0], v[1]], [v[2], v[3]]])
                        .map(|[a, b]| (a as u32 | ((b as u32) << 16)).to_le_bytes()),
                    Some(34962),
                );
                bin.accessors[j]["componentType"] = json!(5123);
                attributes["JOINTS_0"] = json!(j);
                attributes["WEIGHTS_0"] = json!(bin.append(
                    "VEC4",
                    s.weights.len(),
                    s.weights.iter().flatten().copied().map(f32::to_le_bytes),
                    Some(34962)
                ));
                let bind = bin.append(
                    "MAT4",
                    s.joints.len(),
                    s.inverse_bind
                        .iter()
                        .flat_map(|m| m.to_cols_array())
                        .map(f32::to_le_bytes),
                    None,
                );
                node["skin"] = json!(skins.len());
                skins.push(json!({"joints":s.joints.iter().map(|&k|ids[k]).collect::<Vec<_>>(),"inverseBindMatrices":bind}));
            }
            node["mesh"] = json!(meshes.len());
            let mut primitives = Vec::new();
            for slot in 0..o.materials.len().max(1) {
                let mat = o.materials.get(slot).unwrap_or(&default_mat);
                let end = o
                    .materials
                    .get(slot + 1)
                    .map_or(m.faces.len(), |mat| mat.first_face);
                let faces = &m.faces[mat.first_face..end];
                let indices = bin.append(
                    "SCALAR",
                    faces.len() * 3,
                    faces.iter().flatten().copied().map(u32::to_le_bytes),
                    Some(34963),
                );
                let [r, g, b] = mat.tint.map(|v| (v as f32 / 255. * o.tone).powf(2.2));
                let mut pbr = json!({"baseColorFactor":[r,g,b,1.],"metallicFactor":o.metal,"roughnessFactor":0.62-o.metal*0.4});
                if let Some(tex) = &mat.texture {
                    let id = texture_ids
                        .entry(std::sync::Arc::as_ptr(tex))
                        .or_insert_with(|| {
                            let index = textures.len();
                            textures.push(json!({"source":index}));
                            image_sources.push(&tex.bytes);
                            index
                        });
                    pbr["baseColorTexture"] = json!({"index":id});
                }
                let mut primitive =
                    json!({"attributes":attributes,"indices":indices,"material":mats.len()});
                if !targets.is_empty() {
                    primitive["targets"] = json!(targets);
                }
                primitives.push(primitive);
                mats.push(json!({"name":o.name,"doubleSided":true,"pbrMetallicRoughness":pbr,"extras":{"astroTone":o.tone,"astroTint":mat.tint}}));
            }
            let mut mesh = json!({"name":o.name,"primitives":primitives});
            if !targets.is_empty() {
                mesh["weights"] = json!(o.morphs.iter().map(|m| m.weight).collect::<Vec<_>>());
                mesh["extras"] =
                    json!({"targetNames":o.morphs.iter().map(|m|&m.name).collect::<Vec<_>>()});
            }
            meshes.push(mesh);
        }
        nodes.push(node);
        if o.keys.is_empty() && (o.morph_keys.is_empty() || o.hidden) {
            continue;
        }
        // Bake every frame so that full Euler turns and easing survive quaternion interpolation.
        let count = scene.end as usize + 1;
        let input = bin.append(
            "SCALAR",
            count,
            (0..=scene.end).map(|f| (f as f32 / scene.fps as f32).to_le_bytes()),
            None,
        );
        bin.accessors[input]["min"] = json!([0.0]);
        bin.accessors[input]["max"] = json!([scene.end as f32 / scene.fps as f32]);
        if !o.hidden && !o.morph_keys.is_empty() {
            let output = bin.append(
                "SCALAR",
                count * o.morphs.len(),
                (0..=scene.end)
                    .flat_map(|f| o.weights_at(f as f32))
                    .map(f32::to_le_bytes),
                None,
            );
            channels.push(json!({"sampler":samplers.len(),"target":{"node":idx,"path":"weights"}}));
            let curve = if o.curve == Curve::Step {
                "STEP"
            } else {
                "LINEAR"
            };
            samplers.push(json!({"input":input,"output":output,"interpolation":curve}));
        }
        if o.keys.is_empty() {
            continue;
        }
        let poses: Vec<_> = (0..=scene.end).map(|f| o.at(f as f32)).collect();
        let mut last = poses[0].quat();
        let rotation = bin.append(
            "VEC4",
            count,
            poses
                .iter()
                .flat_map(|p| {
                    let mut q = p.quat();
                    if q.dot(last) < 0. {
                        q = -q;
                    }
                    last = q;
                    q.to_array()
                })
                .map(f32::to_le_bytes),
            None,
        );
        let translation = bin.append(
            "VEC3",
            count,
            poses
                .iter()
                .flat_map(|p| p.position.to_array())
                .map(f32::to_le_bytes),
            None,
        );
        let scale = bin.append(
            "VEC3",
            count,
            poses
                .iter()
                .flat_map(|p| p.scale.to_array())
                .map(f32::to_le_bytes),
            None,
        );
        for (name, output) in [
            ("translation", translation),
            ("rotation", rotation),
            ("scale", scale),
        ] {
            channels.push(json!({"sampler":samplers.len(),"target":{"node":idx,"path":name}}));
            let interpolation = if o.curve == Curve::Step {
                "STEP"
            } else {
                "LINEAR"
            };
            samplers.push(json!({"input":input,"output":output,"interpolation":interpolation}));
        }
    }
    ensure!(!nodes.is_empty(), "Nenhum objeto visível");
    let camera = if scene.camera_keys.is_empty() {
        None
    } else {
        let first = scene.camera_at(0.);
        let index = nodes.len();
        roots.push(index);
        nodes.push(json!({"name":"Astro3D Camera","camera":0,"translation":first.position(),"rotation":first.rotation()}));
        if scene.camera_keys.len() > 1 {
            let count = scene.end as usize + 1;
            let input = bin.append(
                "SCALAR",
                count,
                (0..=scene.end).map(|f| (f as f32 / scene.fps as f32).to_le_bytes()),
                None,
            );
            bin.accessors[input]["min"] = json!([0.]);
            bin.accessors[input]["max"] = json!([scene.end as f32 / scene.fps as f32]);
            let shots: Vec<_> = (0..=scene.end).map(|f| scene.camera_at(f as f32)).collect();
            let position = bin.append(
                "VEC3",
                count,
                shots
                    .iter()
                    .flat_map(|c| c.position().to_array())
                    .map(f32::to_le_bytes),
                None,
            );
            let rotation = bin.append(
                "VEC4",
                count,
                shots
                    .iter()
                    .flat_map(|c| c.rotation().to_array())
                    .map(f32::to_le_bytes),
                None,
            );
            for (path, output) in [("translation", position), ("rotation", rotation)] {
                channels
                    .push(json!({"sampler":samplers.len(),"target":{"node":index,"path":path}}));
                let interpolation = if scene.camera_curve == Curve::Step {
                    "STEP"
                } else {
                    "LINEAR"
                };
                samplers.push(json!({"input":input,"output":output,"interpolation":interpolation}));
            }
        }
        let projection = if first.ortho {
            let half = first.distance / 2.74;
            json!({"type":"orthographic","orthographic":{"xmag":half*16./9.,"ymag":half,"znear":0.01,"zfar":1000000.}})
        } else {
            json!({"type":"perspective","perspective":{"yfov":first.fov.to_radians(),"aspectRatio":16./9.,"znear":0.01}})
        };
        Some(projection)
    };
    let mut root = json!({"asset":{"version":"2.0","generator":"Astro3D"},"scene":0,"scenes":[{"nodes":roots}],"nodes":nodes,"extras":{"astroFps":scene.fps,"astroEnd":scene.end}});
    root["extras"]["astroStyle"] = json!(scene.style);
    if let Some(camera) = camera {
        root["cameras"] = json!([camera]);
        root["extras"]["astroCamera"] =
            json!({"keys":scene.camera_keys,"curve":scene.camera_curve});
    }
    if !textures.is_empty() {
        // Write image views last so accessor indices stay aligned with their views.
        let mut images = Vec::new();
        for data in image_sources {
            let mime = if data.starts_with(&[137, 80, 78, 71]) {
                "image/png"
            } else {
                "image/jpeg"
            };
            images.push(json!({"bufferView":bin.views.len(),"mimeType":mime}));
            bin.views
                .push(json!({"buffer":0,"byteOffset":bin.bytes.len(),"byteLength":data.len()}));
            bin.bytes.extend_from_slice(data);
            bin.bytes.resize(bin.bytes.len().next_multiple_of(4), 0);
        }
        root["textures"] = json!(textures);
        root["images"] = json!(images);
    }
    if !meshes.is_empty() {
        root["meshes"] = json!(meshes);
        root["materials"] = json!(mats);
    }
    if !skins.is_empty() {
        root["skins"] = json!(skins);
    }
    if !bin.bytes.is_empty() {
        root["buffers"] = json!([{"byteLength":bin.bytes.len()}]);
        root["bufferViews"] = json!(bin.views);
        root["accessors"] = json!(bin.accessors);
    }
    if !channels.is_empty() {
        root["animations"] = json!([{"name":"Astro3D","channels":channels,"samplers":samplers}]);
    }
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gltf"))
    {
        use base64::Engine;
        if !bin.bytes.is_empty() {
            root["buffers"][0]["uri"] = json!(format!(
                "data:application/octet-stream;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(&bin.bytes)
            ));
        }
        std::fs::write(path, serde_json::to_vec_pretty(&root)?)?;
        return Ok(());
    }
    let mut header = serde_json::to_vec(&root)?;
    header.resize(header.len().next_multiple_of(4), b' ');
    let size = u32::try_from(
        20 + header.len()
            + if bin.bytes.is_empty() {
                0
            } else {
                8 + bin.bytes.len()
            },
    )?;
    let mut file = BufWriter::new(File::create(path)?);
    for word in [0x46546c67, 2, size, header.len() as u32, 0x4e4f534a] {
        file.write_all(&word.to_le_bytes())?;
    }
    file.write_all(&header)?;
    if !bin.bytes.is_empty() {
        file.write_all(&(bin.bytes.len() as u32).to_le_bytes())?;
        file.write_all(&0x004e4942u32.to_le_bytes())?;
        file.write_all(&bin.bytes)?;
    }
    file.flush()?;
    Ok(())
}

/// GIF timestamps are centiseconds. Round absolute times to avoid drift at 24 fps.
pub fn animated_gif(
    scene: &Scene,
    path: &Path,
    mut progress: impl FnMut(f32) -> bool,
) -> Result<()> {
    use crate::render::{Options, Renderer};
    scene.validate()?;
    ensure!(scene.fps <= 100, "GIF permite no máximo 100 fps");
    let path = std::path::absolute(path)?;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    let mut renderer = Renderer::default();
    let palette: Vec<u8> = (0..=255).flat_map(|i| [i, i, i]).collect();
    let mut writer = BufWriter::new(tmp.as_file_mut());
    let mut encoder = gif::Encoder::new(&mut writer, 800, 500, &palette)?;
    encoder.set_repeat(gif::Repeat::Infinite)?;
    let tick = |f: u32| (f * 100 + scene.fps / 2) / scene.fps;
    for frame in 0..scene.end {
        ensure!(
            progress(frame as f32 / scene.end as f32),
            "Exportação cancelada"
        );
        let image = renderer.render(scene, frame as f32, Options::output(800, 500));
        let mut gif_frame = if image.rgb {
            gif::Frame::from_rgb_speed(800, 500, &image.pixels, 10)
        } else {
            gif::Frame {
                width: 800,
                height: 500,
                buffer: std::borrow::Cow::Owned(image.pixels),
                ..Default::default()
            }
        };
        gif_frame.delay = (tick(frame + 1) - tick(frame)) as u16;
        encoder.write_frame(&gif_frame)?;
    }
    encoder.into_inner()?;
    writer.flush()?;
    drop(writer);
    ensure!(progress(1.), "Exportação cancelada");
    tmp.persist(path)?;
    Ok(())
}
