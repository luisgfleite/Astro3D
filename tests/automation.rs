use astro3d::{Scene, export};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn gif_timing_and_cancellation() {
    let mut scene = Scene::demo();
    scene.end = 6;
    for o in &mut scene.objects {
        o.keys.clear();
    }
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loop.gif");
    export::animated_gif(&scene, &path, |_| true).unwrap();
    let mut reader = gif::DecodeOptions::new()
        .read_info(File::open(&path).unwrap())
        .unwrap();
    let (mut count, mut delay) = (0, 0);
    while let Some(frame) = reader.read_next_frame().unwrap() {
        count += 1;
        delay += frame.delay;
    }
    assert_eq!((count, delay), (6, 25));
    let bytes = fs::read(&path).unwrap();
    assert!(export::animated_gif(&scene, &path, |_| false).is_err());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn mp4_preserves_timing_and_an_existing_file_on_cancel() -> anyhow::Result<()> {
    let scene = Scene {
        fps: 24,
        end: 6,
        objects: vec![astro3d::Object::default()],
        ..Default::default()
    };
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("vídeo de teste.mp4");
    export::mp4(&scene, &path, 160, 90, |_| true)?;
    let bytes = fs::read(&path)?;
    let video = mp4::Mp4Reader::read_header(std::io::Cursor::new(&bytes), bytes.len() as u64)?;
    let track = &video.tracks()[&1];
    assert_eq!((track.width(), track.height()), (160, 90));
    assert_eq!(track.sample_count(), 6);
    assert_eq!(track.duration(), std::time::Duration::from_millis(250));
    assert_eq!(track.sequence_parameter_set()?[0] & 31, 7);
    assert_eq!(track.picture_parameter_set()?[0] & 31, 8);
    assert!(export::mp4(&scene, &path, 160, 90, |progress| progress < 0.5).is_err());
    assert!(export::mp4(&scene, &path, 161, 90, |_| true).is_err());
    assert_eq!(fs::read(&path)?, bytes);
    assert_eq!(fs::read_dir(folder.path())?.count(), 1);
    Ok(())
}

#[test]
fn mcp_end_to_end() {
    let root = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_astro-cli"))
        .arg("mcp")
        .arg(root.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let scene = json!({"objects":[{"shape":"cube","name":"Bot","keys":{"0":{},"120":{"rotation":[0,360,0]}}}]});
    for req in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"astro_preview","arguments":{"scene":scene,"frame":60}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"astro_build","arguments":{"scene":scene}}}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"astro_build","arguments":{"scene":scene,"frame":121}}}),
    ] {
        writeln!(stdin, "{req}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(replies.len(), 5);
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "astro3d");
    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), 2);
    let report: Value =
        serde_json::from_str(replies[2]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(report["objects"][0]["pose"]["rotation"][1], 180.0);
    assert_eq!(replies[3]["result"]["content"][1]["mimeType"], "image/png");
    assert_eq!(replies[4]["result"]["isError"], true);
    let dirs: Vec<_> = fs::read_dir(root.path()).unwrap().collect();
    assert_eq!(dirs.len(), 1);
    let dir = dirs[0].as_ref().unwrap().path();
    assert!(dir.join("preview.png").exists());
    Scene::load(&dir.join("scene.astro")).unwrap();
    gltf::Gltf::open(dir.join("scene.glb")).unwrap();
}
