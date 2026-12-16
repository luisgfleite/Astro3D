//! Roblox animation interchange. The joint pivot is Part0 * C0, the driven
//! part is pivot * Pose.CFrame * inverse(C1). Meshes are local size proxies.
use crate::{
    Object, Scene,
    mesh::{Mesh, Shape},
    rig::Skin,
    scene::Pose,
};
use anyhow::{Context, Result, bail, ensure};
use glam::{Mat4, Vec3};
use rbx_dom_weak::{
    Instance, InstanceBuilder, WeakDom,
    types::{CFrame, Matrix3, Ref, Variant, Vector3},
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{BufWriter, Write},
    path::Path,
    sync::Arc,
};

#[derive(serde::Deserialize)]
struct Link {
    name: String,
    parent: String,
    c0: [f32; 12],
    c1: [f32; 12],
    size: [f32; 3],
}
fn matrix(a: [f32; 12]) -> Mat4 {
    let [x, y, z, a, b, c, d, e, f, g, h, i] = a;
    Mat4::from_cols_array(&[a, d, g, 0., b, e, h, 0., c, f, i, 0., x, y, z, 1.])
}
fn cframe(m: Mat4) -> CFrame {
    let v = |v: glam::Vec4| Vector3::new(v.x, v.y, v.z);
    let r = m.transpose();
    CFrame::new(
        v(m.w_axis),
        Matrix3::new(v(r.x_axis), v(r.y_axis), v(r.z_axis)),
    )
}
fn property<'a>(item: &'a Instance, name: &str) -> Option<&'a Variant> {
    item.properties.get(&name.into())
}
fn components(item: &Instance, key: &str) -> [f32; 12] {
    if let Some(Variant::CFrame(c)) = property(item, key) {
        let (p, r) = (c.position, c.orientation);
        [
            p.x, p.y, p.z, r.x.x, r.x.y, r.x.z, r.y.x, r.y.y, r.y.z, r.z.x, r.z.y, r.z.z,
        ]
    } else {
        [0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1.]
    }
}
pub fn template(kind: &str) -> Result<Scene> {
    let mut source: HashMap<String, Vec<Link>> =
        serde_json::from_str(include_str!("roblox_rigs.json"))?;
    let links = source
        .remove(&kind.to_ascii_uppercase())
        .context("Use R6 ou R15")?;
    build(links, kind)
}
fn build(mut links: Vec<Link>, name: &str) -> Result<Scene> {
    ensure!(
        !links.is_empty() && links.len() <= 255,
        "Rig vazio ou com mais de 255 juntas"
    );
    let parts: HashSet<_> = links.iter().map(|l| &l.name).collect();
    let roots: HashSet<_> = links
        .iter()
        .map(|l| &l.parent)
        .filter(|p| !parts.contains(p))
        .collect();
    ensure!(
        roots.len() == 1 && parts.len() == links.len(),
        "Separe os rigs e use nomes de partes únicos"
    );
    let root = (*roots.iter().next().unwrap()).clone();
    let mut scene = Scene {
        fps: 30,
        end: 60,
        ..Default::default()
    };
    let mut mesh = Mesh::default();
    let mut skin = Skin::default();
    let mut base = Object::new(Shape::Group);
    base.joint = true;
    base.name = root.clone();
    base.pose.position.y = 3.;
    let mut joints = HashMap::from([(root, (0, Mat4::IDENTITY, base.pose.matrix()))]);
    skin.joints.push(0);
    skin.inverse_bind.push(base.pose.matrix().inverse());
    scene.objects.push(base);
    let cube = Mesh::generate(&Object::default());
    while !links.is_empty() {
        let k = links
            .iter()
            .position(|l| joints.contains_key(&l.parent))
            .context("Ciclo nas juntas")?;
        let l = links.remove(k);
        let (parent, offset, parent_world) = joints[&l.parent];
        let i = scene.objects.len();
        let mut node = Object::new(Shape::Group);
        node.name = l.name.clone();
        node.parent = Some(parent);
        node.joint = true;
        node.pose = Pose::from_matrix(offset * matrix(l.c0));
        let world = parent_world * node.pose.matrix();
        let inv = matrix(l.c1).inverse();
        joints.insert(l.name, (i, inv, world));
        skin.joints.push(i);
        skin.inverse_bind.push(world.inverse());
        let t = world * inv * Mat4::from_scale(Vec3::from(l.size) * 0.48);
        let start = mesh.vertices.len() as u32;
        for (&v, &n) in cube.vertices.iter().zip(&cube.normals) {
            mesh.vertices.push(t.transform_point3(v));
            mesh.normals.push(
                t.inverse()
                    .transpose()
                    .transform_vector3(n)
                    .normalize_or_zero(),
            );
            skin.indices.push([i as u16, 0, 0, 0]);
            skin.weights.push([1., 0., 0., 0.]);
        }
        mesh.faces
            .extend(cube.faces.iter().map(|f| f.map(|v| v + start)));
        scene.objects.push(node);
    }
    let mut body = Object::new(Shape::Mesh);
    body.name = format!("{} · Proxy", name.to_uppercase());
    body.skin = Some(Arc::new(skin));
    body.mesh = Some(Arc::new(mesh));
    scene.objects.push(body);
    scene.camera.yaw = 2.92;
    scene.validate()?;
    crate::frame_all(&mut scene, 0., None);
    Ok(scene)
}
fn read_dom(path: &Path) -> Result<WeakDom> {
    ensure!(
        fs::metadata(path)?.len() <= 128 * 1024 * 1024,
        "Limite de 128 MiB"
    );
    let reader = std::io::BufReader::new(fs::File::open(path)?);
    if crate::interchange::extension(path) == "rbxm" {
        Ok(rbx_binary::from_reader(reader)?)
    } else {
        Ok(rbx_xml::from_reader_default(reader)?)
    }
}
fn links(dom: &WeakDom) -> Result<Vec<Link>> {
    let lookup = |id: Ref| dom.get_by_ref(id).context("Referência de rig ausente");
    let mut links = vec![];
    for item in dom.descendants() {
        let pair = |a, b| -> Option<_> {
            let (Variant::Ref(first), Variant::Ref(second)) =
                (property(item, a)?, property(item, b)?)
            else {
                return None;
            };
            Some((dom.get_by_ref(*first)?, dom.get_by_ref(*second)?))
        };
        let (p, q, c0, c1) = match item.class.as_str() {
            "Motor6D" => {
                let Some((p, q)) = pair("Part0", "Part1") else {
                    continue;
                };
                (p, q, components(item, "C0"), components(item, "C1"))
            }
            "AnimationConstraint" => {
                let Some((a, b)) = pair("Attachment0", "Attachment1") else {
                    continue;
                };
                (
                    lookup(a.parent())?,
                    lookup(b.parent())?,
                    components(a, "CFrame"),
                    components(b, "CFrame"),
                )
            }
            _ => continue,
        };
        let size = match property(q, "Size").or_else(|| property(q, "size")) {
            Some(Variant::Vector3(v)) => [v.x, v.y, v.z],
            _ => [1., 1., 1.],
        };
        links.push(Link {
            name: q.name.clone(),
            parent: p.name.clone(),
            size,
            c0,
            c1,
        });
    }
    Ok(links)
}
fn sequences(dom: &WeakDom) -> impl Iterator<Item = &Instance> {
    dom.descendants()
        .filter(|v| v.class.as_str() == "KeyframeSequence")
}
pub fn read(path: &Path, clip: usize) -> Result<Scene> {
    let dom = read_dom(path)?;
    let links = links(&dom)?;
    let seq = sequences(&dom).nth(clip);
    let mut scene = if !links.is_empty() {
        build(links, "Roblox")?
    } else {
        let seq =
            seq.context("Arquivo sem rig Motor6D, AnimationConstraint ou KeyframeSequence")?;
        let r6 = dom.descendants_of(seq.referent()).any(|v| {
            v.class.as_str() == "Pose"
                && matches!(
                    v.name.as_str(),
                    "Torso" | "Right Arm" | "Left Arm" | "Right Leg" | "Left Leg"
                )
        });
        template(if r6 { "R6" } else { "R15" })?
    };
    if let Some(seq) = seq {
        apply(&dom, seq, &mut scene)?;
    } else {
        ensure!(clip == 0, "Clipe inexistente");
    }
    Ok(scene)
}
pub fn apply_clip(path: &Path, scene: &mut Scene, clip: usize) -> Result<()> {
    let dom = read_dom(path)?;
    let seq = sequences(&dom)
        .nth(clip)
        .context("KeyframeSequence ausente")?;
    let mut next = scene.clone();
    apply(&dom, seq, &mut next)?;
    *scene = next;
    Ok(())
}
fn apply(dom: &WeakDom, seq: &Instance, scene: &mut Scene) -> Result<()> {
    let mut names = HashMap::new();
    for (i, o) in scene
        .objects
        .iter_mut()
        .enumerate()
        .filter(|(_, o)| o.joint)
    {
        ensure!(
            names.insert(o.name.clone(), i).is_none(),
            "Há ossos de mesmo nome"
        );
        o.keys.clear();
        o.curve = crate::scene::Curve::Linear;
    }
    let frames: Vec<_> = seq
        .children()
        .iter()
        .filter_map(|id| dom.get_by_ref(*id))
        .filter(|k| k.class.as_str() == "Keyframe")
        .collect();
    let time = |k: &Instance| match property(k, "Time") {
        Some(Variant::Float32(t)) => *t,
        _ => 0.,
    };
    let fps = [30, 24, 25, 60, 48, 50, 120]
        .into_iter()
        .find(|&fps| {
            frames.iter().all(|k| {
                let f = time(k) * fps as f32;
                (f - f.round()).abs() < 0.002
            })
        })
        .unwrap_or(60);
    if scene.camera_keys.is_empty() && scene.objects.iter().all(|o| o.last_key().is_none()) {
        scene.fps = fps;
    }
    let mut last = 1;
    let mut count = 0;
    for k in frames {
        ensure!(
            time(k).is_finite() && time(k) >= 0.,
            "Tempo de clipe inválido"
        );
        let f = (time(k) * scene.fps as f32).round() as u32;
        ensure!(f <= 36000, "Animação longa demais");
        last = last.max(f);
        for pose in dom
            .descendants_of(k.referent())
            .filter(|v| v.class.as_str() == "Pose")
        {
            let Some(&i) = names.get(&pose.name) else {
                bail!(
                    "Osso {} ausente. Abra o rig correspondente antes de aplicar o clipe",
                    pose.name
                )
            };
            let o = &mut scene.objects[i];
            if let Some(p) = dom.get_by_ref(pose.parent())
                && p.class.as_str() == "Pose"
            {
                ensure!(
                    o.parent == names.get(&p.name).copied(),
                    "Hierarquia incompatível em {}",
                    o.name
                );
            }
            let value = Pose::from_matrix(o.pose.matrix() * matrix(components(pose, "CFrame")));
            o.keys.insert(f, value);
            count += 1;
        }
    }
    ensure!(count > 0, "Clipe sem poses");
    scene.end = last.max(
        scene
            .objects
            .iter()
            .filter_map(|o| o.last_key().copied())
            .chain(scene.camera_keys.keys().next_back().copied())
            .max()
            .unwrap_or(1),
    );
    scene.validate()
}

