// 配色: the named colours by group and the theme's own, a picker or an expression
// each; the dark version's switch; colours worked out of the background picture.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const F = root.YoumoForm;

  // the version a colour is written to: a theme's only one (a dark-only theme's dark one, R25 web-4), else the one the preview shows
  const version = (xml, dark) => { const vs = F.variants(xml); return vs.length === 1 ? vs[0] : dark ? 'dark' : 'light'; };

  const lum = ([r, g, b]) => (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  // WCAG's contrast of two colours' relative luminance (sRGB made linear)
  const linear = (c) => { const v = c / 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
  const rel = ([r, g, b]) => 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
  const contrast = (x, y) => { const [hi, lo] = [rel(x), rel(y)].sort((m, n) => n - m); return (hi + 0.05) / (lo + 0.05); };
  // [over] (`[r, g, b, a]`, a 0–1) laid on [under]
  const over = ([r, g, b, a], u) => [r * a + u[0] * (1 - a), g * a + u[1] * (1 - a), b * a + u[2] * (1 - a)];
  const DARK_INK = [32, 33, 36];
  const LIGHT_INK = [241, 243, 244];

  // WCAG's 4.5 for text of any size, and some to spare for what a sample's mean hides
  const READS = 5;
  /** How much of [veil] (a colour, from [least] of it, 0–1) every one of [samples] needs over it for [ink] to read. */
  function cover(samples, veil, ink, least) {
    let a = least;
    while (a < 0.9 && samples.some((px) => contrast(ink, over([...veil, a], px)) < READS)) a = Math.round((a + 0.05) * 100) / 100;
    return a;
  }

  const WHITE = [255, 255, 255];
  const hex = ([r, g, b]) => '#' + [r, g, b].map((v) => Math.round(v).toString(16).padStart(2, '0')).join('');
  const inkOn = (c) => (contrast(DARK_INK, c) >= contrast(WHITE, c) ? DARK_INK : WHITE);
  /** [accent] and the ink that reads on it: a colour of the middle tones, where neither does, as little lighter or darker as one needs. */
  function readsOn(accent) {
    for (let t = 0; ; t += 0.01) {
      for (const to of [0, 255]) {
        const c = accent.map((v) => Math.round(v + (to - v) * t));
        if (contrast(inkOn(c), c) >= READS) return [c, inkOn(c)];
      }
    }
  }

  /**
   * Colours for keys over a picture whose pixels are [samples] (`[[r, g, b]]`), for its light or [dark] version:
   * see-through keys (white veils under dark ink light, black ones under light ink dark), as thick as the ink needs to
   * read wherever a key lies, the accent the mean of its most vivid tenth (one noisy pixel is never it)
   * made to read ([readsOn]). `{name: "#…"}`.
   */
  function fromPicture(samples, dark = null) {
    if (!samples.length) return {};
    const sorted = samples.map(lum).sort((x, y) => x - y);
    const median = sorted[Math.floor(sorted.length / 2)];
    const light = dark == null ? median > 0.5 : !dark;
    const score = (px) => { const max = Math.max(...px); return max ? ((max - Math.min(...px)) / max) * max : 0; };
    const vivid = [...samples].sort((x, y) => score(y) - score(x)).slice(0, Math.max(1, Math.ceil(samples.length / 10)));
    const [accent, accentInk] = readsOn([0, 1, 2].map((i) => vivid.reduce((t, px) => t + px[i], 0) / vivid.length));
    const veil = light ? [255, 255, 255] : [0, 0, 0];
    const ink = light ? DARK_INK : LIGHT_INK;
    const inkHex = hex(ink);
    const veiled = (least) => F.hexOf(hex(veil), cover(samples, veil, ink, least) * 100);
    return {
      key: veiled(light ? 0.4 : 0.3),
      altKey: veiled(light ? 0.25 : 0.4),
      spaceBar: veiled(light ? 0.4 : 0.3),
      accentKey: hex(accent),
      keyText: inkHex,
      altKeyText: inkHex,
      accentKeyText: hex(accentInk),
      keyHint: '#cc' + inkHex.slice(1),
      candidateText: inkHex,
      candidateLabel: inkHex,
      candidateComment: inkHex,
      toolbarIcon: inkHex,
      keyShadow: '#00000000',
      keyPressHighlight: light ? '#1f000000' : '#33ffffff',
    };
  }

  // the words on the bar over a picture lie on what the keys' do: a bar with no colour of its own takes theirs
  function barToo(xml) {
    const f = F.valueOf(xml, 'bar', 'fill');
    return F.picture(xml) && (f == null || ['transparent', 'none', '@bar'].includes(f)) ? F.setProp(xml, 'bar', 'fill', '@key') : xml;
  }

  const ops = {
    /** [d] with colour [name] [value] (null: taken out) in the version [dark] shows. */
    set: (d, name, value, dark) => panels.next(d, F.setColor(d.xml, name, value, version(d.xml, dark))),
    /** [d] with its dark version on or off; off takes the dark version's own picture with it. */
    dark: (d, on) => {
      const xml = F.withDark(d.xml, on);
      if (on || F.variants(xml).includes('dark') || !F.picture(xml, 'dark')) return panels.next(d, xml);
      const set = F.setPicture(xml, null, 'dark');
      return panels.next(d, set.xml, panels.without(d.files, set.gone));
    },
    /** [d] with [colors] (fromPicture's) written in the version [dark] shows. */
    many: (d, colors, dark) => {
      let xml = d.xml;
      for (const [n, v] of Object.entries(colors)) xml = F.setColor(xml, n, v, version(xml, dark));
      return panels.next(d, xml);
    },
    /**
     * [d] with fromPicture's colours of [samples] in each version it has, each worked out for its own (light, dark).
     * A theme of one version: a dark-only one's for dark (R25 web-4: its one block is what the app reads for dark),
     * a light one's as [dark] says (null: as the picture is). [darkSamples]: the dark version's own picture's.
     */
    fromPictureAll: (d, samples, dark = null, darkSamples = samples) => {
      let xml = d.xml;
      const vs = F.variants(xml);
      for (const v of vs) for (const [n, c] of Object.entries(fromPicture(v === 'dark' ? darkSamples : samples, vs.length > 1 || v === 'dark' ? v === 'dark' : dark))) xml = F.setColor(xml, n, c, v);
      return panels.next(d, barToo(xml));
    },
    /**
     * [d]'s keys and bar over its picture made to read in each version, [grounds] the pixels under them; what a key was
     * given of its own stays, and the accent where a word reads on it. [now]: a version's colours as the engine has them.
     */
    readable: (d, grounds, now = (v) => F.colors(d.xml, v)) => {
      let xml = d.xml;
      for (const [sel] of F.styles(xml).flatMap((s) => (/^key(\.\w+)?$/.test(s.select) ? [[s.select]] : []))) {
        const f = F.valueOf(xml, sel, 'fill');
        if (f && /^\s*picture/.test(f)) xml = F.setProp(xml, sel, 'fill', { 'key.function': '@altKey', 'key.enter': '@accentKey' }[sel] || '@key');
      }
      const vs = F.variants(xml);
      for (const v of vs) {
        const ink = F.parseHex(F.colors(xml, v).keyText);
        const dark = v === 'dark' || (vs.length === 1 && !!ink && lum([1, 3, 5].map((i) => parseInt(ink.rgb.slice(i, i + 2), 16))) > 0.5);
        const { accentKey, accentKeyText, keyShadow, keyPressHighlight, ...colors } = fromPicture(v === 'dark' ? grounds.dark : grounds.light, dark);
        const [a, t] = [now(v).accentKey, now(v).accentKeyText].map(F.parseHex);
        if (a && t) {
          const [c, ink] = [a, t].map((x) => [1, 3, 5].map((i) => parseInt(x.rgb.slice(i, i + 2), 16)));
          // one seen through is measured as it lies
          const reads = (i, from) => grounds[v].concat([c]).every((px) => contrast(i, over([...c, a.opacity / 100], px)) >= from);
          if (!reads(ink, 4.5)) {
            const [to, on] = reads(inkOn(c), READS) ? [null, inkOn(c)] : readsOn(c);
            if (to) colors.accentKey = hex(to);
            colors.accentKeyText = hex(on);
          }
        }
        for (const [n, c] of Object.entries(colors)) xml = F.setColor(xml, n, c, v);
      }
      return panels.next(d, barToo(xml));
    },
    /** [d] with each of [names] its version lacks given the built-in Material's ([E].themeSource), its dark one's in a dark version. */
    defaults(d, E, names) {
      const from = E.themeSource('material');
      let xml = d.xml;
      for (const v of F.variants(xml)) {
        const has = F.colors(xml, v) || {};
        const base = Object.assign({}, F.colors(from, 'light'), v === 'dark' ? F.colors(from, 'dark') : {});
        for (const n of names) if (!(n in has) && base[n] != null) xml = F.setColor(xml, n, base[n], v);
      }
      return panels.next(d, xml);
    },
    fromPicture, contrast,
  };

  // the colours a background picture covers, as the engine draws it
  const UNDER_PICTURE = ['background'];

  function render(el, api) {
    const { h, row, color } = panels.ui;
    const d = api.doc();
    const which = version(d.xml, api.env().dark);
    const own = F.colors(d.xml, which);
    const colorRow = (n, ...controls) => { const r = row(F.COLOR_LABEL[n] || n, ...controls); r.dataset.color = n; r.title = n; return r; };
    const vs = F.variants(d.xml);
    // a dark-only theme offers a light version (both then of its colours), never to drop its dark one (R25 web-4)
    const darkOnly = vs.join() === 'dark';
    const box = h('input', { type: 'checkbox', checked: darkOnly ? false : vs.includes('dark'), on: { change: () => api.apply((x) => ops.dark(x, darkOnly || box.checked)) } });
    el.append(
      h('p', { className: 'muted' }, '改的是' + (which === 'dark' ? '深色' : '浅色') + '版的颜色' + (vs.length > 1 ? '（顶栏切浅色、深色）' : '') + '。点色块选颜色，拖条调透明；写着「跟…走」的会跟着那个颜色变，选了新颜色就不跟了。'),
      row(darkOnly ? '这个主题有浅色版' : '这个主题有深色版', box),
    );
    const pictureButton = h('button', { type: 'button', textContent: '从背景图取色', disabled: !F.picture(d.xml), on: { click: async () => {
      const samples = await api.pictureSamples();
      if (!samples) { api.toast('背景图还没读进来'); return; }
      api.apply((x) => ops.fromPictureAll(x, samples.light, null, samples.dark));
      api.toast('已按背景图重算按键和文字的颜色（可撤销）');
    } } });
    el.append(h('p', {}, pictureButton), panels.ui.codes());
    const named = new Set();
    // under a picture these are not seen (iPhone, which draws none, shows them): said, and put last in their group
    const hidden = F.picture(d.xml) ? UNDER_PICTURE : [];
    for (const [group, names] of F.COLOR_GROUPS) {
      el.append(h('h3', { textContent: group }));
      for (const n of [...names.filter((x) => !hidden.includes(x)), ...names.filter((x) => hidden.includes(x))]) {
        named.add(n);
        const r = colorRow(n, color(own[n] ?? null, (v) => api.apply((x) => ops.set(x, n, v, api.env().dark)), F));
        if (hidden.includes(n)) r.append(h('span', { className: 'muted under', textContent: '有背景图时看不到（iPhone 不显示背景图，用它）' }));
        el.append(r);
      }
    }
    const extra = Object.keys(own).filter((n) => !named.has(n));
    el.append(h('h3', { textContent: '自己加的' }));
    for (const n of extra) el.append(colorRow(n, color(own[n], (v) => api.apply((x) => ops.set(x, n, v, api.env().dark)), F)));
    const name = h('input', { type: 'text', placeholder: '名字（字母开头）' });
    el.append(row('加一个', name, h('button', { type: 'button', textContent: '加', on: { click: () => {
      const n = name.value.trim();
      if (!/^[A-Za-z][A-Za-z0-9_-]{0,31}$/.test(n)) { api.toast('名字要字母开头，只用字母、数字、- 和 _，最多 32 个字符'); return; }
      // a name the theme has already: set it above, not reset to grey here
      if (Object.prototype.hasOwnProperty.call(own, n) || named.has(n)) { api.toast('已经有「' + n + '」了，在上面改它'); return; }
      api.apply((x) => ops.set(x, n, '#808080', api.env().dark));
    } } })));
  }

  panels.push({ id: 'colors', label: '颜色', ops, render });
})(typeof window !== 'undefined' ? window : globalThis);
