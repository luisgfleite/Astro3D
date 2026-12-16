# Astro3D

**[Baixar para Windows x64](https://github.com/luisgfleite/Astro3D/releases/download/v0.6.0/Astro3D-0.6.0-windows-x64.zip)** · [Versão v0.6.0](https://github.com/luisgfleite/Astro3D/releases/tag/v0.6.0) · [Read in English](README.md)

Astro3D é um editor 3D feito em Rust com interface monocromática. Monte um modelo com primitivas, edite as formas no visor e anime objetos e personagens com esqueleto na linha do tempo. Você pode usar o aplicativo, automatizar o fluxo pelo terminal ou conectar um agente via MCP.

![Astro3D com a escultura cromada da cena Orbital, o painel de propriedades e a linha do tempo](docs/editor.png)

## Comece no Windows

1. Baixe e extraia o ZIP. Ele inclui o editor, a CLI, cenas editáveis, um GLB com esqueleto e uma animação para Roblox. O pacote é portátil para Windows x64 e roda sem instalar Rust.
2. Abra **astro3d.exe**. A cena **Orbital** já vem carregada. Pressione **Espaço** para assistir à animação de cinco segundos.
3. Arraste com o botão direito para orbitar, use **Shift + botão direito** para deslocar a vista e gire a roda do mouse para aproximar ou afastar. Clique no visor ou no painel **Cena** para selecionar um objeto.
4. Use **Arquivo → Abrir…** para explorar [turn.astro](examples/turn.astro), um exemplo simples de giro, ou [orbital.astro](examples/orbital.astro), o projeto completo da demonstração.

## Anime a câmera

Abra [camera.astro](examples/camera.astro) e pressione **Espaço**. Durante cinco segundos a câmera se aproxima do planeta, passa por cima dos anéis e recua. Arraste os losangos da faixa **Câmera** para mudar o ritmo.

1. No seu projeto, enquadre a cena no quadro 0 e escolha **Adicionar → Câmera da cena**. Também dá para pressionar **C** e gravar a primeira chave com **I**.
2. Vá a outro quadro e arraste com o botão direito para orbitar. Use **Shift + botão direito** para deslocar o alvo e a roda para aproximar ou afastar. A câmera grava os ajustes no quadro atual.
3. No painel **Câmera**, ajuste o campo de visão, o giro lateral e a projeção. Escolha **Suave** para acelerar e desacelerar, **Linear** para variar os valores uniformemente ou **Constante** para fazer cortes. **Shift+I** apaga a chave atual. **Ctrl+Z** desfaz.
4. Pressione **C** para editar objetos na vista livre. Volte com **C** e escolha **Usar vista livre** se quiser gravar aquele ângulo. A prévia 16:9 corresponde ao formato do MP4 do editor.

A cena tem uma faixa de câmera. PNG, GIF e MP4 usam o enquadramento do quadro renderizado e a proporção da saída. GLB e glTF incluem posição e rotação animadas com a projeção inicial. O Astro3D recupera as mudanças de lente pelos dados extras do arquivo. Veja a [skill de desenvolvimento 3D](skills/astro3d/SKILL.md) para trabalhar com a CLI e o MCP.

## Anime uma piscada

Abra [mika.astro](examples/mika.astro) e pressione **Espaço**. A gata pisca no quadro 15 e inclina a cabeça. Selecione **Olhos** em **Cena** para editar a expressão.

1. Em **Render**, ative **Cel shading** e **Contornos** de forma independente. Escolha de 2 a 6 tons e linhas de 1 a 5 px.
2. Selecione uma malha ou primitiva. Em **Propriedades**, clique na amostra de cor ou em **Textura…** para abrir um PNG ou JPEG. O editor usa as coordenadas UV importadas ou gera uma projeção quando necessário. Ao salvar o projeto, a imagem fica incorporada.
3. Em **Morph targets**, arraste **Piscar** para gravar a expressão no quadro atual. **Gravar pesos** cria uma chave com os valores atuais. **Zerar** grava os pesos em zero. Arraste os losangos para ajustar o tempo da piscada. **Apagar chave** remove apenas a chave de expressão.
4. Para criar um alvo, selecione uma malha importada e clique em **Adicionar alvo…**. Escolha um OBJ, GLB, glTF ou projeto Astro com uma única malha compatível, com os mesmos índices de triângulos e ordem de vértices. Também é possível abrir um GLB ou glTF com alvos e pesos já animados.

PNG, GIF e MP4 usam o estilo de renderização da cena. GLB e glTF levam cor base, texturas, UVs, alvos e sua animação. O Astro3D guarda o estilo nos dados extras do glTF. Outros visualizadores aplicam seus próprios shaders.

## Anime um rig

![Astro3D com a hierarquia de ossos e a animação de um R15 acenando](docs/rig.png)

1. Em **Arquivo → Abrir…**, escolha [reed.glb](examples/reed.glb) para testar três ossos com pesos compartilhados ou [wave.astro](examples/wave.astro) para editar um aceno de dois segundos em R15. **Arquivo → Importar…** adiciona o arquivo à cena atual e converte as chaves para o FPS da cena.
2. Pressione **B** para mostrar ou ocultar os ossos. Clique numa junta no visor ou selecione o osso em **Cena**. Escolha um quadro, pressione **R**, depois **X**, **Y** ou **Z**, e arraste. Cada alteração de pose cria uma chave automaticamente. A seta em **Pose local** restaura a pose de repouso no quadro atual.
3. Pressione **Espaço** para assistir e **Ctrl+S** para salvar um projeto editável `.astro`. Em **Exportar → Cena e rig**, gere um GLB com o esqueleto, a malha, os pesos e a animação.
4. Para usar o movimento em outra cópia do mesmo rig, escolha **Rig → Aplicar animação ao rig…**. A ação substitui as chaves dos ossos e mantém a geometria de destino. Os nomes, a hierarquia e as poses locais de repouso precisam corresponder. **Ctrl+Z** desfaz a troca. Se o arquivo tiver vários clipes, ajuste **Rig → Índice do clipe** antes de abrir ou aplicar a animação. O primeiro clipe é 0.

### Copie e espelhe poses

Selecione um osso e escolha o alcance em **Propriedades** ou **Rig → Poses**. **Rig inteiro** inclui todos os ossos, **Osso** usa só a junta selecionada e **Ramo** inclui também seus descendentes.

| Ação | Atalho |
| --- | --- |
| Copiar a pose no quadro atual | **Alt+C** |
| Colar no quadro escolhido | **Alt+V** |
| Colar no lado oposto | **Alt+Shift+V** |
| Espelhar a pose atual e manter a cópia anterior | **Alt+M** |

Experimente em [wave.astro](examples/wave.astro). No quadro 0, selecione `RightUpperArm`, escolha **Ramo** e pressione **Alt+C**. Vá ao quadro 30 e pressione **Alt+Shift+V**. O braço, o antebraço e a mão esquerdos recebem a pose espelhada. **Ctrl+Z** desfaz a operação inteira.

O espelhamento inverte o eixo X do rig a partir da pose de repouso. Use nomes únicos e pares como `LeftHand` e `RightHand`, `arm.L` e `arm.R` ou `wing_L` e `wing_R`. Ossos sem indicação de lado são espelhados no próprio lugar. Se faltar o par de um osso lateral, a operação é cancelada sem alterar a cena.

### Roblox Studio

Comece em **Arquivo → Novo projeto** e escolha **Rig → Adicionar Roblox R15** ou **R6**. Também dá para abrir um rig salvo pelo Studio em `.rbxm` ou `.rbxmx`. O visor representa as partes com caixas nas dimensões do modelo e usa os pivôs de Motor6D ou AnimationConstraint. Um KeyframeSequence avulso de R6 ou R15 abre no rig integrado. Para juntas personalizadas, abra primeiro o modelo e aplique o clipe.

Escolha **Exportar → Animação Roblox**. O arquivo contém um KeyframeSequence com a hierarquia de poses. No Studio, clique com o botão direito na pasta **AnimSaves** do rig correspondente e escolha **Insert From File**. Se a pasta ainda não existir, salve uma animação pelo Animation Editor para criá-la. Acesse **⋯ → Load → Astro3D** para ver o clipe e publique pelo Studio para obter o ID da animação. Consulte o [guia de importação do Roblox](https://create.roblox.com/docs/education/build-it-play-it-island-of-move/sharing-animations).

### Comandos para rigs

```powershell
$cli = ".\astro-cli.exe"
& $cli import examples/reed.glb reed.astro
& $cli export reed.astro reed.gltf
& $cli rig r15 rig.astro
& $cli export examples/wave.astro wave.rbxm
& $cli apply rig.astro wave.rbxm animated.astro
& $cli export animated.astro animated.glb
```

## Modele e anime seu primeiro cubo

1. Abra **Arquivo → Novo projeto** e escolha **Adicionar → Cubo**.
2. Com o cubo selecionado no quadro **0**, pressione **I** para gravar a primeira pose.
3. Clique no quadro **120** na régua. Em **Propriedades → Transformação → Rotação**, clique no valor de **Y**, digite `360` e confirme com **Enter**. Assim que o objeto tem uma chave, mudar sua transformação em outro quadro grava uma nova chave ali.
4. Pressione **Espaço** para reproduzir. Arraste os losangos para mudar o tempo das poses. Em **Propriedades → Animação**, experimente **Linear**, **Suave** e **Constante**.
5. Pressione **Ctrl+S** para salvar o projeto editável `.astro`. No menu **Exportar**, escolha **Vídeo 1920 × 1080 .mp4** para compartilhar a animação ou **Cena e rig .glb** para levar a cena 3D a outro programa.

Para mudar o formato do cubo, pressione **E** e arraste uma face na vertical. A extrusão converte a primitiva em malha e preserva as chaves de transformação. Use **Ctrl+Z** para desfazer.

### Controles no visor

![Anéis de rotação, setas de posição e cubos de escala em um objeto selecionado](docs/transform.png)

Selecione um objeto ou osso e pressione **Q** para ver os três controles juntos. Arraste as **setas** para mover, os **anéis** para girar e os **cubinhos** para mudar a escala. Só as pontas têm cor. Vermelho indica X, verde indica Y e azul indica Z. Passe o cursor sobre o controle para identificar o eixo local ou segure **Shift** durante o arraste para ajustes finos. Use **G**, **R** ou **S** para isolar cada ferramenta.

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
| **GLB / glTF 2.0** | Importar e exportar malhas trianguladas, esqueletos, pesos e um clipe selecionado. A exportação incorpora os dados no arquivo |
| **FBX** | Importar e exportar com o Blender em segundo plano. Testado no Blender 5.2. Se necessário, defina `ASTRO3D_BLENDER` com o caminho do executável |
| **RBXM / RBXMX** | Abrir rig ou KeyframeSequence e exportar animação para um rig compatível |
| **MP4** | Exportar vídeo H.264 em Full HD com o FPS do projeto e sem áudio |
| **GIF** | Exportar um loop de 800 × 500, com até 100 quadros por segundo |
| **PNG** | Exportar uma imagem de 1920 × 1080 pelo editor ou escolher a resolução na CLI |
| **OBJ** | Importar uma malha ou exportar a pose atual |
| **FORMA** | Importar geometria de um script pela CLI opcional do Sculta |

### Exporte um MP4

Escolha **Exportar → Vídeo 1920 × 1080 .mp4**, selecione a pasta e salve. O Astro3D inclui o codificador H.264. A exportação usa os quadros de 0 até o anterior a **Fim**. Com **Fim** em 120 e 24 fps, o vídeo dura 5 segundos. **Cancelar** preserva o arquivo anterior.

Na CLI, informe largura e altura após o nome do MP4 para mudar a resolução. Use dimensões pares de 16 × 16 até 3840 × 2160 ou 2160 × 3840.

## Linha de comando

Execute no PowerShell, dentro da pasta extraída do ZIP. Se você compilou o código, use `".\target\release\astro-cli.exe"` em `$cli`.

```powershell
$cli = ".\astro-cli.exe"
& $cli inspect examples/orbital.astro
& $cli render examples/orbital.astro quadro.png 30 1280 720
& $cli export examples/orbital.astro orbital.glb
& $cli export examples/orbital.astro orbital.gif
& $cli sequence examples/orbital.astro quadros 960 640
& $cli export examples/orbital.astro orbital.mp4
& $cli export examples/wave.astro aceno.mp4 1280 720
```

Execute `& $cli --help` para ver todos os comandos. [turn.astro](examples/turn.astro) mostra como escrever uma cena em JSON. O eixo Y aponta para cima, as rotações dos objetos usam graus e a câmera usa radianos para órbita, inclinação e giro, com o campo de visão vertical em graus. Cada chave guarda uma pose completa. Campos omitidos assumem posição e rotação zero e escala unitária.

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

## Limites da versão 0.6

O editor trabalha com rigs prontos. Aceita até quatro influências por vértice, escalas positivas e um clipe ativo por vez, amostrado nos quadros da cena. Mantenha os buffers locais do glTF na pasta do modelo. O renderizador usa cor base RGB opaca com repetição de UVs. Restrições, controles de cinemática inversa, pintura de pesos e adaptação automática entre esqueletos diferentes ficam fora desta versão.

A exportação para Roblox gera poses de um rig por arquivo e não aceita escala animada. Use GLB ou FBX para transferir a geometria. Guarde o original para conservar curvas editáveis, marcadores e outros dados específicos da ferramenta de origem.

[Relatar um problema](https://github.com/luisgfleite/Astro3D/issues/new) · [Histórico de versões](https://github.com/luisgfleite/Astro3D/releases)
