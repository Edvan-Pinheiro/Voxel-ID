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

function slugifySeed(str) {
  const clean = str
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 24);
  return clean || 'edvan';
}

export function mount(root) {
  const ac = new AbortController();
  const { signal } = ac;

  const canvas = el('canvas', {
    role: 'img',
    'aria-label': 'Avatar Voxel-ID gerado em Canvas 2D',
    style: 'border-radius: var(--radius-sm); border: 1px solid rgba(255,255,255,0.16); display: block;',
  });
  // Garante buffer >= 480x480 mesmo em telas 1x para exportacao HiDPI nitida
  const { ctx, width, height } = setupHiDPICanvas(canvas, 240, 240, 2);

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

  const statusLine = el('p', { class: 'app-status', role: 'status', 'aria-live': 'polite' });

  const getActiveSeed = () => input.value.trim() || 'Edvan';

  const syncUiStatus = (prefix = '') => {
    const seed = getActiveSeed();
    const paletteName = palette === 'blue' ? 'Azul' : 'Mono';
    const mirrorName = rotated ? 'On' : 'Off';
    statusLine.textContent = prefix || `Semente: ${seed} · Paleta ${paletteName} · Espelho ${mirrorName}`;
  };

  const draw = () => {
    if (!ctx) return;
    const seedBase = hashStr(getActiveSeed());
    ctx.fillStyle = '#050608';
    ctx.fillRect(0, 0, width, height);

    // Grade inteira alinhada a pixel (7 * 26 - 2 = 180px centralizados) evita borrado subpixel
    const grid = 7;
    const cell = 26;
    const gap = 2;
    const inner = (grid - 1) * cell + (cell - gap);
    const offset = Math.round((width - inner) / 2);
    const blockSize = cell - gap;
    const primary = palette === 'blue' ? '#0088FF' : '#FFFFFF';
    const secondary = palette === 'blue' ? '#4DA8FF' : '#94A3B8';

    for (let r = 0; r < grid; r += 1) {
      for (let c = 0; c < Math.ceil(grid / 2); c += 1) {
        const bit = ((seedBase >> ((r * 4 + c) % 24)) & 1) === 1;
        if (!bit) continue;
        const rc = rotated ? grid - 1 - r : r;
        ctx.fillStyle = (r + c) % 2 === 0 ? primary : secondary;
        ctx.fillRect(offset + c * cell, offset + rc * cell, blockSize, blockSize);
        const mirrorC = grid - 1 - c;
        if (mirrorC !== c) {
          ctx.fillRect(offset + mirrorC * cell, offset + rc * cell, blockSize, blockSize);
        }
      }
    }
  };

  const paletteBtn = el('button', {
    type: 'button',
    class: 'btn btn--primary btn--sm',
    style: 'min-width:45px;min-height:45px;',
    'aria-pressed': 'false',
    onclick: () => {
      palette = palette === 'blue' ? 'mono' : 'blue';
      paletteBtn.textContent = palette === 'blue' ? 'Paleta: Azul' : 'Paleta: Mono';
      paletteBtn.setAttribute('aria-pressed', String(palette === 'mono'));
      draw();
      syncUiStatus();
      emitSfx('click');
      emitAppEvent('voxel-id', 'palette', palette);
    },
  }, 'Paleta: Azul');

  const mirrorBtn = el('button', {
    type: 'button',
    class: 'btn btn--secondary btn--sm',
    style: 'min-width:45px;min-height:45px;',
    'aria-pressed': 'false',
    onclick: () => {
      rotated = !rotated;
      mirrorBtn.textContent = rotated ? 'Espelhar: On' : 'Espelhar: Off';
      mirrorBtn.setAttribute('aria-pressed', String(rotated));
      draw();
      syncUiStatus();
      emitSfx('click');
      emitAppEvent('voxel-id', 'mirror', rotated);
    },
  }, 'Espelhar: Off');

  const downloadBtn = el('button', {
    type: 'button',
    class: 'btn btn--secondary btn--sm',
    style: 'min-width:45px;min-height:45px;',
    onclick: () => {
      const filename = `voxel-id-${slugifySeed(getActiveSeed())}.png`;
      const a = document.createElement('a');
      a.download = filename;
      a.href = canvas.toDataURL('image/png');
      a.style.display = 'none';
      document.body.append(a);
      a.click();
      a.remove();
      syncUiStatus(`PNG salvo: ${filename}`);
      emitSfx('success');
      emitAppEvent('voxel-id', 'download', filename);
    },
  }, 'Baixar PNG');

  input.addEventListener('input', () => {
    draw();
    syncUiStatus();
    emitAppEvent('voxel-id', 'input', input.value);
  }, { signal });

  input.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && input.value !== 'Edvan') {
      e.preventDefault();
      input.value = 'Edvan';
      draw();
      syncUiStatus('Semente restaurada para Edvan');
      emitAppEvent('voxel-id', 'input', input.value);
    }
  }, { signal });

  const row = el('div', { class: 'btn-row mt-3' });
  row.append(paletteBtn, mirrorBtn, downloadBtn);

  const wrap = el('div', { class: 'app-stage-center' });
  wrap.append(
    el('label', { for: 'voxelIdInput', class: 'field-label' }, 'Identificador do Voxel-ID'),
    input,
    badges,
    canvas,
    row,
    statusLine
  );
  root.replaceChildren(wrap);
  draw();
  syncUiStatus();

  return () => {
    ac.abort();
    root.replaceChildren();
  };
}
