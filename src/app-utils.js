/* ==========================================================================
   novo.edvan.org | Utilitários Compartilhados para Apps Interativos
   Zero dependencias externas, 100% CSP-compliant, sem sintese nativa do navegador.
   ========================================================================== */

export function el(tag, attrs = {}, text = '') {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === null) continue;
    if (k === 'class') node.className = v;
    else if (k === 'style' && typeof v === 'string') {
      v.split(';').forEach((decl) => {
        const idx = decl.indexOf(':');
        if (idx > 0) {
          const prop = decl.slice(0, idx).trim();
          const val = decl.slice(idx + 1).trim();
          if (prop && val) node.style.setProperty(prop, val);
        }
      });
    } else if (k.startsWith('on') && typeof v === 'function') node.addEventListener(k.slice(2), v);
    else node.setAttribute(k, String(v));
  }
  if (text !== '') node.textContent = text;
  return node;
}

export function emitAppEvent(app, action, value = null) {
  const detail = { app, action, value };
  if (typeof window !== 'undefined') {
    if (window.EdvanBus && typeof window.EdvanBus.emit === 'function') {
      window.EdvanBus.emit('edvan:app:event', detail);
    } else {
      window.dispatchEvent(new CustomEvent('edvan:app:event', { detail }));
    }
  }
}

export function emitSfx(trigger) {
  const detail = { trigger };
  if (typeof window !== 'undefined') {
    if (window.EdvanBus && typeof window.EdvanBus.emit === 'function') {
      window.EdvanBus.emit('edvan:sfx', detail);
    } else {
      window.dispatchEvent(new CustomEvent('edvan:sfx', { detail }));
    }
  }
}

export function safeHref(url) {
  const raw = String(url || '').trim();
  if (!raw) return '#';
  if (raw.startsWith('/') && !raw.startsWith('//')) return raw;
  try {
    const parsed = new URL(raw);
    if (parsed.protocol === 'http:' || parsed.protocol === 'https:') {
      return parsed.href;
    }
  } catch {}
  return '#';
}

export function prefersReducedMotion() {
  return typeof window !== 'undefined' && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export async function copyToClipboard(text, feedbackEl = null) {
  try {
    await navigator.clipboard.writeText(text);
    if (feedbackEl) feedbackEl.textContent = 'Copiado para a área de transferência.';
    emitSfx('copy');
    if (window.EdvanBus?.emit) window.EdvanBus.emit('edvan:copy:done', { text });
    return true;
  } catch {
    if (feedbackEl) feedbackEl.textContent = 'Selecione e copie manualmente.';
    return false;
  }
}

export function setupHiDPICanvas(canvas, logicalW, logicalH, minDpr = 1) {
  const dpr = Math.max(minDpr, Math.min(window.devicePixelRatio || 1, 2));
  canvas.width = Math.round(logicalW * dpr);
  canvas.height = Math.round(logicalH * dpr);
  canvas.style.width = '100%';
  canvas.style.maxWidth = `${logicalW}px`;
  canvas.style.aspectRatio = `${logicalW} / ${logicalH}`;
  const ctx = canvas.getContext('2d');
  if (ctx) ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return { ctx, dpr, width: logicalW, height: logicalH };
}

/* Avaliador aritmetico seguro (Recursive Descent) - 100% compativel com CSP estrita */
export function safeEvalArithmetic(input) {
  const tokens = [];
  let i = 0;
  const src = String(input || '').replace(/\s+/g, '');
  if (src.length > 256) throw new Error('Expressão muito longa');
  while (i < src.length) {
    const ch = src[i];
    if ('+-*/()'.includes(ch)) {
      tokens.push({ type: 'op', value: ch });
      i += 1;
    } else if ((ch >= '0' && ch <= '9') || ch === '.') {
      let numStr = '';
      let dots = 0;
      while (i < src.length && ((src[i] >= '0' && src[i] <= '9') || src[i] === '.')) {
        if (src[i] === '.') dots += 1;
        if (dots > 1) throw new Error('Número inválido');
        numStr += src[i];
        i += 1;
      }
      const val = Number(numStr);
      if (!Number.isFinite(val)) throw new Error('Número inválido');
      tokens.push({ type: 'num', value: val });
    } else {
      throw new Error('Caractere inválido');
    }
  }

  let pos = 0;
  let depth = 0;
  const MAX_DEPTH = 32;
  const peek = () => tokens[pos] || null;
  const consume = () => tokens[pos++];

  function parseExpression() {
    let left = parseTerm();
    while (peek() && peek().type === 'op' && (peek().value === '+' || peek().value === '-')) {
      const op = consume().value;
      const right = parseTerm();
      left = op === '+' ? left + right : left - right;
    }
    return left;
  }

  function parseTerm() {
    let left = parseUnary();
    while (peek() && peek().type === 'op' && (peek().value === '*' || peek().value === '/')) {
      const op = consume().value;
      const right = parseUnary();
      if (op === '/' && right === 0) throw new Error('Divisão por zero');
      left = op === '*' ? left * right : left / right;
    }
    return left;
  }

  function parseUnary() {
    if (peek() && peek().type === 'op' && (peek().value === '+' || peek().value === '-')) {
      const op = consume().value;
      const val = parseUnary();
      return op === '-' ? -val : val;
    }
    return parsePrimary();
  }

  function parsePrimary() {
    const tok = peek();
    if (!tok) throw new Error('Expressão incompleta');
    if (tok.type === 'num') {
      consume();
      return tok.value;
    }
    if (tok.type === 'op' && tok.value === '(') {
      if (depth >= MAX_DEPTH) throw new Error('Expressão muito profunda');
      consume();
      depth += 1;
      try {
        const val = parseExpression();
        const close = consume();
        if (!close || close.value !== ')') throw new Error('Parêntese não fechado');
        return val;
      } finally {
        depth -= 1;
      }
    }
    throw new Error('Token inesperado');
  }

  if (!tokens.length) throw new Error('Vazio');
  const result = parseExpression();
  if (pos !== tokens.length || !Number.isFinite(result)) {
    throw new Error('Expressão inválida');
  }
  return Math.round(result * 1e10) / 1e10;
}

export function createAudioElement(sources = []) {
  const audio = document.createElement('audio');
  audio.preload = 'metadata';
  for (const src of sources) {
    const safeSrc = safeHref(src);
    if (!safeSrc || safeSrc === '#') continue;
    const s = document.createElement('source');
    s.src = safeSrc;
    if (src.endsWith('.ogg')) s.type = 'audio/ogg; codecs=opus';
    else if (src.endsWith('.mp3')) s.type = 'audio/mpeg';
    else if (src.endsWith('.m4a')) s.type = 'audio/mp4';
    audio.append(s);
  }
  return audio;
}
