use crate::Scene;
use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
fn blender() -> PathBuf {
    if let Some(exe) = env::var_os("ASTRO3D_BLENDER") {
        return exe.into();
    }
    #[cfg(windows)]
    if let Some(dir) = env::var_os("ProgramFiles")
        && let Ok(items) = fs::read_dir(PathBuf::from(dir).join("Blender Foundation"))
        && let Some(exe) = items
            .flatten()
            .map(|d| d.path().join("blender.exe"))
            .filter(|p| p.is_file())
            .max()
    {
        return exe;
    }
    #[cfg(target_os = "macos")]
    if Path::new("/Applications/Blender.app/Contents/MacOS/Blender").exists() {
        return "/Applications/Blender.app/Contents/MacOS/Blender".into();
    }
    PathBuf::from("blender")
}

fn convert(dir: &Path, input: &Path, output: &Path, fps: u32, end: u32) -> Result<()> {
    let script = dir.join("bridge.py");
    fs::write(&script, include_str!("fbx.py"))?;
    let mut cmd = Command::new(blender());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let result = cmd
        .current_dir(dir)
        .args([
            "--background",
            "--factory-startup",
            "--disable-autoexec",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(&script)
        .arg("--")
        .arg(input.canonicalize()?)
        .arg(output)
        .arg(fps.to_string())
        .arg(end.to_string())
        .output()
        .context("FBX requer Blender. Instale o Blender ou configure ASTRO3D_BLENDER")?;
    ensure!(
        result.status.success() && output.is_file(),
        "Falha ao converter FBX no Blender. {} {}",
        String::from_utf8_lossy(&result.stderr),
        String::from_utf8_lossy(&result.stdout)
    );
    Ok(())
}
pub fn read(path: &Path, clip: usize) -> Result<Scene> {
    let dir = tempfile::tempdir()?;
    let model = dir.path().join("rig.glb");
    convert(dir.path(), path, &model, 0, 0)?;
    crate::interchange::load_gltf(&model, clip)
}
pub fn write(scene: &Scene, path: &Path) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let model = dir.path().join("rig.glb");
    crate::export::glb(scene, &model)?;
    let result = dir.path().join("rig.fbx");
    convert(dir.path(), &model, &result, scene.fps, scene.end)?;
    fs::copy(result, path)?;
    Ok(())
}
