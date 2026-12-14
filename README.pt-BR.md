# Astro3D

**[Baixar para Windows x64](https://github.com/luisgfleite/Astro3D/releases/download/v0.1.0/Astro3D-0.1.0-windows-x64.zip)** · [Versão v0.1.0](https://github.com/luisgfleite/Astro3D/releases/tag/v0.1.0) · [Read in English](README.md)

Astro3D é um editor 3D monocromático feito em Rust. Monte um modelo com primitivas, edite as formas no visor e anime posição, rotação e escala na linha do tempo. Você pode usar o aplicativo, automatizar o fluxo pelo terminal ou conectar um agente via MCP.

![Astro3D com a escultura cromada da cena Orbital, o painel de propriedades e a linha do tempo](docs/editor.png)

## Comece no Windows

1. Baixe e extraia o ZIP. Ele inclui o editor, a CLI, duas cenas editáveis e um GLB animado. O pacote é portátil para Windows x64 e roda sem instalar Rust.
2. Abra **astro3d.exe**. A cena **Orbital** já vem carregada. Pressione **Espaço** para assistir à animação de cinco segundos.
3. Arraste com o botão direito para orbitar, use **Shift + botão direito** para deslocar a vista e gire a roda do mouse para aproximar ou afastar. Clique no visor ou no painel **Cena** para selecionar um objeto.
4. Use **Arquivo → Abrir…** para explorar [turn.astro](examples/turn.astro), um exemplo simples de giro, ou [orbital.astro](examples/orbital.astro), o projeto completo da demonstração.

## Modele e anime seu primeiro cubo

1. Abra **Arquivo → Novo projeto** e escolha **Adicionar → Cubo**.
2. Com o cubo selecionado no quadro **0**, pressione **I** para gravar a primeira pose.
3. Clique no quadro **120** na régua. Em **Propriedades → Transformação → Rotação**, clique no valor de **Y**, digite `360` e confirme com **Enter**. Assim que o objeto tem uma chave, mudar sua transformação em outro quadro grava uma nova chave ali.
4. Pressione **Espaço** para reproduzir. Arraste os losangos para mudar o tempo das poses. Em **Propriedades → Animação**, experimente **Linear**, **Suave** e **Constante**.
5. Pressione **Ctrl+S** para salvar o projeto editável `.astro`. No menu **Exportar**, escolha **Cena animada .glb** para levar a cena 3D a outro programa ou **Animação .gif** para compartilhar o movimento em loop.

Para mudar o formato do cubo, pressione **E** e arraste uma face na vertical. A extrusão converte a primitiva em malha e preserva as chaves de transformação. Use **Ctrl+Z** para desfazer.

| Ação | Atalho ou controle |
| --- | --- |
| Orbitar, deslocar e aproximar | Arraste com o botão direito ou central, Shift + arraste, roda |
| Enquadrar seleção ou cena | **F** ou **Home** |
| Selecionar, mover, girar e escalar | **Q**, **G**, **R**, **S** |
| Fixar ou soltar um eixo | **X**, **Y**, **Z** |
| Extrudar uma face | **E**, depois arraste na vertical |
| Duplicar ou excluir | **Ctrl+D** ou **Delete** |
| Inserir ou excluir uma chave | **I** ou **Shift+I** |
| Avançar ou voltar um quadro | **←** ou **→** |
| Reproduzir ou pausar | **Espaço** |
| Desfazer ou refazer | **Ctrl+Z** ou **Ctrl+Y** |

## Projetos e exportações

| Formato | Para que serve |
| --- | --- |
| **ASTRO** | Salvar um projeto JSON editável com objetos, malhas, câmera e chaves |
| **GLB** | Exportar geometria 3D, materiais e animações de posição, rotação e escala |
| **GIF** | Exportar um loop de 800 × 500, com até 100 quadros por segundo |
| **PNG** | Exportar uma imagem de 1920 × 1080 pelo editor ou escolher a resolução na CLI |
| **OBJ** | Importar uma malha ou exportar a pose atual |
| **FORMA** | Importar geometria de um script pela CLI opcional do Sculta |

GIF e PNG usam a câmera do editor e a iluminação de estúdio. Um visualizador de GLB usa a própria câmera e iluminação. Para gerar vídeo, renderize uma sequência de PNG pela CLI e converta com FFmpeg.

## Linha de comando

Execute no PowerShell, dentro da pasta extraída do ZIP. Se você compilou o código, use `".\target\release\astro-cli.exe"` em `$cli`.

```powershell
$cli = ".\astro-cli.exe"
& $cli inspect examples/orbital.astro
& $cli render examples/orbital.astro quadro.png 30 1280 720
& $cli export examples/orbital.astro orbital.glb
& $cli export examples/orbital.astro orbital.gif
& $cli sequence examples/orbital.astro quadros 960 640
ffmpeg -framerate 24 -i quadros/%05d.png -c:v libx264 -pix_fmt yuv420p orbital.mp4
```

Execute `& $cli --help` para ver todos os comandos. [turn.astro](examples/turn.astro) mostra como escrever uma cena em JSON. O eixo Y aponta para cima, as rotações dos objetos usam graus e os ângulos da câmera usam radianos. Cada chave guarda uma pose completa. Campos omitidos assumem posição e rotação zero e escala unitária.

### Conecte um cliente MCP

Configure o cliente com o caminho absoluto de `astro-cli.exe` como comando. Passe `mcp` e o caminho absoluto da pasta de saída como argumentos. O servidor se comunica por stdio.

- `astro_preview` recebe um objeto `scene` e um `frame` opcional e devolve as poses dos objetos e uma prévia PNG.
- `astro_build` recebe os mesmos dados e também grava `scene.astro`, `scene.glb` e `preview.png` em uma nova subpasta.

### Importe do Sculta

O Astro3D usa um motor de geometria próprio. Para importar um script `.forma`, instale o executável `forma` do [Sculta v0.4.6](https://github.com/wrong-nebula/sculta/releases/tag/v0.4.6). Coloque o executável no PATH ou defina `ASTRO3D_FORMA` com o caminho completo antes de iniciar o Astro3D. Use **Arquivo → Importar…** ou execute `& $cli import examples/flange.forma flange.astro`. A malha gerada fica incorporada ao projeto salvo.

## Compile a partir do código

Instale Rust estável e as ferramentas de build C++ do Visual Studio para Windows. Clone o repositório e execute os comandos no PowerShell.

```powershell
git clone https://github.com/luisgfleite/Astro3D.git
Set-Location Astro3D
cargo build --release --locked
.\target\release\astro3d.exe
```

Use `cargo test --release --locked` para rodar os testes. O aplicativo foi validado no Windows x64. O rasterizador 3D roda na CPU e a janela usa OpenGL.

## Escopo da versão 0.1

O editor anima posição, rotação e escala de objetos independentes. Rigging esquelético, escultura por pincéis, animação de vértices, texturas e importação de GLB estão fora do escopo da v0.1. Extrudar faces em malhas complexas pode gerar autointerseções.

[Relatar um problema](https://github.com/luisgfleite/Astro3D/issues/new) · [Histórico de versões](https://github.com/luisgfleite/Astro3D/releases)
