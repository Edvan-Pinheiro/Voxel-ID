/* ==========================================================================
   novo.edvan.org | App: Voxel-ID (Gerador de Identidade Voxel HiDPI)
   Distribuicao limpa de badges sem space-between excessivo.
   ========================================================================== */

import { el, emitAppEvent, emitSfx, setupHiDPICanvas } from './app-utils.js';

function hashStr(str) {
  let h = 2166136261;
  for (let i = 0; i < str.length; i += 1) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

export function mount(root) {
  const ac = new AbortController();
  const { signal } = ac;

  const canvas = el('canvas', {
    role: 'img',
    'aria-label': 'Avatar Voxel-ID gerado em Canvas 2D',
    style: 'border-radius: var(--radius-sm); border: 1px solid rgba(255,255,255,0.16); display: block;',
  });
  const { ctx, width, height } = setupHiDPICanvas(canvas, 240, 240);

  let palette = 'blue';
  let rotated = false;

  const input = el('input', {
    id: 'voxelIdInput',
    type: 'text',
    class: 'input-control mb-3',
    value: 'Edvan',
    maxlength: '32',
    'aria-label': 'Nome ou identificador para gerar Voxel-ID',
    placeholder: 'Digite um nome...',
  });

  const badges = el('div', { class: 'btn-row mb-3', style: 'justify-content: center; gap: 0.5rem;' });
  badges.append(
    el('span', { class: 'tag tag--accent' }, 'Matriz 7x7'),
    el('span', { class: 'tag' }, 'Deterministico'),
    el('span', { class: 'tag' }, 'PNG HiDPI')
  );

  const draw = () => {
    if (!ctx) return;
    const seedBase = hashStr(input.value.trim() || 'Edvan');
    ctx.fillStyle = '#050608';
    ctx.fillRect(0, 0, width, height);

    const grid = 7;
    const pad = 28;
    const cell = (width - pad * 2) / grid;
    const primary = palette === 'blue' ? '#0088FF' : '#FFFFFF';
    const secondary = palette === 'blue' ? '#4DA8FF' : '#94A3B8';

    for (let r = 0; r < grid; r += 1) {
      for (let c = 0; c < Math.ceil(grid / 2); c += 1) {
        const bit = ((seedBase >> ((r * 4 + c) % 24)) & 1) === 1;
        if (!bit) continue;
        const rc = rotated ? grid - 1 - r : r;
        ctx.fillStyle = (r + c) % 2 === 0 ? primary : secondary;
        ctx.fillRect(pad + c * cell, pad + rc * cell, cell - 2, cell - 2);
        const mirrorC = grid - 1 - c;
        if (mirrorC !== c) {
          ctx.fillRect(pad + mirrorC * cell, pad + rc * cell, cell - 2, cell - 2);
        }
      }
    }
  };

  input.addEventListener('input', () => {
    draw();
    emitAppEvent('voxel-id', 'input', input.value);
  }, { signal });

  const row = el('div', { class: 'btn-row mt-3' });
  row.append(
    el('button', {
      type: 'button',
      class: 'btn btn--primary btn--sm',
      style: 'min-width:45px;min-height:45px;',
      onclick: () => {
        palette = palette === 'blue' ? 'mono' : 'blue';
        draw();
        emitSfx('click');
        emitAppEvent('voxel-id', 'palette', palette);
      },
    }, 'Alternar paleta'),
    el('button', {
      type: 'button',
      class: 'btn btn--secondary btn--sm',
      style: 'min-width:45px;min-height:45px;',
      onclick: () => {
        rotated = !rotated;
        draw();
        emitSfx('click');
      },
    }, 'Espelhar eixo'),
    el('button', {
      type: 'button',
      class: 'btn btn--secondary btn--sm',
      style: 'min-width:45px;min-height:45px;',
      onclick: () => {
        const a = document.createElement('a');
        a.download = 'voxel-id.png';
        a.href = canvas.toDataURL('image/png');
        a.click();
        emitSfx('success');
      },
    }, 'Baixar PNG')
  );

  const wrap = el('div', { class: 'app-stage-center' });
  wrap.append(
    el('label', { for: 'voxelIdInput', class: 'field-label' }, 'Identificador do Voxel-ID'),
    input,
    badges,
    canvas,
    row
  );
  root.replaceChildren(wrap);
  draw();

  return () => {
    ac.abort();
    root.replaceChildren();
  };
}
