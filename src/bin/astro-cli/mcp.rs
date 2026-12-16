use anyhow::{Context, Result, ensure};
use astro3d::{
    Scene, export,
    render::{Options, Renderer},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead, Write},
    path::Path,
};

fn tools() -> Value {
    let schema = json!({
        "type":"object",
        "properties":{
            "scene":{
                "type":"object","required":["objects"],
                "description":"Astro3D scene. Y up. fps=24, end=120. Camera optional: {target:[0,1.55,0],yaw:0.34,pitch:0.29,roll:0,distance:8.8,fov:40,ortho:false}. Angles in radians except vertical fov in degrees. camera_keys maps frame strings to complete cameras. camera_curve is linear, smooth or step. Object fields: name, shape (cube, sphere, plane, cone, cylinder, torus, knot), pose, keys (map frame string to full pose), curve (linear, smooth, step), tone and metal (0..1), thickness, twist, taper, segments. Each pose has position [x,y,z], rotation [x,y,z] in degrees and scale [x,y,z]. Defaults are zero and unit scale. When animated, keys override pose. For a turn use keys 0 and 120 with Y rotations 0 and 360.",
                "properties":{"objects":{"type":"array","items":{"type":"object"}},"fps":{"type":"integer"},"end":{"type":"integer"},"camera":{"type":"object"},"camera_keys":{"type":"object"},"camera_curve":{"enum":["smooth","linear","step"]}}
            },
            "frame":{"type":"integer","minimum":0,"default":0}
        },
        "required":["scene"],"additionalProperties":false
    });
    json!({"tools":[
        {"name":"astro_preview","description":"Validate a scene, inspect the pose of each object and render a PNG without writing files.","inputSchema":schema,"annotations":{"readOnlyHint":true}},
        {"name":"astro_build","description":"Create a new folder in the configured output directory with the editable .astro project, animated .glb, and preview.png. Returns the path and preview.","inputSchema":schema,"annotations":{"destructiveHint":false,"openWorldHint":false}}
    ]})
}

fn call(root: &Path, name: &str, mut args: Value) -> Result<Value> {
    let scene: Scene =
        serde_json::from_value(args["scene"].take()).context("Invalid Astro3D scene")?;
    scene.validate()?;
    ensure!(
        !scene.objects.is_empty() && scene.objects.len() <= 64 && scene.end <= 3600,
        "MCP accepts 1–64 objects and up to 3600 frames"
    );
    ensure!(
        scene.objects.iter().all(|o| o.segments <= 64),
        "MCP accepts up to 64 segments per object"
    );
    let frame = match args.get("frame") {
        None => 0,
        Some(v) => v.as_u64().context("Expected an integer frame")?,
    };
    ensure!(frame <= scene.end as u64, "Frame out of range");
    let mut renderer = Renderer::default();
    let image = renderer.render(&scene, frame as f32, Options::output(720, 480));
    let mut png = Vec::new();
    image.write_png(&mut png)?;
    let mut report = json!({"frame":frame,"camera":scene.camera_at(frame as f32),"fps":scene.fps,"end":scene.end,"triangles":renderer.stats().1,
        "objects":scene.objects.iter().map(|obj|json!({"name":obj.name,"shape":obj.shape,"pose":obj.at(frame as f32),"visible":!obj.hidden})).collect::<Vec<_>>()});
    if name == "astro_build" {
        // Never take input or output paths from a tool argument.
        let dir = tempfile::Builder::new().prefix("astro-").tempdir_in(root)?;
        scene.save(&dir.path().join("scene.astro"))?;
        export::glb(&scene, &dir.path().join("scene.glb"))?;
        fs::write(dir.path().join("preview.png"), &png)?;
        report["directory"] = json!(dir.keep());
    }
    Ok(
        json!({"content":[{"type":"text","text":report.to_string()},{"type":"image","mimeType":"image/png","data":STANDARD.encode(png)}]}),
    )
}
fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn dispatch(root: &Path, mut req: Value) -> Option<Value> {
    if req["jsonrpc"] != "2.0" || !req["method"].is_string() {
        return Some(error(Value::Null, -32600, "Invalid request"));
    }
    let id = req.get("id")?.clone();
    let result = match req["method"].as_str()? {
        "initialize" => {
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"astro3d","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => tools(),
        "tools/call" => {
            let args = req["params"]["arguments"].take();
            match req["params"]["name"].as_str(){
                Some(name @ ("astro_build"|"astro_preview"))=>call(root,name,args).unwrap_or_else(|e|json!({"isError":true,"content":[{"type":"text","text":format!("{e:#}")}]})),
                _=>return Some(error(id,-32602,"Unknown tool"))
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn serve(root: &Path) -> Result<()> {
    fs::create_dir_all(root)?;
    let root = std::path::absolute(root)?;
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let response = match serde_json::from_str(&line) {
            Ok(req) => dispatch(&root, req),
            Err(_) => Some(error(Value::Null, -32700, "Parse error")),
        };
        if let Some(reply) = response {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}
