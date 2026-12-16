---
name: astro3d
description: Desenvolver o editor 3D Astro3D em Rust ou criar, animar, importar, renderizar e validar projetos .astro pelo editor, CLI ou MCP. Use em tarefas do Astro3D com câmeras, rigs, morph targets, materiais e exportação.
---

# Astro3D

Consulte o README da versão em uso e o código local antes de escolher formatos ou atalhos. No repositório, mantenha esta skill atualizada quando implementar recursos. Inclua o caminho pela interface, os dados relevantes e um teste que demonstre o resultado.

## Montar e animar cenas

- Em `src/scene.rs`, `Scene` usa Y para cima, FPS inteiro e chaves em quadros. A pose de objeto usa posição, rotação em graus e escala positiva. Salve em `.astro` para manter a edição. Ao adicionar campos, defina padrões que abram projetos anteriores.
- Escolha uma silhueta legível e confira o pivô antes de criar chaves. Anime antecipação, ação e acomodação com espaçamento adequado. Use `step` para segurar poses, `linear` para velocidade constante e `smooth` para suavizar o início e o fim. A reprodução e o vídeo usam o intervalo de 0 até o quadro anterior a `end`.
- Para rigs, preserve a hierarquia, os pesos e a pose de repouso. Aplique os deltas dos morph targets antes da deformação por ossos. Confira a piscada da cena `examples/mika.astro` nos quadros 0 e 15. Em `examples/wave.astro`, use **Rig → Poses** para copiar um ramo e colar no lado oposto. O espelho usa o eixo X do rig e nomes como LeftHand e RightHand. Roblox recebe poses em RBXM ou RBXMX. Use GLB para malha, esqueleto e animação de expressões.
- O menu **Render** oferece cel shading de 2 a 6 tons e contornos de 1 a 5 px. Em **Propriedades**, escolha a cor e uma textura de cor base PNG ou JPEG. Use os UVs do modelo para controlar a projeção. O renderizador usa RGB opaco. Preserve os caminhos em cinza e RGB e a correspondência de um ID por pixel para a seleção.

## Dirigir a câmera

- **C** alterna entre a câmera da cena e a vista livre de edição. **I** grava o enquadramento, **Shift+I** apaga a chave e os losangos da faixa **Câmera** mudam o tempo. Ajustar a câmera grava no quadro atual. **Usar vista livre** copia o ângulo de edição. Use a vista livre para inspecionar a malha e a prévia 16:9 para avaliar a composição do MP4.
- Em JSON, `camera` define a vista livre. `camera_keys` mapeia quadros para câmeras completas e `camera_curve` aceita `smooth`, `linear` e `step`. Use `target` em coordenadas globais, `distance` em unidades da cena, `yaw`, `pitch` e `roll` em radianos, `fov` vertical em graus e `ortho` para projeção ortográfica. Para uma volta completa, some 2π ao yaw. Para um corte, use interpolação constante. Em perspectiva, mover a câmera muda a paralaxe e variar o campo de visão muda o zoom.
- Use `Scene::camera_at` no render de cada quadro. A vista livre usa `Renderer::render_view`. GLB e glTF levam translação e rotação da câmera e a projeção inicial. Os extras do Astro3D guardam as chaves completas da lente. Confira a composição na proporção final, inclusive para GIF de 800 × 500.
- Use `examples/camera.astro` para verificar órbita com geometria estática. Compare 0, 60 e 119 e reabra o GLB para conferir o movimento e a lente. Confira também uma cena anterior sem faixa de câmera.

## Verificar o resultado

Use os binários do pacote ou de `target/release`. Execute a partir da raiz do repositório em PowerShell e ajuste os caminhos conforme o projeto.

```powershell
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
.\target\release\astro-cli.exe render examples/camera.astro target/shot.png 60 960 540
.\target\release\astro-cli.exe export examples/camera.astro target/shot.mp4 960 540
.\target\release\astro-cli.exe export examples/camera.astro target/shot.glb
.\target\release\astro-cli.exe import target/shot.glb target/roundtrip.astro
```

Use `astro_preview` para conferir um quadro pelo MCP. Use `astro_build` para gerar uma pasta de projeto quando solicitado. Inspecione os quadros relevantes e valide duração, orientação, hierarquia e chaves conforme o formato. Ao alterar a interface, teste o atalho e os controles visuais pelo mesmo fluxo de um usuário.
