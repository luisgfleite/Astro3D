# Astro3D

**[Download for Windows x64](https://github.com/luisgfleite/Astro3D/releases/download/v0.4.0/Astro3D-0.4.0-windows-x64.zip)** · [Release v0.4.0](https://github.com/luisgfleite/Astro3D/releases/tag/v0.4.0) · [Leia em português](README.pt-BR.md)

Astro3D is a monochrome 3D editor written in Rust. Build a model from primitives, edit it in the viewport, then animate objects or pose a skinned character on the timeline. Use the desktop editor, run the same workflow from the command line, or connect an agent through MCP.

![Astro3D displaying the chrome Orbital sculpture, object properties and keyframe timeline](docs/editor.png)

## Get started on Windows

1. Download and extract the ZIP. It includes the editor, the CLI, editable scenes, a skinned GLB and a Roblox animation. The Windows x64 build is portable and runs without installing Rust.
2. Run **astro3d.exe**. The **Orbital** scene opens by default. Press **Space** to play the five-second loop.
3. Right-drag to orbit, **Shift + right-drag** to pan, and scroll to zoom. Click an object in the viewport or the **Cena** panel to select it.
4. Use **Arquivo → Abrir…** (File → Open) to open [turn.astro](examples/turn.astro), a simple one-turn animation. Open [orbital.astro](examples/orbital.astro) to inspect the full demo project.

The desktop interface in v0.4 is in Brazilian Portuguese. This guide includes the menu labels you’ll see on screen.

## Animate a rig

![Astro3D editing the joint hierarchy and animation of a waving R15 rig](docs/rig.png)

1. Choose **Arquivo → Abrir…** and open [reed.glb](examples/reed.glb) for a three-bone model with blended weights, or [wave.astro](examples/wave.astro) for a two-second R15 wave. **Arquivo → Importar…** merges the file into the current scene and converts its keys to the scene frame rate.
2. Press **B** to toggle bones. Click a joint in the viewport or select it under **Cena**. Scrub to a frame, press **R**, then **X**, **Y** or **Z**, and drag. Changes to a joint automatically create a key. The reset arrow under **Pose local** restores the bind pose at the current frame.
3. Press **Space** to preview. Use **Ctrl+S** to save an editable `.astro` project. Choose **Exportar → Cena e rig** for a GLB containing the skeleton, mesh, weights and animation.
4. To reuse motion on another copy of the same rig, choose **Rig → Aplicar animação ao rig…**. This replaces bone tracks and keeps the target geometry. The joint names, hierarchy and local rest transforms must match. Undo with **Ctrl+Z**. For files with multiple clips, set **Rig → Índice do clipe** before opening or applying the file. The first clip is 0.

### Copy and mirror poses

Select a joint and choose a scope under **Propriedades** or **Rig → Poses**. **Rig inteiro** captures the whole rig, **Osso** captures the selected joint and **Ramo** also includes its descendants.

| Action | Shortcut |
| --- | --- |
| Copy the pose at the current frame | **Alt+C** |
| Paste at the chosen frame | **Alt+V** |
| Paste on the opposite side | **Alt+Shift+V** |
| Mirror the current pose and keep your previous copy | **Alt+M** |

Try it in [wave.astro](examples/wave.astro). At frame 0, select `RightUpperArm`, choose **Ramo** and press **Alt+C**. Go to frame 30 and press **Alt+Shift+V**. The left upper arm, forearm and hand now have keys for the mirrored pose. **Ctrl+Z** undoes the whole operation.

Mirroring flips the rig’s X axis relative to the rest pose. Use unique bone names and pairs such as `LeftHand` and `RightHand`, `arm.L` and `arm.R` or `wing_L` and `wing_R`. Bones without a side marker mirror onto themselves. If a named counterpart is missing, the scene stays unchanged.

### Roblox Studio

Start with **Arquivo → Novo projeto**, then **Rig → Adicionar Roblox R15** or **R6**. You can also open a single rig saved from Studio as `.rbxm` or `.rbxmx`. The viewport uses size-matched boxes and the rig's Motor6D or AnimationConstraint pivots. A standalone R6 or R15 KeyframeSequence opens on a built-in rig. For custom joints, open the model first and apply its clip.

Choose **Exportar → Animação Roblox**. The file holds a KeyframeSequence with nested poses. In Studio, right-click the matching rig's **AnimSaves** folder and select **Insert From File**. If the folder is missing, save an animation in the Animation Editor first. Use **⋯ → Load → Astro3D** to preview the clip and publish it in Studio to get an animation ID. See [Roblox's import guide](https://create.roblox.com/docs/education/build-it-play-it-island-of-move/sharing-animations).

### Rig commands

```powershell
$cli = ".\astro-cli.exe"
& $cli import examples/reed.glb reed.astro
& $cli export reed.astro reed.gltf
& $cli rig r15 rig.astro
& $cli export examples/wave.astro wave.rbxm
& $cli apply rig.astro wave.rbxm animated.astro
& $cli export animated.astro animated.glb
```

## Model and animate your first cube

1. Choose **Arquivo → Novo projeto** (File → New Project), then **Adicionar → Cubo** (Add → Cube).
2. With the cube selected at frame **0**, press **I** to insert the first keyframe.
3. Click frame **120** on the timeline ruler. In **Propriedades → Transformação → Rotação** (Properties → Transform → Rotation), click the **Y** value, enter `360`, and press **Enter**. Once an object has a keyframe, editing its transform at another frame creates a new keyframe there.
4. Press **Space** to play. Drag the diamond markers to retime the motion. Under **Propriedades → Animação**, choose **Linear**, **Suave** (Smooth), or **Constante** (Step).
5. Press **Ctrl+S** to save the editable `.astro` project. Open **Exportar** (Export) and choose **Vídeo 1920 × 1080 .mp4** to share the animation or **Cena e rig .glb** to transfer the 3D scene.

To shape the cube, press **E** and drag a face vertically. Extrusion converts the primitive into a mesh and preserves its transform keyframes. Press **Ctrl+Z** to undo.

### Viewport controls

![Rotation rings, position arrows and scale cubes on a selected object](docs/transform.png)

Select an object or bone and press **Q** for all three controls. Drag the **arrows** to move, the **rings** to rotate and the **small cubes** to scale. Only the tips have color. Red marks X, green marks Y and blue marks Z. Hover to identify the local axis or hold **Shift** while dragging for finer control. Use **G**, **R** or **S** to isolate each tool.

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
| **GLB / glTF 2.0** | Import and export triangle meshes, skeletons, weights and a selected clip. Export embeds buffers |
| **FBX** | Import and export through a separate background Blender process. Tested with Blender 5.2. Set `ASTRO3D_BLENDER` to the executable path if needed |
| **RBXM / RBXMX** | Open a rig or a KeyframeSequence and export animation for a matching rig |
| **MP4** | Export silent Full HD H.264 video at the project frame rate |
| **GIF** | Export an 800 × 500 loop at up to 100 fps |
| **PNG** | Export a 1920 × 1080 still from the editor, or choose a resolution in the CLI |
| **OBJ** | Import mesh geometry or export the current pose |
| **FORMA** | Import geometry from a script through the optional Sculta CLI |

MP4, GIF and PNG use the editor camera and studio lighting. A GLB viewer supplies its own camera and lighting.

### Export an MP4

Choose **Exportar → Vídeo 1920 × 1080 .mp4**, pick a destination and save. Astro3D includes the H.264 encoder. Export starts at frame 0 and stops just before **Fim** (End). At 24 fps, an end frame of 120 gives you 5 seconds of video. **Cancelar** preserves the previous file.

To change the resolution in the CLI, pass width and height after the MP4 filename. Use even dimensions from 16 × 16 up to 3840 × 2160 or 2160 × 3840.

## Command line

Run these PowerShell commands from the extracted ZIP folder. For a source build, set `$cli` to `".\target\release\astro-cli.exe"`.

```powershell
$cli = ".\astro-cli.exe"
& $cli inspect examples/orbital.astro
& $cli render examples/orbital.astro frame.png 30 1280 720
& $cli export examples/orbital.astro orbital.glb
& $cli export examples/orbital.astro orbital.gif
& $cli sequence examples/orbital.astro frames 960 640
& $cli export examples/orbital.astro orbital.mp4
& $cli export examples/wave.astro wave.mp4 1280 720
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

## Limits in 0.4

The editor works with existing rigs. It supports up to four weights per vertex, positive scales and one active clip sampled on the frame grid. Use local glTF buffers in the model folder. Imported materials use monochrome shading. Texture maps, morph targets, constraints, IK controls, weight painting and automatic retargeting are outside this release.

Roblox export samples one rig per file. Animated scaling is unsupported. Use GLB or FBX to transfer geometry. Keep the original project for editable curves, markers and other source-specific data.

[Report an issue](https://github.com/luisgfleite/Astro3D/issues/new) · [Release history](https://github.com/luisgfleite/Astro3D/releases)
