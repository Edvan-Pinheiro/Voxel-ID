<p align="center">
  <img src="./docs/assets/banner_hero_1600x900.png" alt="Voxel-ID Banner Oficial" width="100%" />
</p>

<p align="center">
  <img src="./docs/assets/icone_512.png" alt="Icone Voxel-ID" width="96" />
</p>

# Voxel-ID

<p align="left">
  <img src="https://img.shields.io/badge/Canvas%202D-HiDPI%20480x480-0088FF?style=flat-square" alt="Canvas 2D HiDPI 480x480" />
  <img src="https://img.shields.io/badge/Hash-FNV--1a%2032--bit-22D3EE?style=flat-square" alt="Hash FNV-1a 32-bit" />
  <img src="https://img.shields.io/badge/Web%20Modules-ES%20JavaScript-0D1117?style=flat-square" alt="JavaScript ES Modules" />
  <img src="https://img.shields.io/badge/Licenca-MIT-0D1117?style=flat-square" alt="Licenca MIT" />
  <a href="https://edvan.org/projetos/voxel-id/" target="_blank" rel="noopener noreferrer"><img src="https://img.shields.io/badge/Projeto-edvan.org-0088FF?style=flat-square" alt="Pagina do projeto em edvan.org" /></a>
</p>

Gerador deterministico de identidade visual em matriz 7x7 simetrica usando **Canvas 2D HiDPI** (`480x480` minimo), **hash FNV-1a 32-bit** e **ES Modules** sem dependencias externas, integrado ao palco 3D interativo em WebGL (Three.js `InstancedMesh`) disponivel na vitrine principal de [edvan.org](https://edvan.org/#palco-3d).

---

## O que este repositorio entrega

- **Matriz Simetrica 7x7 Alinhada a Pixel (`src/voxel-id-demo.js`):** calcula blocos com hash FNV-1a 32-bit a partir de qualquer nome ou identificador (`Edvan` como padrao) sobre grade inteira centralizada (`24x24px` logicos, 3 cores puras sem borrado de subpixel).
- **Paletas Azul e Mono com Estado Visivel:** alterna em um clique entre azul eletrico (`#0088FF` / `#4DA8FF`) e monocromatico (`#FFFFFF` / `#94A3B8`), com `aria-pressed` e linha de status `aria-live="polite"`.
- **Espelhamento Vertical de Eixo e Atalho `Escape`:** inverte o padrao no eixo Y via botao (`Espelhar: Off` / `On`) e restaura a semente padrao `Edvan` pressionando `Escape` no campo de texto.
- **Exportacao PNG HiDPI (`480x480` minimo):** gera e baixa diretamente `voxel-id-<semente>.png` via link temporario anexado ao DOM, mantendo alta nitidez mesmo em telas 1x.
- **Utilitarios Zero-Dependencia (`src/app-utils.js`):** criacao segura de nos DOM (`el`), barramento de eventos (`emitAppEvent`, `emitSfx`), sanitizacao de links (`safeHref`) e calibracao HiDPI (`setupHiDPICanvas`).

---

## Palco 3D Interativo e Links Oficiais

- **Palco 3D WebGL ao vivo (`Three.js InstancedMesh`):** [https://edvan.org/#palco-3d](https://edvan.org/#palco-3d) (seletor **Voxel-ID** com modos Montar, Explodir e Onda KF, pintura em raycast, Simetria X e camera orbital).
- **Pagina do Projeto:** [https://edvan.org/projetos/voxel-id/](https://edvan.org/projetos/voxel-id/)
- **GitLab Oficial:** [https://gitlab.com/edvan.org](https://gitlab.com/edvan.org)
- **GitHub:** [https://github.com/Edvan-Pinheiro/Voxel-ID](https://github.com/Edvan-Pinheiro/Voxel-ID)

---

## Capturas Reais (Gerador 2D e Palco 3D WebGL)

| Gerador Standalone Inicial (`1440x900`) | Palco 3D WebGL Montado (`edvan.org`) |
| :---: | :---: |
| ![Voxel-ID Editor Standalone Inicial](./docs/prints/01_editor_inicial.png) | ![Voxel-ID Modelo 3D Construido](./docs/prints/02_modelo_3d_construido.png) |

| Palco 3D em Modo Explodir e Simetria X | Gerador Responsivo Mobile (`390x844`) |
| :---: | :---: |
| ![Voxel-ID Ferramentas e Animacao 3D](./docs/prints/03_animacao_ou_ferramentas.png) | ![Voxel-ID Mobile 390x844](./docs/prints/04_mobile.png) |

---

## Estrutura do Repositorio

```text
Voxel-ID/
├── docs/
│   ├── assets/
│   │   ├── banner_hero_1600x900.png
│   │   ├── icone_512.png
│   │   ├── promo_1x1.png
│   │   └── promo_9x16.png
│   └── prints/
│       ├── 01_editor_inicial.png
│       ├── 02_modelo_3d_construido.png
│       ├── 03_animacao_ou_ferramentas.png
│       └── 04_mobile.png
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

2. Sirva os arquivos com um servidor HTTP estatico (necessario para ES Modules):

```bash
python3 -m http.server 8000
```

3. Abra `http://localhost:8000` no navegador para gerar, espelhar e baixar identidades visuais Voxel-ID em PNG.

---

## Licenca

Distribuido sob a licenca **MIT**. Consulte [LICENSE](./LICENSE) para detalhes completos.

Desenvolvido por **[Edvan Pinheiro](https://edvan.org)** | [oi.edvan.org](https://oi.edvan.org) | [contato@edvan.org](mailto:contato@edvan.org)
