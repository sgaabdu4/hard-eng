(() => {
  const given = __GIVEN__, faults = {}, T = given.tokens;
  const name = el => `${el.tagName.toLowerCase()}${el.className && el.className.baseVal === undefined ? '.' + String(el.className).trim().replace(/\s+/g, '.') : ''} "${(el.innerText || el.value || '').trim().slice(0, 40)}"`;
  const add = (kind, el, why) => { const list = faults[kind] ||= []; if (list.length < 12) list.push(`${el ? name(el) + ': ' : ''}${why}`); };
  const css = el => getComputedStyle(el);
  const box = el => el.getBoundingClientRect();
  const up = function* (el) { for (; el && el !== document.documentElement; el = el.parentElement) yield el; };
  const hidden = el => !el.checkVisibility({ opacityProperty: true, visibilityProperty: true }) || [...up(el)].some(e => { const r = box(e), s = css(e); return (r.width <= 1.5 || r.height <= 1.5) && s.overflow !== 'visible' || s.clipPath === 'inset(50%)'; });
  const parse = c => { const m = c.match(/[\d.]+/g).map(Number); return [m[0], m[1], m[2], m[3] ?? 1]; };
  const lum = c => { const f = c.slice(0, 3).map(v => (v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4); return 0.2126 * f[0] + 0.7152 * f[1] + 0.0722 * f[2]; };
  const over = (a, b) => [0, 1, 2].map(i => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
  const ground = el => { const layers = []; for (const e of [...up(el), document.documentElement]) { if (css(e).backgroundImage !== 'none') return null; const c = parse(css(e).backgroundColor); if (c[3] > 0) layers.push(c); if (c[3] === 1) break; } return layers.reverse().reduce((b, a) => over(a, b), [255, 255, 255, 1]); };
  const isControl = el => el.matches('button, a, input, select, textarea, [role=button]');
  const painted = el => { const s = css(el); const own = parse(s.backgroundColor); const edges = ['Top', 'Right', 'Bottom', 'Left'].every(e => parseFloat(s[`border${e}Width`]) > 0 && parse(s[`border${e}Color`])[3] > 0);
    if (edges) return true; if (!own[3]) return false; const b = el.parentElement && ground(el.parentElement); return !b || over(own, b).some((v, i) => Math.abs(v - b[i]) > 1); };

  function look() {
    const all = [...document.body.querySelectorAll('*')].filter(el => !el.matches('script, style, option, #measured, svg *') && !hidden(el));
    const wide = innerWidth;
    if (document.documentElement.scrollWidth > wide + 1 || document.body.scrollWidth > wide + 1) add('sideways', null, `the page is ${Math.max(document.documentElement.scrollWidth, document.body.scrollWidth)} wide in ${wide}`);
    for (const el of all) if (/auto|scroll/.test(css(el).overflowX) && el.scrollWidth > el.clientWidth + 1 && !el.matches('input, textarea')) add('sideways', el, 'scrolls sideways');

    const texts = [];
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) {
      const node = walk.currentNode, el = node.parentElement;
      if (!node.data.trim() || el.closest('script, style, option, #measured') || hidden(el)) continue;
      const range = document.createRange(); range.selectNodeContents(node);
      const lines = [...range.getClientRects()].filter(r => r.width > 1 && r.height > 1);
      if (lines.length) texts.push({ el, node, lines });
    }
    for (const { el, lines } of texts) for (const r of lines) {
      if (r.right > wide + 1 || r.left < -1) add('sideways', el, 'is outside the screen');
      let done = false;
      for (const e of up(el)) {
        const s = css(e), b = box(e);
        if (s.display === 'inline') continue;
        if (/hidden|clip|auto|scroll/.test(s.overflowX) && (r.right > b.right + 1 || r.left < b.left - 1)) add('cut-text', el, 'is cut at the side');
        if (/hidden|clip/.test(s.overflowY) && (r.bottom > b.bottom + 4 || r.top < b.top - 4)) add('cut-text', el, 'is cut below');
        if (!done && painted(e)) { done = true; if (r.right > b.right + 1 || r.left < b.left - 1 || r.bottom > b.bottom + 4 || r.top < b.top - 4) add('outside', el, `is outside its box ${name(e)}`); }
      }
    }
    for (const el of all) if (el.matches('input:not([type=checkbox], [type=radio], [type=hidden], [type=range]), textarea') && el.value && el.scrollWidth > el.clientWidth + 2 && el.dataset.long === undefined) add('cut-value', el, 'its value does not fit');
    for (const el of all) { const s = css(el); if (/hidden|clip/.test(s.overflowX) && s.display !== 'inline' && !el.matches('input, textarea, select') && el.scrollWidth > el.clientWidth + 1 && el.innerText.trim()) add('cut-text', el, 'is cut at the side'); if (s.webkitLineClamp !== 'none' && el.scrollHeight > el.clientHeight + 2) add('cut-text', el, 'is cut below'); }
    const boxes = all.filter(el => !isControl(el) && painted(el));
    for (const el of all.filter(painted)) { if (/absolute|fixed|sticky/.test(css(el).position)) continue; const p = boxes.find(b => b !== el && b.contains(el) && ![...boxes].some(c => c !== b && c !== el && b.contains(c) && c.contains(el))); if (!p) continue; const r = box(el), b = box(p); if (r.right > b.right + 1 || r.left < b.left - 1 || r.bottom > b.bottom + 1) add('outside', el, `is outside its box ${name(p)}`); }

    const things = [...texts.flatMap(t => t.lines.map(r => ({ el: t.el, r, text: true }))), ...all.filter(el => el.matches('button, input:not([type=checkbox], [type=radio]), select, textarea, img') || el.matches('a') && painted(el)).map(el => ({ el, r: box(el) }))];
    for (let i = 0; i < things.length; i++) for (let j = i + 1; j < things.length; j++) {
      const a = things[i], b = things[j];
      if (a.el === b.el || a.el.contains(b.el) || b.el.contains(a.el)) continue;
      const x = Math.min(a.r.right, b.r.right) - Math.max(a.r.left, b.r.left), y = Math.min(a.r.bottom, b.r.bottom) - Math.max(a.r.top, b.r.top);
      if (x > 2 && y > (a.text && b.text ? 5 : 3)) add('overlap', a.el, `lies over ${name(b.el)}`);
    }

    for (const { el } of texts) {
      if (el.closest(':disabled, [aria-disabled=true]')) continue;
      const g = ground(el); if (!g) continue;
      const s = css(el), a = lum(over(parse(s.color), g)), b = lum(g), ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05), size = parseFloat(s.fontSize);
      if (ratio < (size >= 24 || size >= 18.66 && +s.fontWeight >= 700 ? 3 : 4.5) - 0.01) add('contrast', el, `${ratio.toFixed(1)} to 1`);
    }
    for (const el of all.filter(isControl)) {
      if (el.matches('a') && css(el).display === 'inline' && el.parentElement.innerText.trim() !== el.innerText.trim()) continue;
      const hold = el.matches('[type=checkbox], [type=radio]') && el.closest('label') || el, r = box(hold);
      if (r.height < 43.5 || r.width < 43.5) add('small-target', el, `${Math.round(r.width)} x ${Math.round(r.height)}`);
    }

    if (T) {
      const near = (list, v) => list.some(x => Math.abs(x - v) < 0.6);
      for (const el of all) {
        const s = css(el), map = el.computedStyleMap(), inline = s.display === 'inline';
        const paint = parse(s.backgroundColor)[3] > 0 ? [['ground', s.backgroundColor]] : [];
        for (const e of ['Top', 'Right', 'Bottom', 'Left']) if (parseFloat(s[`border${e}Width`]) > 0) paint.push(['line', s[`border${e}Color`]]);
        if (texts.some(t => t.el === el) || el.matches('input, select, textarea')) {
          paint.push(['text', s.color]);
          if (!near(T.sizes, parseFloat(s.fontSize))) add('off-size', el, `letters of ${s.fontSize}`);
          if (s.fontFamily !== css(document.body).fontFamily && !T.fonts?.some(f => s.fontFamily.includes(f))) add('off-size', el, `font ${s.fontFamily.slice(0, 40)}`);
        }
        if (!el.matches('[type=checkbox], [type=radio]')) for (const [what, c] of paint) { const v = parse(c); if (v[3] > 0 && !T.colours.some(t => t.every((x, i) => Math.abs(x - v[i]) < 1.5) && v[3] > 0.99)) add('off-colour', el, `${what} ${c}`); }
        if (paint.some(p => p[0] !== 'text') && painted(el)) { const r = parseFloat(s.borderTopLeftRadius) || 0; if (!near(T.radii, r) && !(r >= Math.min(box(el).width, box(el).height) / 2 - 1)) add('off-corner', el, `corner ${s.borderTopLeftRadius}`); }
        if (inline || el.matches('[type=checkbox], [type=radio], br')) continue;
        const gaps = { 'padding-top': 1, 'padding-right': 1, 'padding-bottom': 1, 'padding-left': 1, 'margin-top': 1, 'margin-bottom': 1, ...(/flex|grid/.test(s.display) ? { 'row-gap': 1, 'column-gap': 1 } : {}) };
        for (const g in gaps) { if (String(map.get(g)) === 'auto') continue; const v = parseFloat(s.getPropertyValue(g)); if (v > 0 && !near(T.steps, v)) add('off-gap', el, `${g} ${s.getPropertyValue(g)}`); }
      }
    }

    const cards = boxes.filter(el => box(el).height >= 60 && box(el).width >= 160 && !el.matches('body, main, header, footer, nav, form *, li, tr'));
    const beside = (a, b) => Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 8;
    for (const a of cards) for (const b of cards) {
      if (a === b || a.contains(b) || b.contains(a) || !(a.compareDocumentPosition(b) & 4) || a.parentElement !== b.parentElement) continue;
      const p = box(a), q = box(b);
      if (beside(p, q)) { if (Math.abs(p.top - q.top) > 1.5 || Math.abs(p.bottom - q.bottom) > 1.5) add('uneven-cards', b, `starts or ends at another height than ${name(a)}`); }
      else if ((Math.abs(p.left - q.left) > 1.5 || Math.abs(p.right - q.right) > 1.5) && a.nextElementSibling === b) add('uneven-cards', b, `has other side edges than ${name(a)}`);
    }
    const fields = all.filter(el => el.matches('input:not([type=checkbox], [type=radio], [type=hidden]), select'));
    for (const a of fields) for (const b of fields) if (a !== b && a.compareDocumentPosition(b) & 4 && a.closest('form') === b.closest('form')) { const p = box(a), q = box(b); if (beside(p, q) && (Math.abs(p.top - q.top) > 1.5 || Math.abs(p.height - q.height) > 1.5)) add('uneven-fields', b, `does not line up with ${name(a)}`); }
    const buttons = all.filter(el => el.matches('button, a, [role=button]') && painted(el) && el.innerText.trim() && !(el.closest('li, tr') && box(el).width >= 0.8 * box(el.closest('li, tr')).width && !el.closest('form')));  // a picked row is no button
    const shape = el => { const s = css(el); return `${box(el).height > 60 ? '-' : Math.round(box(el).height)} high, corner ${s.borderTopLeftRadius}, letters ${s.fontSize} ${s.fontWeight}`; };
    for (const el of buttons) if (shape(el).slice(shape(el).indexOf(',')) !== shape(buttons[0]).slice(shape(buttons[0]).indexOf(',')) || box(el).height <= 60 && box(buttons[0]).height <= 60 && Math.abs(box(el).height - box(buttons[0]).height) > 1.5) add('mixed-buttons', el, `${shape(el)}; first button ${shape(buttons[0])}`);

    const text = document.body.innerText;
    const odd = text.match(/\bundefined\b|\bNaN\b|\[object|\bnull\b/); if (odd) add('raw-words', null, odd[0]);
    const main = document.querySelector('main') || document.body, m = box(main);
    return { faults, text, height: Math.ceil(document.documentElement.scrollHeight), main: { left: m.left, right: m.right, width: m.width },
      bones: all.filter(el => /bone|skeleton/i.test(String(el.className))).length,
      controls: all.filter(isControl).map(el => ({ tag: el.tagName, text: (el.innerText || el.value || el.getAttribute('aria-label') || '').trim(), href: el.getAttribute('href'), name: el.getAttribute('name'), type: el.type, top: box(el).top, value: el.value, label: el.labels?.[0]?.innerText || el.getAttribute('aria-label') || '' })),
      cards: cards.map(el => ({ name: name(el), left: box(el).left, right: box(el).right, top: box(el).top, bottom: box(el).bottom, text: el.innerText })) };
  }

  const say = () => { let facts; try { facts = look(); } catch (e) { facts = { faults: { 'no-page': [String(e && e.stack)] }, text: '', height: 900, bones: 0, controls: [], cards: [] }; }
    const pre = document.createElement('pre'); pre.id = 'measured'; pre.hidden = true; const bytes = new TextEncoder().encode(JSON.stringify(facts)); let s = ''; for (const b of bytes) s += String.fromCharCode(b); pre.textContent = btoa(s); document.documentElement.append(pre); };
  const start = () => setTimeout(() => {
    if (!given.press || window.name === 'pressed') return say();
    window.name = 'pressed';
    const el = ['a, button, [role=button], [role=option], [role=tab], label', '[tabindex], li, tr'].flatMap(s => [...document.querySelectorAll(s)]).find(e => (e.innerText?.includes(given.press) || e.getAttribute('aria-label')?.includes(given.press)) && !hidden(e));
    if (!el) return say();
    let leaving = false; addEventListener('pagehide', () => { leaving = true; });
    el.click(); setTimeout(() => { if (!leaving) say(); }, 600);
  }, 400);
  document.readyState === 'complete' ? start() : addEventListener('load', start);
})();
