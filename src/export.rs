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
        scene.objects.iter().any(|o| !o.hidden),
        "Nenhum objeto visível"
    );
    let mut file = BufWriter::new(File::create(path)?);
    let mut start = 1;
    for o in scene.objects.iter().filter(|o| !o.hidden) {
        let mesh = Mesh::generate(o);
        let m = o.at(frame).matrix();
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
    for o in scene.objects.iter().filter(|o| !o.hidden) {
        let idx = nodes.len();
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
        let indices = bin.append(
            "SCALAR",
            m.faces.len() * 3,
            m.faces.iter().flatten().copied().map(u32::to_le_bytes),
            Some(34963),
        );
        let c = o.tone.powf(2.2);
        mats.push(json!({"name":o.name,"doubleSided":true,"pbrMetallicRoughness":{"baseColorFactor":[c,c,c,1.],"metallicFactor":o.metal,"roughnessFactor":0.62-o.metal*0.4}}));
        meshes.push(json!({"name":o.name,"primitives":[{"attributes":{"POSITION":pos,"NORMAL":normal},"indices":indices,"material":idx}]}));
        let p = o.at(0.);
        nodes.push(json!({"name":o.name,"mesh":idx,"translation":p.position,"rotation":p.quat(),"scale":p.scale}));
        if o.keys.len() < 2 {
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
    let mut root = json!({"asset":{"version":"2.0","generator":"Astro3D"},"scene":0,
        "scenes":[{"nodes":(0..nodes.len()).collect::<Vec<_>>()}],"nodes":nodes,"meshes":meshes,"materials":mats,
        "buffers":[{"byteLength":bin.bytes.len()}],"bufferViews":bin.views,"accessors":bin.accessors});
    if !channels.is_empty() {
        root["animations"] = json!([{"name":"Astro3D","channels":channels,"samplers":samplers}]);
    }
    let mut header = serde_json::to_vec(&root)?;
    header.resize(header.len().next_multiple_of(4), b' ');
    let size = u32::try_from(28 + header.len() + bin.bytes.len())?;
    let mut file = BufWriter::new(File::create(path)?);
    for word in [0x46546c67, 2, size, header.len() as u32, 0x4e4f534a] {
        file.write_all(&word.to_le_bytes())?;
    }
    file.write_all(&header)?;
    file.write_all(&(bin.bytes.len() as u32).to_le_bytes())?;
    file.write_all(&0x004e4942u32.to_le_bytes())?;
    file.write_all(&bin.bytes)?;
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
        encoder.write_frame(&gif::Frame {
            width: 800,
            height: 500,
            delay: (tick(frame + 1) - tick(frame)) as u16,
            buffer: std::borrow::Cow::Owned(image.pixels),
            ..Default::default()
        })?;
    }
    encoder.into_inner()?;
    writer.flush()?;
    drop(writer);
    ensure!(progress(1.), "Exportação cancelada");
    tmp.persist(path)?;
    Ok(())
}
