# Astro3D

Editor 3D monocromático em Rust para modelar objetos, criar animações por quadros-chave e exportar cenas. O desktop, a CLI e o servidor MCP usam a mesma geometria e o mesmo avaliador de animação.

![Editor Astro3D com a cena Orbital](docs/editor.png)

## Primeira animação

No Windows, abra `astro3d.exe`. Pressione **Espaço** para reproduzir a cena Orbital. Ela tem cinco segundos a 24 fps. Para começar do zero, escolha **Arquivo → Novo projeto**.

1. Escolha **Adicionar → Cubo**. No quadro 0, pressione **I** para gravar a primeira pose.
2. Clique no quadro 120 na régua. Em **Transformação → Rotação**, clique no valor de Y, digite `360` e confirme. Um objeto com pelo menos uma chave grava as novas poses automaticamente.
3. Pressione **Espaço**. Mude a interpolação em **Propriedades → Animação** para comparar o movimento linear, suave e constante.
4. Arraste os losangos para ajustar o tempo. Use **Ctrl+S** para salvar o projeto e **Exportar** para obter um GLB animado ou GIF.

O botão circular da linha do tempo permite gravar também a primeira chave ao editar. O losango insere ou exclui a chave no quadro atual. Para reduzir a duração, mova ou remova primeiro as chaves que ficariam fora do intervalo.

## Modelagem

- Adicione cubo, esfera, cilindro, cone, toro, nó ou plano. Ajuste a geometria, a tonalidade e o brilho metálico no painel direito.
- Selecione um objeto no visor ou na lista. Escolha uma ferramenta e arraste no visor. Os eixos podem ser fixados pelo teclado ou pelas alças do controle.
- Pressione **E** e arraste uma face na vertical para extrudar a região plana conectada. O editor converte a forma paramétrica em malha e mantém as chaves de transformação. Use **Ctrl+Z** para recuperar os parâmetros originais.
- Clique em **Perspectiva** para alternar a projeção. Clique num eixo do indicador para alinhar a câmera. Segure Ctrl para ver o lado oposto.
- Os botões no topo do visor alternam grade, sombreamento sólido, fosco e aramado. O ícone de olho oculta o objeto também na exportação.

| Ação | Controle |
| --- | --- |
| Orbitar, deslocar e aproximar | Botão direito ou central, Shift + arraste, roda |
| Enquadrar seleção ou cena | F ou Home |
| Selecionar, mover, girar, escalar | Q, G, R, S |
| Extrudar face | E + arraste vertical |
| Fixar ou soltar eixo | X, Y, Z |
| Duplicar ou excluir objeto | Ctrl+D ou Delete |
| Inserir ou excluir chave | I ou Shift+I |
| Avançar ou voltar um quadro | Setas direita ou esquerda |
| Reproduzir ou pausar | Espaço |
| Desfazer ou refazer | Ctrl+Z ou Ctrl+Y |

## Arquivos

| Formato | Uso |
| --- | --- |
| `.astro` | Projeto JSON editável com câmera, objetos, malhas e chaves |
| `.glb` | Cena glTF 2.0 com materiais e animação de transformação amostrada por quadro |
| `.obj` | Importação de malha ou exportação da pose atual com normais |
| `.forma` | Importação opcional de um script local via Sculta v0.4.6 |
| `.png` | Imagem monocromática sem os controles do editor |
| `.gif` | Animação de 800 × 500 em repetição, até 100 fps |

A câmera do editor e a iluminação de estúdio são usadas na renderização de imagens. Um visualizador de GLB usa a própria câmera e iluminação. GIF e sequências de PNG usam o intervalo de 0 até o quadro final exclusivo. O GLB inclui a pose final para fechar o ciclo.

## Compilação

Use Rust estável e, no Windows, as ferramentas de build C++ do Visual Studio. Esta versão foi validada em Windows x64. A janela usa eframe/egui com OpenGL. O rasterizador 3D roda na CPU.

```powershell
cargo build --release --locked
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
.\target\release\astro3d.exe
```

## CLI e cenas declarativas

A cena [turn.astro](examples/turn.astro) mostra uma volta completa com duas chaves. [orbital.astro](examples/orbital.astro) inclui vários objetos. Y aponta para cima. As rotações dos objetos usam graus e ordem YXZ. Os ângulos da câmera usam radianos. Cada chave guarda uma pose completa. Valores ausentes assumem posição e rotação zero e escala unitária.

```powershell
$cli = ".\target\release\astro-cli.exe"
& $cli demo orbital.astro
& $cli inspect orbital.astro
& $cli render orbital.astro quadro.png 30 1280 720
& $cli export orbital.astro orbital.glb
& $cli export orbital.astro quadro.obj 30
& $cli export orbital.astro orbital.gif
& $cli sequence orbital.astro renders 960 640
```

Para ler um projeto JSON pela entrada padrão, use `-` no lugar do caminho do projeto. Para converter a sequência do exemplo em vídeo com FFmpeg, rode `ffmpeg -framerate 24 -i renders/%05d.png -c:v libx264 -pix_fmt yuv420p orbital.mp4`.

## Agentes por MCP

Inicie o servidor local por stdio com `astro-cli mcp PASTA_DE_SAIDA`. Exemplo para clientes que aceitam configuração JSON, ajustando os caminhos locais.

```json
{
  "mcpServers": {
    "astro3d": {
      "command": "D:\\Astro3D\\target\\release\\astro-cli.exe",
      "args": ["mcp", "D:\\Astro3D\\output"]
    }
  }
}
```

As duas ferramentas recebem `scene` como objeto JSON e `frame` como inteiro opcional. A ferramenta `astro_preview` valida a cena e devolve a pose, a contagem de triângulos e a prévia PNG em memória. A ferramenta `astro_build` também grava `scene.astro`, `scene.glb` e `preview.png` em uma nova subpasta. O serviço aceita até 64 objetos, 64 segmentos por forma e 3.600 quadros. Ele usa o [protocolo MCP 2025-06-18](https://modelcontextprotocol.io/specification/2025-06-18/basic/lifecycle).

## Integração opcional com Sculta

O fluxo programável tem como referência o [Sculta](https://github.com/wrong-nebula/sculta). O projeto usa um motor próprio. Para importar um arquivo `.forma`, o Astro3D chama a CLI externa da [tag v0.4.6](https://github.com/wrong-nebula/sculta/releases/tag/v0.4.6), chamada `forma` nessa versão. A CLI avalia o script e gera um OBJ temporário. Apenas abra scripts de procedência conhecida.

Com o executável `forma` no PATH ou com a variável `ASTRO3D_FORMA` apontando para ele, use **Arquivo → Importar** ou o comando abaixo. A malha fica incorporada ao projeto.

```powershell
$env:ASTRO3D_FORMA = "C:\caminho\para\forma.exe"
.\target\release\astro-cli.exe import examples/flange.forma flange.astro
.\target\release\astro3d.exe flange.astro
```

## Escopo da versão 0.1

A animação atua sobre posição, rotação e escala de objetos independentes. A edição de malha inclui extrusão de faces. Rigging esquelético, escultura por pincéis, animação de vértices, texturas e importação de GLB ainda não estão implementados. A extrusão não corrige autointerseções. Cenas muito densas podem reduzir a taxa de atualização da prévia.
