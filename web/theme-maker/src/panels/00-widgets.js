// youmo-panels: the editing's tabs, one file each, put in the page in their files' order (tools/assemble.mjs). This
// file: the small form controls they share (none of them in node: no document there).
(function (root) {
  'use strict';
  const panels = root.YoumoPanels || (root.YoumoPanels = []);

  panels.next = (d, xml, files = d.files) => ({ xml, files, layouts: d.layouts });

  /** Own keys only: a file named __proto__ stays a file. */
  panels.filesOf = (d) => Object.assign(Object.create(null), d.files);

  panels.without = (files, names) => {
    const out = Object.create(null);
    for (const k of Object.keys(files)) if (!names.includes(k)) out[k] = files[k];
    return out;
  };

  /** A colour's expression in words: what it follows, and how it differs from that. */
  panels.expression = (F, v) => {
    const t = String(v).trim();
    const name = (n) => '「' + (F.COLOR_LABEL[n] || n) + '」';
    if (t === 'follow') return '跟键盘底色走';
    if (t === 'transparent') return '透明';
    let m = /^@([\w-]+)$/.exec(t);
    if (m) return '跟' + name(m[1]) + '走';
    m = /^(darker|lighter|alpha)\(\s*@([\w-]+)\s*,\s*([\d.]+%)\s*\)$/.exec(t);
    if (m) return m[1] === 'alpha' ? name(m[2]) + '，不透明度 ' + m[3] : '比' + name(m[2]) + (m[1] === 'darker' ? '深 ' : '浅 ') + m[3];
    m = /^mix\(\s*@([\w-]+)\s*,\s*@([\w-]+)\s*,\s*([\d.]+%)\s*\)$/.exec(t);
    if (m) return name(m[1]) + '和' + name(m[2]) + '混在一起';
    if (/^system\(/.test(t)) return '跟手机的主题色走';
    return '算出来的颜色';
  };

  /** A form's value as the text theme.xml has for a property of [kind]; null where it is not set. */
  panels.text = (F, kind, v, o = {}) => {
    if (v == null || v === '') return null;
    const n = (x) => F.clamp(x, o.min ?? 0, o.max ?? 9999, o.digits ?? 1);
    switch (kind) {
      case 'dp': return n(v) + 'dp';
      case 'percent': return n(v) + '%';
      case 'ms': return n(v) + 'ms';
      case 'flag': return v ? 'true' : 'false';
      case 'radius': return F.radiusText(Array.isArray(v) ? v : [v, v, v, v]);
      case 'inset': return F.insetText(v, o.max);
      case 'twin': return v[0] === v[1] ? n(v[0]) + o.unit : n(v[0]) + o.unit + ' ' + n(v[1]) + o.unit;
      case 'border': return F.borderText(v);
      case 'shadow': return F.shadowText(v);
      default: return String(v);
    }
  };

  panels.setProp = (d, F, select, prop, kind, v, o) => panels.next(d, F.setProp(d.xml, select, prop, panels.text(F, kind, v, o)));

  // never overwritten: another style may name it
  panels.fileName = (files, prefix, base, type) => {
    let name = base.toLowerCase().replace(/\.[^.]*$/, '').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40) || 'image';
    for (let i = 2; (prefix + name + '.' + type) in files; i++) name = name.replace(/-\d+$/, '') + '-' + i;
    return prefix + name + '.' + type;
  };

  /** Why a file of [size] bytes picked is refused before it is read (past what one theme file may be), else null. */
  panels.tooBig = (size, lim) => (size > lim.fileBytes ? '文件太大，超过了 App 的限制' : null);

  /** YoumoLib.raster: a PNG's or WebP's type, `size` and whether it moves, as the app's RasterIcon reads its header. */
  panels.raster = (L, bytes) => L.raster(bytes);

  /** The page's env (ui.js) as a scene chosen on a tab shows in it. */
  panels.sceneEnv = (scene) => ({
    compact: { form: 'compact' }, landscape: { landscape: true }, flat: { form: 'flat' }, floating: { form: 'floating' }, split: { form: 'split' },
    'one-handed': { form: 'left' }, dark: { dark: true }, 'field=password': { field: 'password' },
  })[scene] || {};

  /** A tab of widgets' styles: the page chooses a part and a scene, and edits the style of exactly that select=. */
  panels.widgetTab = (def) => {
    const F = root.YoumoForm;
    const chosen = { part: def.parts[0].id, scene: '' };
    const selector = (part, scene) => (scene ? '@' + scene + ' ' : '') + part.select;
    const ops = { set: (d, select, prop, kind, v, o) => panels.setProp(d, F, select, prop, kind, v, o), selector, parts: def.parts };
    const scenes = F.SCENES.filter(([v]) => !def.scenes || v === '' || def.scenes.includes(v));
    function render(el, api) {
      const { h, row, select, propRows } = panels.ui;
      const part = def.parts.find((x) => x.id === chosen.part) || def.parts[0];
      el.append(row('部件', select(def.parts.map((x) => [x.id, x.title]), part.id, (v) => { chosen.part = v; api.rerender(); })));
      if (!part.fixed) el.append(row('场景', select(scenes, chosen.scene, (v) => { chosen.scene = v; api.rerender(); })));
      const sel = part.fixed ? part.select : selector(part, chosen.scene);
      el.append(h('p', { className: 'selector' }, '这些改动写成 ', h('code', { textContent: sel })));
      if (part.note) el.append(h('p', { className: 'muted', textContent: part.note }));
      propRows(el, api, F, sel, part.props);
      if (def.after) def.after(el, api, part, chosen.scene);
      el.append(panels.ui.codes());
    }
    /** The part and scene of [select] chosen, where this tab has its [prop]: its own id then, else null. */
    const place = (select, prop) => {
      const m = /^(?:@(\S+)\s+)?(.*)$/.exec(select.trim());
      const part = def.parts.find((x) => F.sameSelect(x.select, m[2]) && (!prop || x.props.some((q) => q.prop === prop)));
      if (!part || (m[1] && (part.fixed || !scenes.some(([v]) => v === m[1])))) return null;
      Object.assign(chosen, { part: part.id, scene: m[1] || '' });
      return def.id;
    };
    // what the preview shows while the tab is open: the part chosen, in its scene
    const shows = () => Object.assign({}, panels.sceneEnv(chosen.scene), (def.parts.find((x) => x.id === chosen.part) || {}).shows);
    panels.push({ id: def.id, label: def.label, ops, render, place, shows, scene: () => chosen.scene });
    return ops;
  };

  if (typeof document === 'undefined') return;

  const h = (tag, props = {}, ...kids) => {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (k === 'on') for (const [ev, f] of Object.entries(v)) e.addEventListener(ev, f);
      else if (k in e && k !== 'list') e[k] = v;
      else e.setAttribute(k, v);
    }
    e.append(...kids.flat().filter((x) => x != null));
    return e;
  };

  // a label's click goes to its first control: a field is meant to have it, a button beside the words pressed is not
  const row = (label, ...controls) => {
    const r = h('label', { className: 'row', on: { click: (e) => {
      const c = e.currentTarget.control;
      if (c && c.tagName === 'BUTTON' && !e.target.closest('button, input, select')) e.preventDefault();
    } } }, h('span', { className: 'what' }, label), ...controls);
    if (typeof label === 'string') for (const c of r.querySelectorAll('.color:not([data-named])')) nameColor(c, label);
    return r;
  };

  const select = (options, value, change) => {
    const s = h('select', { on: { change: () => change(s.value) } }, options.map(([v, t]) => h('option', { value: v, textContent: t })));
    s.value = value;
    return s;
  };

  /** What is typed past [min]..[max] is taken as the bound (min= and max= do not stop typing). */
  const number = (value, change, { min, max, step = 1, unit = '' } = {}) => {
    const i = h('input', { type: 'number', value: value ?? '', on: { change: () => {
      if (i.validity.badInput) return;
      if (i.value === '') { change(null); return; }
      let v = +i.value;
      if (min != null && v < min) v = min;
      if (max != null && v > max) v = max;
      if (v !== +i.value) i.value = v;
      change(v);
    } } });
    if (min != null) i.min = min;
    if (max != null) i.max = max;
    i.step = step;
    return h('span', { className: 'num' }, i, unit ? ' ' + unit : '');
  };

  /**
   * A colour: its swatch, its opacity (said beside the slider) and, while 显示颜色代码 is on, the code. [o].name names
   * each control for a screen reader; [o].opaque: the swatch's first colour is written opaque (one key given its own
   * colour over a see-through one: yellow over 45% came out olive); [o].after: put beside the slider.
   */
  const color = (value, change, F, o = {}) => {
    const hex = F.parseHex(value);
    const text = h('input', { type: 'text', className: 'expr', value: value ?? '', placeholder: '#rrggbb、@名字、darker(@key, 8%)…' });
    // an expression (`@key`, `darker(@key, 8%)`) shown as the colour it is; picking another writes that one in its place
    const now = hex || (value != null && panels.colorOf ? panels.colorOf(value) : null);
    const pick = h('input', { type: 'color', value: now ? now.rgb : '#000000', title: value == null ? '没有设：点一下选颜色' : '选颜色' });
    const alpha = h('input', { type: 'range', min: 0, max: 100, value: now ? now.opacity : 100 });
    const said = h('span', { className: 'alpha-said', textContent: '不透明度 ' + (now ? now.opacity + '%' : '') });
    alpha.addEventListener('input', () => { said.textContent = '不透明度 ' + alpha.value + '%'; });
    // black here is no colour of the theme's, and the slider alone would write it
    if (!now) { pick.className = 'unset'; alpha.disabled = true; }
    const follows = value != null && !hex ? h('span', { className: 'muted follows', textContent: panels.expression(F, value) }) : null;
    pick.addEventListener('change', () => change(F.hexOf(pick.value, o.opaque ? 100 : +alpha.value)));
    alpha.addEventListener('change', () => change(F.hexOf(pick.value, +alpha.value)));
    text.addEventListener('change', () => change(text.value.trim() === '' ? null : text.value.trim()));
    const out = h('span', { className: 'color' }, pick, h('span', { className: 'alpha' }, said, alpha), o.after || null, text, follows);
    if (o.name) nameColor(out, o.name);
    return out;
  };
  // a row's label names only its first control: a screen reader hears whose slider and code the others are
  const nameColor = (span, name) => {
    span.dataset.named = '1';
    span.querySelector('input[type=color]').setAttribute('aria-label', name);
    span.querySelector('input[type=range]').setAttribute('aria-label', name + '的不透明度');
    span.querySelector('input.expr').setAttribute('aria-label', name + '的颜色代码');
  };

  const CODES = 'youmo-show-codes';
  const codesShown = () => { try { return localStorage.getItem(CODES) === '1'; } catch (e) { return false; } };
  /** 显示颜色代码: the codes (`@key`, `#eceff1`) beside every colour, folded away until asked for; kept in this browser. */
  const codes = () => {
    document.body.classList.toggle('codes', codesShown());
    const box = h('input', { type: 'checkbox', checked: codesShown(), on: { change: () => {
      try { localStorage.setItem(CODES, box.checked ? '1' : '0'); } catch (e) { /* kept for the page only */ }
      document.body.classList.toggle('codes', box.checked);
      for (const b of document.querySelectorAll('.codes-box')) b.checked = box.checked;
    } } });
    box.className = 'codes-box';
    return h('label', { className: 'check codes-row' }, box, ' 显示颜色代码');
  };

  // which folded parts are open, kept while the page is
  const unfolded = new Set();
  /** [kids] under [title], folded until it is opened. */
  const fold = (title, ...kids) => {
    const d = h('details', { className: 'fold', open: unfolded.has(title) }, h('summary', { textContent: title }), ...kids);
    d.addEventListener('toggle', () => { if (d.isConnected) unfolded[d.open ? 'add' : 'delete'](title); });
    return d;
  };

  /** A slider beside [number]: [shown] where [value] is not set. */
  const slider = (value, change, { min, max, step = 1, unit = '', shown = null } = {}) => {
    const put = (v) => { change(v); };
    const n = number(value, put, { min, max, step, unit });
    const i = n.querySelector('input');
    if (shown != null) i.placeholder = shown;
    const s = h('input', { type: 'range', min, max, step, value: value ?? shown ?? min, on: { input: () => { i.value = s.value; }, change: () => put(+s.value) } });
    s.setAttribute('aria-label', '拖动调整');
    return h('span', { className: 'slider' }, s, n);
  };

  const clear = (change) => h('button', { type: 'button', className: 'clear', textContent: '×', title: '不设（用别的样式的）', on: { click: () => change(null) } });

  /** A tab is left as it is while a field of it is typed in (ui.js refreshTab). */
  const propRows = (el, api, F, sel, props, quiet = false) => {
    const d = api.doc();
    const val = (p) => F.valueOf(d.xml, sel, p);
    const now = (p) => F.valueOf(api.doc().xml, sel, p);
    const put = (p, kind, o) => (v) => api.apply((x) => panels.setProp(x, F, sel, p.prop, kind, v, o));
    for (const p of props) {
      const v = val(p.prop);
      const o = p;
      let controls;
      if (p.kind === 'color') controls = [color(v, put(p, 'color'), F, { name: p.label })];
      else if (p.kind === 'dp' || p.kind === 'percent' || p.kind === 'ms') {
        const unit = { dp: 'dp', percent: '%', ms: 'ms' }[p.kind];
        controls = [number(v == null ? null : parseFloat(v), put(p, p.kind, o), { min: p.min ?? 0, max: p.max, step: p.step ?? 1, unit }), v != null && !Number.isFinite(parseFloat(v)) ? h('code', { textContent: v }) : null];
      } else if (p.kind === 'font') controls = panels.fontControls(api, v, (x, to) => panels.setProp(x, F, sel, p.prop, 'choice', to));
      else if (p.kind === 'choice') controls = [select([['', '不设']].concat(p.options), v ?? '', (x) => put(p, 'choice')(x || null))];
      else if (p.kind === 'flag') controls = [select([['', '不设'], ['true', '是'], ['false', '否']], v ?? '', (x) => put(p, 'choice')(x || null))];
      else if (p.kind === 'radius') {
        const r = F.parseRadius(v);
        const one = r && r.every((c) => c === r[0]);
        const corner = (k) => (x) => {
          if (x == null) { put(p, 'radius')(null); return; }
          const was = F.parseRadius(now(p.prop)) || [0, 0, 0, 0];
          was[k] = x;
          put(p, 'radius')(was);
        };
        const opts = { min: 0, max: F.LIMITS.lengthDp, step: 0.5 };
        controls = r && !one ? ['左上', '右上', '右下', '左下'].map((c, k) => number(r[k], corner(k), Object.assign({ unit: 'dp ' + c }, opts)))
          : [number(one ? r[0] : null, put(p, 'radius'), Object.assign({ unit: 'dp' }, opts)), v != null && !r ? h('code', { textContent: v }) : null];
      } else if (p.kind === 'inset') {
        const i = F.parseInset(v);
        controls = ['上', '右', '下', '左'].map((side, k) => number(i ? i[k] : null, (x) => {
          if (x == null) { put(p, 'inset')(null); return; }
          const was = F.parseInset(now(p.prop)) || [0, 0, 0, 0];
          was[k] = x;
          put(p, 'inset', o)(was);
        }, { min: 0, max: p.max ?? F.LIMITS.lengthDp, step: 0.5, unit: 'dp ' + side }));
      } else if (p.kind === 'twin') {
        const parts = (v || '').trim().split(/\s+/).map(parseFloat);
        const tw = v ? [parts[0], parts[parts.length - 1]] : null;
        controls = ['竖', '横'].map((side, k) => number(tw ? tw[k] : null, (x) => {
          if (x == null) { put(p, 'twin', o)(null); return; }
          const t = (now(p.prop) || '').trim().split(/\s+/).map(parseFloat);
          const was = t.length && Number.isFinite(t[0]) ? [t[0], t[t.length - 1]] : [x, x];
          was[k] = x;
          put(p, 'twin', o)(was);
        }, { min: p.min ?? 0, max: p.max, step: p.step ?? 1, unit: (p.shown ? p.shown[k] : p.unit) + ' ' + side }));
      } else if (p.kind === 'border') {
        const b = F.parseBorder(v);
        const putB = (patch) => put(p, 'border')(Object.assign({ width: 1, color: '#33000000' }, F.parseBorder(now(p.prop)), patch));
        controls = [number(b ? b.width : null, (w) => (w ? putB({ width: w }) : put(p, 'choice')(w === 0 ? 'none' : null)), { min: 0, max: F.LIMITS.borderDp, step: 0.5, unit: 'dp' }),
          b ? color(b.color, (c) => (c ? putB({ color: c }) : put(p, 'choice')(null)), F, { name: p.label + '颜色' }) : null];
      } else if (p.kind === 'shadow') {
        const sh = F.parseShadow(v);
        const putS = (patch) => put(p, 'shadow')(Object.assign({ dx: 0, dy: 1, blur: 2, color: '#33000000' }, F.parseShadow(now(p.prop)), patch));
        const lim = F.LIMITS.offsetDp;
        controls = [number(sh ? sh.dy : null, (x) => (x == null ? put(p, 'choice')(null) : putS({ dy: x })), { min: -lim, max: lim, step: 0.5, unit: 'dp 偏移' }),
          number(sh ? sh.blur : null, (x) => putS({ blur: x ?? 0 }), { min: 0, max: lim, step: 0.5, unit: 'dp 模糊' }),
          sh ? color(sh.color, (c) => (c ? putS({ color: c }) : put(p, 'choice')(null)), F, { name: p.label + '颜色' }) : null];
      } else controls = [h('input', { type: 'text', value: v ?? '', on: { change: (e) => put(p, 'text')(e.target.value.trim() || null) } })];
      el.append(row(p.label, ...controls, p.note ? h('span', { className: 'muted', textContent: p.note }) : null));
    }
    if (!quiet) warnings(el, api, F, sel);
  };

  const warnings = (el, api, F, sel) => {
    const lines = new Set(F.styles(api.doc().xml).filter((s) => F.sameSelect(s.select, sel)).map((s) => s.line));
    const said = api.problems().filter((p) => lines.has(p.line));
    if (!said.length) return;
    const ul = h('ul', { className: 'warnings' });
    for (const p of said) ul.append(h('li', { className: p.level, textContent: '第 ' + p.line + ' 行：' + p.message }));
    el.append(ul);
  };

  document.body.classList.toggle('codes', codesShown());
  panels.ui = { h, row, select, number, slider, fold, color, codes, clear, propRows, warnings };
})(typeof window !== 'undefined' ? window : globalThis);
