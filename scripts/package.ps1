$ErrorActionPreference = "Stop"
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) {throw "Falha na compilação"}
    $version = (Get-Content Cargo.toml | Select-String '^version = "([^"]+)"').Matches[0].Groups[1].Value
    $package = "dist/Astro3D-$version-windows-x64"
    New-Item -ItemType Directory -Force -Path "$package/examples", "$package/docs", "$package/skills/astro3d" | Out-Null
    Copy-Item -LiteralPath "target/release/astro3d.exe","target/release/astro-cli.exe","README.md","README.pt-BR.md" -Destination $package
    Copy-Item -LiteralPath "skills/astro3d/SKILL.md" -Destination "$package/skills/astro3d"
    Copy-Item -LiteralPath "docs/editor.png","docs/rig.png","docs/transform.png","docs/VIDEO-LICENSES.txt" -Destination "$package/docs"
    Copy-Item -LiteralPath "examples/flange.forma","examples/turn.astro","examples/orbital.astro","examples/reed.glb","examples/wave.astro","examples/mika.astro","examples/camera.astro" -Destination "$package/examples"
    & "$package/astro-cli.exe" export examples/orbital.astro "$package/examples/orbital.glb"
    if ($LASTEXITCODE -ne 0) {throw "Falha na exportação do GLB"}
    & "$package/astro-cli.exe" export examples/wave.astro "$package/examples/wave.rbxm"
    if ($LASTEXITCODE -ne 0) {throw "Falha na exportação do RBXM"}
    Compress-Archive -LiteralPath "$package/astro3d.exe","$package/astro-cli.exe","$package/README.md","$package/README.pt-BR.md","$package/docs","$package/examples","$package/skills" -DestinationPath "$package.zip" -Force
    Get-FileHash -LiteralPath "$package.zip" -Algorithm SHA256
} finally {
    Pop-Location
}
