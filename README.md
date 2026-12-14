# Astro3D

**[Download for Windows x64](https://github.com/luisgfleite/Astro3D/releases/download/v0.1.0/Astro3D-0.1.0-windows-x64.zip)** · [Release v0.1.0](https://github.com/luisgfleite/Astro3D/releases/tag/v0.1.0) · [Leia em português](README.pt-BR.md)

Astro3D is a monochrome 3D editor written in Rust. Build a model from primitives, edit it in the viewport, then animate its position, rotation and scale on a timeline. Use the desktop editor, run the same workflow from the command line, or connect an agent through MCP.

![Astro3D displaying the chrome Orbital sculpture, object properties and keyframe timeline](docs/editor.png)

## Get started on Windows

1. Download and extract the ZIP. It includes the editor, the CLI, two editable scenes and an animated GLB. The Windows x64 build is portable and runs without installing Rust.
2. Run **astro3d.exe**. The **Orbital** scene opens by default. Press **Space** to play the five-second loop.
3. Right-drag to orbit, **Shift + right-drag** to pan, and scroll to zoom. Click an object in the viewport or the **Cena** panel to select it.
4. Use **Arquivo → Abrir…** (File → Open) to open [turn.astro](examples/turn.astro), a simple one-turn animation. Open [orbital.astro](examples/orbital.astro) to inspect the full demo project.

The desktop interface in v0.1 is in Brazilian Portuguese. This guide includes the menu labels you’ll see on screen.

## Model and animate your first cube

1. Choose **Arquivo → Novo projeto** (File → New Project), then **Adicionar → Cubo** (Add → Cube).
2. With the cube selected at frame **0**, press **I** to insert the first keyframe.
3. Click frame **120** on the timeline ruler. In **Propriedades → Transformação → Rotação** (Properties → Transform → Rotation), click the **Y** value, enter `360`, and press **Enter**. Once an object has a keyframe, editing its transform at another frame creates a new keyframe there.
4. Press **Space** to play. Drag the diamond markers to retime the motion. Under **Propriedades → Animação**, choose **Linear**, **Suave** (Smooth), or **Constante** (Step).
5. Press **Ctrl+S** to save the editable `.astro` project. Open **Exportar** (Export) and choose **Cena animada .glb** for a 3D scene or **Animação .gif** for a shareable loop.

To shape the cube, press **E** and drag a face vertically. Extrusion converts the primitive into a mesh and preserves its transform keyframes. Press **Ctrl+Z** to undo.

| Action | Shortcut or control |
| --- | --- |
| Orbit, pan, zoom | Right or middle drag, Shift + drag, scroll wheel |
| Frame selection or scene | **F** or **Home** |
| Select, move, rotate, scale | **Q**, **G**, **R**, **S** |
| Lock or unlock an axis | **X**, **Y**, **Z** |
| Extrude a face | **E**, then drag vertically |
| Duplicate or delete | **Ctrl+D** or **Delete** |
| Insert or remove a keyframe | **I** or **Shift+I** |
| Step one frame | **←** or **→** |
| Play or pause | **Space** |
| Undo or redo | **Ctrl+Z** or **Ctrl+Y** |

## Projects and exports

| Format | Use |
| --- | --- |
| **ASTRO** | Save an editable JSON project with objects, meshes, camera settings and keyframes |
| **GLB** | Export 3D geometry, materials and position, rotation and scale animation |
| **GIF** | Export an 800 × 500 loop at up to 100 fps |
| **PNG** | Export a 1920 × 1080 still from the editor, or choose a resolution in the CLI |
| **OBJ** | Import mesh geometry or export the current pose |
| **FORMA** | Import geometry from a script through the optional Sculta CLI |

The GIF and PNG exports use the editor camera and studio lighting. A GLB viewer supplies its own camera and lighting. For video, render a PNG sequence with the CLI and encode it with FFmpeg.

## Command line

Run these PowerShell commands from the extracted ZIP folder. For a source build, set `$cli` to `".\target\release\astro-cli.exe"`.

```powershell
$cli = ".\astro-cli.exe"
& $cli inspect examples/orbital.astro
& $cli render examples/orbital.astro frame.png 30 1280 720
& $cli export examples/orbital.astro orbital.glb
& $cli export examples/orbital.astro orbital.gif
& $cli sequence examples/orbital.astro frames 960 640
ffmpeg -framerate 24 -i frames/%05d.png -c:v libx264 -pix_fmt yuv420p orbital.mp4
```

Use `& $cli --help` to see every command. [turn.astro](examples/turn.astro) shows how to describe a scene in JSON. The Y axis points up, object rotations use degrees, and camera angles use radians. Keyframes contain complete poses. Omitted values default to zero position, zero rotation and unit scale.

### Connect an MCP client

Set the client’s command to the absolute path of `astro-cli.exe`. Pass `mcp` and the absolute path of an output folder as its arguments. The server communicates over stdio.

- `astro_preview` takes a `scene` object and an optional `frame` and returns object poses and a PNG preview.
- `astro_build` uses the same input and also writes `scene.astro`, `scene.glb` and `preview.png` into a new subfolder.

### Import from Sculta

Astro3D uses its own geometry engine. To use the optional `.forma` workflow, install the `forma` executable from [Sculta v0.4.6](https://github.com/wrong-nebula/sculta/releases/tag/v0.4.6). Put it on your PATH or set `ASTRO3D_FORMA` to its full path before starting Astro3D. Use **Arquivo → Importar…** or run `& $cli import examples/flange.forma flange.astro`. The resulting mesh is embedded in the saved project.

## Build from source

Install stable Rust and the Visual Studio C++ Build Tools for Windows. Clone the repository, then run the following in PowerShell.

```powershell
git clone https://github.com/luisgfleite/Astro3D.git
Set-Location Astro3D
cargo build --release --locked
.\target\release\astro3d.exe
```

Run `cargo test --release --locked` for the test suite. The desktop build was tested on Windows x64. The 3D rasterizer runs on the CPU and the desktop window uses OpenGL.

## Version 0.1 scope

The editor animates independent objects through position, rotation and scale. Skeletal rigging, brush sculpting, vertex animation, textures and GLB import are outside the scope of v0.1. Face extrusion can produce self-intersections on complex meshes.

[Report an issue](https://github.com/luisgfleite/Astro3D/issues/new) · [Release history](https://github.com/luisgfleite/Astro3D/releases)
