<p align="center">
  <img src="./docs/assets/banner_hero_1600x900.png" alt="Voxel-ID Banner Oficial" width="100%" />
</p>

<p align="center">
  <img src="./docs/assets/icone_512.png" alt="Icone Voxel-ID" width="96" />
</p>

# Voxel-ID

<p align="left">
  <img src="https://img.shields.io/badge/Core-Rust%20%7C%20WASM%20%7C%20WebGPU-A855F7?style=flat-square" alt="Rust, WASM e WebGPU" />
  <img src="https://img.shields.io/badge/Web%20Demo-JavaScript%20ES%20Modules-22D3EE?style=flat-square" alt="JavaScript ES Modules" />
  <img src="https://img.shields.io/badge/Licenca-MIT-0D1117?style=flat-square" alt="Licenca MIT" />
  <a href="https://edvan.org/projetos/voxel-id/" target="_blank" rel="noopener noreferrer"><img src="https://img.shields.io/badge/Demo-edvan.org-0D1117?style=flat-square" alt="Pagina no edvan.org" /></a>
</p>

Projeto de criacao tridimensional em blocos (voxels) e animacao por keyframes arquitetado em **Rust** para **WebAssembly** (com renderizacao **WebGPU** e fallback **WebGL2**), acompanhado neste repositorio pelo modulo aberto de demonstracao web deterministica em **Canvas 2D HiDPI** (`src/voxel-id-demo.js`) e pagina interativa standalone (`index.html`).

---

## Funcionalidades e Arquitetura

- **Nucleo Voxel 3D e Animacao por Keyframes (`edvan.org/projetos/voxel-id/`):** editor em grade tridimensional com modos de montagem, cores, simetria, vistas ortogonais e linha do tempo.
- **Gerador Deterministico HiDPI (`src/voxel-id-demo.js`):** calcula uma matriz simetrica 7x7 por hash FNV-1a sobre qualquer texto de entrada, renderizando avatares em alta densidade (`setupHiDPICanvas`) com alternancia de paleta, espelhamento vertical e exportacao direta para PNG.
- **Utilitarios Zero-Dependencia (`src/app-utils.js`):** criacao segura de DOM (`el`), barramento de eventos (`emitAppEvent`, `emitSfx`), validacao de URLs (`safeHref`) e suporte a `prefers-reduced-motion`.
- **Execucao Standalone Pronta (`index.html`):** interface escura em `#050608` sem dependencias externas para testar os modulos de `src/` diretamente em servidor estatico local.

---

## Capturas Reais (Desktop e Mobile)

| Palco Voxel 3D Interativo (`edvan.org/projetos/voxel-id/`) | Gerador HiDPI Standalone do Repositorio (Desktop) |
| :---: | :---: |
| ![Voxel-ID Palco 3D Interativo](./docs/assets/prints/desktop_1.png) | ![Voxel-ID Gerador Standalone Desktop](./docs/assets/prints/desktop_2.png) |

| Gerador HiDPI Responsivo (`390x844` Mobile) |
| :---: |
| ![Voxel-ID Gerador Mobile](./docs/assets/prints/mobile_1.png) |

---

## Stack Tecnica e Estrutura

| Camada | Tecnologias |
| :--- | :--- |
| **Motor de Producao** | Rust, Cargo, Trunk, WebAssembly (`voxel_id_app.wasm`), WebGPU com fallback WebGL2 |
| **Modulo Web Aberto** | JavaScript ES Modules (`src/voxel-id-demo.js`, `src/app-utils.js`), Canvas 2D HiDPI |
| **Interface Standalone** | HTML5 e CSS3 em tema escuro (`index.html`), 100% livre de dependencias externas |

```text
Voxel-ID/
├── docs/
│   └── assets/
│       ├── banner_hero_1600x900.png
│       ├── icone_512.png
│       └── prints/
├── src/
│   ├── app-utils.js
│   └── voxel-id-demo.js
├── index.html
├── LICENSE
└── README.md
```

---

## Como Executar Localmente

1. Clone o repositorio:

```bash
git clone https://github.com/Edvan-Pinheiro/Voxel-ID.git
cd Voxel-ID
```

2. Inicie um servidor HTTP local (obrigatorio para carregamento de modulos ES):

```bash
python3 -m http.server 8000
```

3. Acesse `http://localhost:8000` no navegador para usar o gerador interativo diretamente.

---

## Links Oficiais

- **Pagina do Projeto e Palco 3D:** [https://edvan.org/projetos/voxel-id/](https://edvan.org/projetos/voxel-id/)
- **Portfolio Oficial:** [https://edvan.org](https://edvan.org)
- **GitLab Oficial:** [https://gitlab.com/edvan.org](https://gitlab.com/edvan.org)
- **GitHub:** [https://github.com/Edvan-Pinheiro/Voxel-ID](https://github.com/Edvan-Pinheiro/Voxel-ID)

---

## Licenca

Distribuido sob a licenca **MIT**. Consulte o arquivo [LICENSE](./LICENSE) para mais detalhes.

Desenvolvido por **[Edvan Pinheiro](https://edvan.org)** | [oi.edvan.org](https://oi.edvan.org) | [contato@edvan.org](mailto:contato@edvan.org)
