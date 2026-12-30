<p align="center">
  <img src="docs/assets/icone_512.png" alt="Icone Voxel-ID" width="112" />
</p>

<h1 align="center">Voxel-ID</h1>

<p align="center">
  <strong>Estudio leve de modelagem 3D em voxel, animacao por quadros-chave e renderizacao PBR escrito em Rust para Windows, Linux, Web e Android Tablets.</strong>
</p>

<p align="center">
  <a href="https://edvan.org/projetos/voxel-id/"><strong>Pagina do Projeto</strong></a>
  ·
  <a href="https://edvan.org/projetos/voxel-id/app/"><strong>Abrir Demo Web ao Vivo</strong></a>
  ·
  <a href="https://github.com/Edvan-Pinheiro/Voxel-ID/releases/tag/v1.0.0"><strong>Download v1.0.0</strong></a>
</p>

<p align="center">
  <img src="docs/assets/banner_hero_1600x900.png" alt="Banner Voxel-ID" width="100%" />
</p>

---

## Visao Geral

O **Voxel-ID** e um editor completo de arte em voxel e animacao esquelética construido em **Rust** sobre `wgpu` e `egui`. O foco do projeto e entregar uma ferramenta rapida, leve e pratica no uso diario, rodando nativamente em desktop (Windows e Linux), diretamente no navegador via WebAssembly (WebGPU com fallback automatico para WebGL2) e em tablets Android totalmente offline.

### Destaques Tecnicos

- **Motor 3D rapido em Rust (`vxid-mesh` + `vxid-render`)**: construcao de malha com *greedy meshing*, remocao de faces ocultas (*face culling*), oclusao de ambiente por vertice e atualizacao incremental apenas quando a cena muda.
- **Tres ambientes integrados**:
  - **Modelar**: pinceis de Voxel, Linha, Caixa, Esfera, Circulo, Face e Preencher; selecao em caixa, varinha magica e por cor; espelhamento nos eixos X, Y e Z; redimensionamento de volume, geradores procedurais e paleta editavel.
  - **Animar**: hierarquia de ossos (rig), criacao de partes a partir da selecao, **Auto-Rig**, linha do tempo com quadros-chave, curvas, clipes multiplos e modelos de exemplo prontos (como o **Bot-01**).
  - **Render**: visualizacao PBR de estudio em tempo real, controle de iluminacao solar, modo turntable 360 graus e exportacao direta para `.png` e sprite-sheet.
- **Interface adaptativa**: layout completo de estudio em monitores desktop e tablets em paisagem, com barra superior reorganizada e gavetas inferiores em telas compactas (celular).
- **Multi-idioma integrado**: suporte a Portugues (PT-BR) e Ingles (EN) com troca instantanea na barra superior.

---

## Plataformas e Downloads (v1.0.0)

