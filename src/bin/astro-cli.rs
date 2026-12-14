use anyhow::{Context, Result, ensure};
use astro3d::{
    Scene, export, interchange,
    mesh::Mesh,
    render::{Options, Renderer},
};
use serde_json::json;
use std::{env, fs, path::Path};
#[path = "astro-cli/mcp.rs"]
mod mcp;

const HELP: &str = r#"Astro3D   /   CLI
  astro-cli demo cena.astro
  astro-cli import entrada.obj|forma|glb|gltf|fbx|rbxm|rbxmx cena.astro [clipe=0]
  astro-cli rig r15|r6 cena.astro
  astro-cli apply cena.astro clipe.glb|gltf|fbx|astro|rbxm|rbxmx saida.astro [clipe=0]
  astro-cli inspect cena.astro
  astro-cli render cena.astro imagem.png [quadro] [largura altura]
  astro-cli sequence cena.astro pasta [largura altura]
  astro-cli export cena.astro cena.glb|gltf|fbx|rbxm|rbxmx|pose.obj|loop.gif [quadro]
  astro-cli export cena.astro video.mp4 [largura altura]
  astro-cli mcp pasta-de-saida

Use - no lugar do projeto de entrada para ler JSON via stdin."#;

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str).context(HELP);
    let num = |i: usize, default: usize| -> Result<usize> {
        Ok(if let Some(s) = args.get(i) {
            s.parse().context("Número inválido")?
        } else {
            default
        })
    };
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    match cmd {
        "help" | "-h" | "--help" => {
            println!("{HELP}");
            return Ok(());
        }
        "demo" => return Scene::demo().save(Path::new(arg(1)?)),
        "mcp" => return mcp::serve(Path::new(arg(1)?)),
        "rig" => return astro3d::roblox::template(arg(1)?)?.save(Path::new(arg(2)?)),
        "apply" => {
            let mut scene = Scene::load(Path::new(arg(1)?))?;
            interchange::apply_clip(Path::new(arg(2)?), &mut scene, num(4, 0)?)?;
            return scene.save(Path::new(arg(3)?));
        }
        "import" => {
            return interchange::open(Path::new(arg(1)?), num(3, 0)?)?.save(Path::new(arg(2)?));
        }
        _ => {}
    }
    let scene = if arg(1)? == "-" {
        serde_json::from_reader(std::io::stdin())?
    } else {
        Scene::load(Path::new(arg(1)?))?
    };
    scene.validate()?;
    if cmd == "inspect" {
        let objects:Vec<_>=scene.objects.iter().map(|o|{
            let m=Mesh::generate(o);
            json!({"object":o.name,"shape":o.shape,"joint":o.joint,"parent":o.parent,"skin":o.skin.as_ref().map(|s|&s.joints),"keys":o.keys.keys().collect::<Vec<_>>(),"vertices":m.vertices.len(),"triangles":m.faces.len(),"local_bounds":(!m.vertices.is_empty()).then(||m.bounds()),"visible":!o.hidden})
        }).collect();
        println!(
            "{}",
            serde_json::to_string_pretty(
                &json!({"fps":scene.fps,"end":scene.end,"objects":objects})
            )?
        );
        return Ok(());
    }
    let out = Path::new(arg(2)?);
    if cmd == "export" && interchange::extension(out) == "mp4" {
        ensure!(
            matches!(args.len(), 3 | 5),
            "Informe largura e altura juntas ou use o padrão 1920 × 1080"
        );
        return export::mp4(&scene, out, num(3, 1920)?, num(4, 1080)?, |_| true);
    }
    let seq = cmd == "sequence";
    let index = if seq { 3 } else { 4 };
    let frame = if seq { 0 } else { num(3, 0)? };
    ensure!(frame <= scene.end as usize, "Quadro fora do intervalo");
    match cmd {
        "export" => match out.extension().and_then(|s| s.to_str()) {
            Some("glb" | "gltf" | "fbx" | "rbxm" | "rbxmx") => interchange::write(&scene, out),
            Some("obj") => export::obj(&scene, frame as f32, out),
            Some("gif") => export::animated_gif(&scene, out, |_| true),
            _ => anyhow::bail!("Use .glb, .gltf, .fbx, .rbxm, .rbxmx, .obj, .gif ou .mp4"),
        },
        "render" | "sequence" => {
            let (w, h) = (num(index, 1280)?, num(index + 1, 720)?);
            ensure!(
                (16..=4096).contains(&w) && (16..=4096).contains(&h) && w * h <= 8_400_000,
                "Resolução inválida"
            );
            let mut renderer = Renderer::default();
            if seq {
                fs::create_dir_all(out)?;
                for f in 0..scene.end {
                    let file = out.join(format!("{f:05}.png"));
                    ensure!(!file.exists(), "Arquivo existente {}", file.display());
                    renderer
                        .render(&scene, f as f32, Options::output(w, h))
                        .save(&file)?;
                }
                Ok(())
            } else {
                renderer
                    .render(&scene, frame as f32, Options::output(w, h))
                    .save(out)
            }
        }
        _ => anyhow::bail!(HELP),
    }
}