pub fn write(scene: &Scene, path: &Path) -> Result<()> {
    scene.validate()?;
    let joints: Vec<_> = scene
        .objects
        .iter()
        .enumerate()
        .filter(|(_, o)| o.joint)
        .collect();
    ensure!(!joints.is_empty(), "A cena precisa de um esqueleto");
    let mut names = HashSet::new();
    let mut children = vec![vec![]; scene.objects.len()];
    let mut roots = vec![];
    for &(i, o) in &joints {
        ensure!(names.insert(&o.name), "Nomes de ossos duplicados");
        ensure!(
            o.keys
                .values()
                .all(|p| p.scale.abs_diff_eq(o.pose.scale, 0.0001)),
            "Pose Roblox não aceita escala animada em {}",
            o.name
        );
        if let Some(j) = o.parent.filter(|&j| scene.objects[j].joint) {
            children[j].push(i);
        } else {
            roots.push(i);
        }
    }
    ensure!(roots.len() == 1, "Exporte um único rig por clipe Roblox");
    ensure!(
        joints.len() * (scene.end as usize + 1) <= 250_000,
        "Clipe muito grande para RBXM"
    );
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let seq = dom.insert(
        dom.root_ref(),
        InstanceBuilder::new("KeyframeSequence")
            .with_name("Astro3D")
            .with_property("Loop", true),
    );
    for frame in 0..=scene.end {
        let key = dom.insert(
            seq,
            InstanceBuilder::new("Keyframe").with_property("Time", frame as f32 / scene.fps as f32),
        );
        let mut stack = vec![(roots[0], key)];
        while let Some((i, parent)) = stack.pop() {
            let o = &scene.objects[i];
            let delta = o.pose.matrix().inverse() * o.at(frame as f32).matrix();
            let p = dom.insert(
                parent,
                InstanceBuilder::new("Pose")
                    .with_name(&o.name)
                    .with_property("CFrame", cframe(delta))
                    .with_property("Weight", 1f32),
            );
            stack.extend(children[i].iter().map(|&j| (j, p)));
        }
    }
    let mut file = BufWriter::new(fs::File::create(path)?);
    if crate::interchange::extension(path) == "rbxm" {
        rbx_binary::to_writer(&mut file, &dom, &[seq])?;
    } else {
        rbx_xml::to_writer_default(&mut file, &dom, &[seq])?;
    }
    file.flush()?;
    Ok(())
}