Todos os pacotes oficiais com verificacao **SHA-256** estao disponiveis na [Release v1.0.0](https://github.com/Edvan-Pinheiro/Voxel-ID/releases/tag/v1.0.0):

| Plataforma | Arquivo na Release | Requisitos e Destaques |
| :--- | :--- | :--- |
| **Windows (x86_64)** | `Voxel-ID-Windows-x86_64.zip` (`voxel-id.exe`) | Executavel nativo portatil (9,8 MB), DirectX 12 / Vulkan / OpenGL, sem instalador obrigatorio. |
| **Linux (x86_64)** | `Voxel-ID-Linux-x86_64.tar.gz` | Binario nativo x86_64 com icone e atalho `.desktop`, suporte a Wayland e X11. |
| **Web (WASM)** | `Voxel-ID-Web-WASM.zip` | Pacote estatico pronto para hospedar em qualquer subpasta (`public_url = "./"`). Teste ao vivo em [edvan.org/projetos/voxel-id/app/](https://edvan.org/projetos/voxel-id/app/). |
| **Android Tablets** | `Voxel-ID-Tablet.apk` | APK assinado de 3,5 MB otimizado para tablets em modo paisagem imersivo, 100% offline (sem permissao de internet), suporte a toque e caneta, salvar e abrir arquivos via Storage Access Framework (SAF), zero Google Play Services e `dependenciesInfo` desativado. |

---

## Capturas Reais do Projeto

### Desktop — Ambiente Modelar
![Desktop Modelar](docs/prints/01_desktop_modelar.png)

### Desktop — Ambiente Animar (Rig e Linha do Tempo com Bot-01)
![Desktop Animar Bot-01](docs/prints/02_desktop_animar_bot01.png)

### Desktop — Ambiente Render PBR
![Desktop Render PBR](docs/prints/03_desktop_render_pbr.png)

### Android Tablet — Paisagem Imersiva (1280x800, 100% Offline, 66 FPS)
![Android Tablet](docs/prints/05_android_tablet.png)

### Web Mobile — Layout Responsivo com Gavetas Inferiores
<p align="center">
  <img src="docs/prints/04_mobile_responsivo.png" alt="Mobile Responsivo" width="340" />
</p>

---

## Formatos Suportados

| Formato | Extensao | Importar | Exportar | Uso Principal |
| :--- | :---: | :---: | :---: | :--- |
| Projeto Voxel-ID | `.vxid` | Sim | Sim | Projeto completo com voxels, paleta, ossos, clipes e quadros-chave |
| MagicaVoxel | `.vox` | Sim | Sim | Intercambio direto com modelos e paletas voxel |
| glTF Binario | `.glb` | Nao | Sim | Motores 3D modernos (Godot, Unity, Unreal, Blender, Web) |
| glTF Texto | `.gltf` | Nao | Sim | Cena 3D inspecionavel em JSON com geometria embutida |
| OpenUSD ASCII | `.usda` | Nao | Sim | Pipelines USD e visualizacao 3D multiplataforma |
| Wavefront OBJ | `.obj` | Sim | Sim | Malha 3D universal com materiais |
| Stanford PLY | `.ply` | Sim | Sim | Malha com cores por vertice |
| Imagem PNG | `.png` | Sim (Paleta) | Sim (Render e Sprite-Sheet) | Capturas de estudio PBR, sprite-sheets de animacao e paletas de cores |

---

## Controles e Atalhos

### Camera e Edicao (Mouse, Toque e Caneta)

- **Botao esquerdo / Toque simples / Caneta**: aplica a ferramenta ativa (Adicionar, Apagar, Pintar, Conta-gotas, Selecao).
- **Botao direito / Arrasto com dois dedos**: orbita a camera 3D.
- **Shift + Botao direito / Botao do meio**: desloca (pan) a camera.
- **Roda do mouse / Pinca**: aproxima ou afasta o zoom.

### Atalhos de Teclado

| Atalho | Acao |
| :--- | :--- |
| `Ctrl+N` | Novo projeto (cubo padrao) |
| `Ctrl+O` | Abrir projeto `.vxid` |
| `Ctrl+S` / `Ctrl+Shift+S` | Salvar / Salvar como |
| `Ctrl+Z` / `Ctrl+Y` | Desfazer / Refazer |
| `Ctrl+X` / `Ctrl+C` / `Ctrl+V` | Recortar / Copiar / Colar voxels selecionados |
| `Ctrl+A` / `Ctrl+D` / `Ctrl+I` | Selecionar tudo / Limpar selecao / Inverter selecao |
| `Espaco` | Reproduzir ou pausar animacao |
| `I` / `Del` | Inserir ou remover quadro-chave / apagar selecao |
| `F` | Enquadrar todo o modelo na camera |
| `5` | Alternar camera Perspectiva / Ortografica |
| `0` / `1` / `3` / `7` | Vistas Isometrica, Frontal, Direita e Topo (`Ctrl` para lados opostos) |

---

## Arquitetura do Workspace Rust

```text
apps/
  voxel-id/             Entrada principal (Desktop Windows/Linux e Web WASM)
  voxel-id-android/     Aplicativo Android para Tablets (Kotlin, 100% offline, SAF)
crates/
  vxid-core/            Estrutura de voxels, paleta, selecao, historico e eventos
  vxid-anim/            Esqueleto (rig), curvas, clipes, grupos e reprodutor
  vxid-doc/             Documento agregado e comandos desfaziveis
  vxid-tools/           Pinceis, operacoes de volume e geradores
  vxid-mesh/            Greedy mesher otimizado com oclusao de ambiente
  vxid-render/          Renderizador wgpu (WebGPU / WebGL2 / Vulkan / DX12)
  vxid-io/              Importacao e exportacao (.vxid, .vox, .glb, .gltf, .usda, .obj, .ply, .png)
  vxid-i18n/            Localizacao PT-BR e EN
  vxid-widgets/         Tema escuro, icones vetoriais e controles responsivos
  vxid-ui/              Interface completa em egui, paineis, viewport e ponte de arquivos
```

---

## Como Compilar a Partir do Codigo-Fonte

Recomendamos executar compilacoes com prioridade ociosa (`nice -n 19 ionice -c 3`) e `CARGO_BUILD_JOBS=2` para manter o computador leve durante o build:

```bash
# 1. Versao Web (WASM + WebGPU/WebGL2)
cd apps/voxel-id
CARGO_BUILD_JOBS=2 nice -n 19 ionice -c 3 trunk build --release --public-url ./

# 2. Linux nativo (x86_64)
cd ../..
CARGO_BUILD_JOBS=2 nice -n 19 ionice -c 3 cargo build --release -p voxel-id --bin voxel-id

# 3. Windows nativo a partir do Linux (requer target x86_64-pc-windows-gnu e mingw-w64)
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
WINDRES=x86_64-w64-mingw32-windres \
CARGO_BUILD_JOBS=2 nice -n 19 ionice -c 3 cargo build --release --target x86_64-pc-windows-gnu -p voxel-id --bin voxel-id

# 4. Android Tablet APK (copie o dist web para apps/voxel-id-android/app/src/main/assets/web/)
cd apps/voxel-id-android
nice -n 19 ionice -c 3 ./gradlew assembleRelease --no-daemon --max-workers=2
```

Ou utilize o script unificado `./scripts/build_all.sh`.

---

## Licenca

Distribuido sob licenca dupla **MIT** ou **Apache-2.0**. Consulte [LICENSE-MIT](LICENSE-MIT) e [LICENSE-APACHE](LICENSE-APACHE).
