pub mod appearance;
pub mod export;
pub mod extrude;
mod fbx;
pub mod interchange;
pub mod mesh;
pub mod render;
pub mod rig;
pub mod roblox;
pub mod scene;
use anyhow::{Context, Result, ensure};
pub use scene::{Object, Scene};
use std::{path::Path, process::Command};

pub fn import(path: &Path) -> Result<Vec<Object>> {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let mut objects = match ext.as_str() {
        "obj" => mesh::load_obj(path)?,
        "forma" => {
            let cmd = std::env::var_os("ASTRO3D_FORMA").unwrap_or_else(|| "forma".into());
            let dir = tempfile::tempdir()?;
            let obj = dir.path().join("geometry.obj");
            let mut proc = Command::new(cmd);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                proc.creation_flags(0x08000000);
            }
            let result = proc
                .args(["eval", "--strict", "--out"])
                .arg(&obj)
                .arg(path.canonicalize()?)
                .output()
                .context("Instale a CLI forma do Sculta v0.4.6 ou configure ASTRO3D_FORMA")?;
            ensure!(
                result.status.success(),
                "Sculta falhou. {}",
                String::from_utf8_lossy(&result.stderr)
            );
            mesh::load_obj(&obj)?
        }
        _ => anyhow::bail!("Use um arquivo OBJ ou .forma"),
    };
    if objects.len() == 1 {
        objects[0].name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
    }
    Ok(objects)
}

pub fn frame_all(scene: &mut Scene, at: f32, selection: Option<usize>) {
    use glam::Vec3;
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    let worlds = scene.worlds(at);
    for (i, o) in scene.objects.iter().enumerate() {
        if o.hidden || selection.is_some_and(|j| i != j) {
            continue;
        }
        if o.shape == mesh::Shape::Group && (!o.joint || selection.is_some()) {
            if selection.is_some() {
                scene.camera.target = worlds[i].w_axis.truncate();
            }
            continue;
        }
        let (mut m, transform) = scene.geometry_at(i, &worlds, at);
        if o.joint && m.vertices.is_empty() {
            m.vertices.push(Vec3::ZERO);
        }
        for v in m.vertices {
            let p = transform.transform_point3(v);
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    if lo.is_finite() {
        scene.camera.target = (lo + hi) * 0.5;
        scene.camera.distance = ((hi - lo).max_element() * 2.45).clamp(0.1, 100000.);
    }
}
