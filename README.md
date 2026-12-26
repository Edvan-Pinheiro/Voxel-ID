# Voxel-ID

<p align="left">
  <img src="https://img.shields.io/badge/Linguagem-JavaScript-0088FF?style=flat-square" alt="Linguagem JavaScript" />
  <img src="https://img.shields.io/badge/Licenca-MIT-0D1117?style=flat-square" alt="Licenca MIT" />
  <img src="https://img.shields.io/badge/Release-v1.0.0-0088FF?style=flat-square" alt="Release v1.0.0" />
  <a href="https://voxel.edvan.zip/" target="_blank" rel="noopener noreferrer"><img src="https://img.shields.io/badge/Demo-Online-0D1117?style=flat-square" alt="Demonstracao ao Vivo" /></a>
</p>

Modulo de demonstracao web do projeto Voxel-ID, aplicacao de criacao tridimensional em blocos (voxels) originalmente arquitetada em Rust, WebAssembly e WebGPU com fallback para WebGL2.

---

## Funcionalidades

- Demonstracao interativa em `src/voxel-id-demo.js` com manipulacao de cena e grade voxel.
- Utilitarios modulares compartilhados em `src/app-utils.js`.
- Interface focada em contraste elevado, precisao de grade e edicao rapida.
- Conectado a versao completa em producao disponivel em `voxel.edvan.zip`.

---

## Tecnologias

| Tecnologia | Papel no Projeto |
| :--- | :--- |
| **JavaScript (ES Modules)** | Modulo de demonstracao (`src/voxel-id-demo.js`) e utilitarios (`src/app-utils.js`) |
| **HTML5 Canvas / WebGL** | Renderizacao interativa de blocos 3D no navegador |
| **Arquitetura Voxel** | Base conceitual ligada ao motor Rust/WASM/WebGPU em producao |

---

## Estrutura do Projeto

```text
Voxel-ID/
├── src/
│   ├── app-utils.js
│   └── voxel-id-demo.js
├── LICENSE
└── README.md
```

---

## Como Executar Localmente

1. Clone o repositorio ou baixe o pacote ZIP da Release `v1.0.0`:

```bash
git clone https://github.com/Edvan-Pinheiro/Voxel-ID.git
cd Voxel-ID
```

2. Importe os modulos em `src/` em uma pagina HTML servida via HTTP local:

```bash
python3 -m http.server 8000
```

3. Consulte os scripts em `src/` para integrar a vitrine ou demonstracao em aplicacoes web.

---

## Demonstracao ao Vivo

- **Aplicacao / Demo:** [https://voxel.edvan.zip/](https://voxel.edvan.zip/)
- **Pagina do Projeto:** [https://edvan.org/projetos/voxel-id/](https://edvan.org/projetos/voxel-id/)
- **Portfolio Oficial:** [edvan.org](https://edvan.org)

---

## Licenca

Distribuido sob a licenca **MIT**. Consulte o arquivo [LICENSE](./LICENSE) para mais detalhes.

---

Desenvolvido por **[Edvan Pinheiro](https://edvan.org)** · [oi.edvan.org](https://oi.edvan.org) · [contato@edvan.org](mailto:contato@edvan.org)
