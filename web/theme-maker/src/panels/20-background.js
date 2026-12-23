// 背景: the keyboard's picture, a crop for portrait and one for landscape (a box of
// the keyboard's shape, moved and zoomed on the picture; each cut its own file, as the app draws the cut), its
// brightness and blur, the keys see-through to it; a theme with both versions may give the dark one its own picture.
(function (root) {
  'use strict';
  const panels = root.YoumoPanels;
  const F = root.YoumoForm;
  const ORIENTATIONS = [['portrait', '竖屏'], ['landscape', '横屏']];
  const THROUGH = 'picture(0dp, 100%, #66ffffff)';
  // the keys 透出 makes see-through, each with the colour it has again when turned off
  const THROUGH_KEYS = [['key', 'key'], ['key.function', 'altKey'], ['key.enter', 'accentKey'], ['key.space', 'key']];

  // [xml] with every THROUGH_KEYS style see-through ([on]), or those whose fill [was] says back to their colour
  // (the theme's colour of that name; none: the fill taken out, the wider style's shows)
  function seeThrough(xml, on, was = (f) => f === THROUGH) {
    const colors = F.colors(xml);
    for (const [sel, color] of THROUGH_KEYS) {
      if (on) xml = F.setProp(xml, sel, 'fill', THROUGH);
      else {
        const f = F.valueOf(xml, sel, 'fill');
        if (f != null && was(f)) xml = F.setProp(xml, sel, 'fill', color in colors ? '@' + color : null);
      }
    }
    return xml;
  }

  // what a key's colour shows of the picture: a colour as `#aarrggbb`; an expression is taken as solid
  const KEY_COLORS = [...new Set(THROUGH_KEYS.map(([, c]) => c)), 'spaceBar'];
  const seen = (v) => { const c = F.parseHex(v); return !!c && c.opacity < 100; };

  /** Whether the keys show the picture under them: by their fill, or by a see-through @key. */
  function showsThrough(xml) {
    if (!F.picture(xml)) return false;
    const fill = F.parseFill(F.valueOf(xml, 'key', 'fill'));
    if (!fill || fill.kind !== 'solid') return !!fill && fill.kind === 'picture';
    return fill.color === '@key' ? F.variants(xml).some((v) => seen(F.colors(xml, v).key)) : seen(fill.color);
  }

  // a file's content id, worked out once per bytes (the tab is drawn again after every change)
  const ids = new WeakMap();
  const contentIdOf = (lib, bytes) => { if (!ids.has(bytes)) ids.set(bytes, lib.contentId(bytes)); return ids.get(bytes); };
  // the files of [variant]'s picture: picture.png, picture-portrait.png; the dark one's picture-dark.png, picture-dark-portrait.png
  const fileOf = (variant, what, type) => 'picture' + (variant ? '-' + variant : '') + (what ? '-' + what : '') + '.' + type;

  let plain = null;
  /** The candidate bar's height in pixels in [j] (EnvJson): no theme changes it. */
  function barHeight(E, j) {
    plain ||= E.readTheme(E.themeSource('material'), null, null).theme;
    return E.buildBar(plain, j, E.fixedMeasurer()).scene.height;
  }

  const ops = {
    barHeight,
    /**
     * [d] with [p] its picture: `{type, src: bytes, cuts: {portrait: {bytes, type, rect}, landscape: …}, animated?}`
     * (the picture and its cuts made as the page encodes pictures; an animated one kept as picked), the keyboard showing it; null: none, the keyboard its
     * colour again. Files the old one had that nothing else names go. [variant] 'dark': the dark version's picture
     * (null: none, the dark version shows the light one's); the light one taken off takes the dark one with it (a dark
     * one alone the app refuses).
     */
    setPicture(d, p, variant = null) {
      let files = panels.filesOf(d);
      let xml = d.xml;
      let written = null;
      if (p) {
        const src = fileOf(variant, null, p.type);
        const cuts = {};
        for (const [o] of ORIENTATIONS) {
          const c = p.cuts[o];
          if (!c) continue;
          cuts[o] = { file: fileOf(variant, o, c.type), rect: c.rect, fresh: true };
        }
        // a picture picked says whether it is animated (an animated WebP the app plays, kept as it is: ui.js
        // choosePicture); an animated="true" of the one it replaces goes with it otherwise
        written = { src, brightness: 100, blur: 0, cuts, animated: !!p.animated };
        const old = F.picture(xml, variant);
        if (old) Object.assign(written, { brightness: old.brightness, blur: p.animated ? 0 : old.blur }); // the app blurs no animated one
      }
      const set = F.setPicture(xml, written, variant);
      xml = set.xml;
      files = panels.without(files, set.gone);
      if (!p && !variant && F.picture(xml, 'dark')) {
        const dark = F.setPicture(xml, null, 'dark');
        xml = dark.xml;
        files = panels.without(files, dark.gone);
      }
      if (variant) {
        if (p) {
          files[written.src] = p.src;
          for (const [o, c] of Object.entries(written.cuts)) files[c.file] = p.cuts[o].bytes;
        }
        return { xml, files, layouts: d.layouts };
      }
      if (p) {
        files[written.src] = p.src;
        for (const [o, c] of Object.entries(written.cuts)) files[c.file] = p.cuts[o].bytes;
        xml = F.setProp(xml, 'keyboard', 'fill', 'picture');
      } else {
        // keys see-through to a picture there no longer is: their colours again
        xml = seeThrough(xml, false, (f) => /^\s*picture\(/.test(f));
      }
      if (!p && F.valueOf(xml, 'keyboard', 'fill') === 'picture') {
        xml = F.setProp(xml, 'keyboard', 'fill', 'background' in F.colors(xml) ? '@background' : null);
      }
      return { xml, files, layouts: d.layouts };
    },

    /** [d] with one orientation's cut of [variant]'s picture made anew: [cut] `{bytes, type, rect}`. */
    setCut(d, orientation, cut, variant = null) {
      const p = F.picture(d.xml, variant);
      if (!p) return d;
      const file = fileOf(variant, orientation, cut.type);
      p.cuts[orientation] = { file, rect: cut.rect, fresh: true };
      const set = F.setPicture(d.xml, p, variant);
      const files = panels.without(d.files, set.gone);
      files[file] = cut.bytes;
      return { xml: set.xml, files, layouts: d.layouts };
    },

    /** [d] with [variant]'s picture's brightness (%) and blur (dp) as [t] has them. */
    tune(d, t, variant = null) {
      const p = F.picture(d.xml, variant);
      if (!p) return d;
      return panels.next(d, F.setPicture(d.xml, Object.assign(p, t), variant).xml);
    },

    /** Whether [xml] may give its dark version a picture of its own: it has both versions and a light picture. */
    darkPictureOffered: (xml) => ['light', 'dark'].every((v) => F.variants(xml).includes(v)) && !!F.picture(xml),

    /** [d] with every key see-through to the picture (a light veil over it), or its fill its colour again. */
    through(d, on) {
      let xml = seeThrough(d.xml, on);
      if (!on) {
        for (const v of F.variants(xml)) {
          const colors = F.colors(xml, v);
          for (const n of KEY_COLORS) if (seen(colors[n])) xml = F.setColor(xml, n, F.parseHex(colors[n]).rgb, v);
        }
      }
      return panels.next(d, xml);
    },
    showsThrough,

    /**
     * How much of the picture the keys cover in the version [dark] shows, %: their colour's opacity. [colorsOf] (version):
     * its colours as the engine works them out, for one written as an expression (`system(…)`, `@bar`).
     */
    cover(xml, dark, colorsOf = () => ({})) {
      const vs = F.variants(xml);
      const v = vs.length === 1 ? vs[0] : dark ? 'dark' : 'light';
      const c = F.parseHex(F.colors(xml, v).key) || F.parseHex(colorsOf(v).key);
      return c ? c.opacity : 100;
    },
    /** [d] with every kind of key but Return covering [percent] of the picture, in each version; [colorsOf] as [cover]'s. */
    setCover(d, percent, colorsOf = () => ({})) {
      const covered = F.variants(d.xml).map((v) => {
        const [written, seen] = [F.colors(d.xml, v), colorsOf(v)];
        // one that is another of these goes with it
        const own = ['key', 'altKey', 'spaceBar'].filter((n) => written[n] && !/^\s*@(key|altKey|spaceBar)\s*$/.test(written[n]));
        return [v, own.map((n) => [n, F.parseHex(written[n]) || F.parseHex(seen[n])]).filter(([, c]) => c)];
      });
      // no colour to thin (the theme does not read): the keys' see-through fill is not taken from them for nothing
      if (!covered.some(([, colors]) => colors.length)) return d;
      let xml = seeThrough(d.xml, false, (f) => /^\s*picture/.test(f));
      for (const [v, colors] of covered) for (const [n, c] of colors) xml = F.setColor(xml, n, F.hexOf(c.rgb, percent), v);
      return panels.next(d, xml);
    },

    /** The width over the height of the bar and the keys in [env] (the page's: its device and orientation; [E] the engine): the app lays the picture under both. */
    ratio(E, env) {
      const j = root.YoumoMaker.envJson(E, Object.assign({}, env, { form: 'normal' }));
      return j.width / (j.height + barHeight(E, j));
    },
  };

  // a crop being moved or zoomed, by its box's key: the tab drawn again (another edit, a key tapped on the preview)
  // shows it where it was left
  const moved = new Map();

  // a key's change waits for the next: longer than one held takes to start repeating, or holding it is a step each time
  const KEYED_MS = 700;
  const cropName = (orientation, variant) => (variant ? '深色版' : '') + ORIENTATIONS.find(([o]) => o === orientation)[1];

  // the crop box on the picture: a canvas of it, the box dragged, a slider zooms
  function cropper(api, d, orientation, variant) {
    const { h, row } = panels.ui;
    const p = F.picture(d.xml, variant);
    const bmp = api.bitmap(p.src);
    const box = h('div', { className: 'crop' });
    if (!bmp) return h('p', { className: 'muted', textContent: '图片还没读进来' });
    const env = Object.assign({}, api.env(), { landscape: orientation === 'landscape' });
    const ratio = ops.ratio(api.engine, env);
    const was = p.cuts[orientation] && p.cuts[orientation].rect;
    const bytes = d.files[p.src];
    const key = [orientation, p.src, bytes ? contentIdOf(api.lib, bytes) : '', bmp.width + 'x' + bmp.height, ratio, String(was)].join('|');
    const state = moved.get(key) || { zoom: 1, cx: 0.5, cy: 0.5 };
    moved.set(key, state);
    if (was && state.zoom === 1 && state.cx === 0.5 && state.cy === 0.5) {
      const full = F.cropRect(bmp.width, bmp.height, ratio);
      state.zoom = Math.max(1, (full[2] - full[0]) / Math.max(1, was[2] - was[0]));
      state.cx = (was[0] + was[2]) / 2 / bmp.width;
      state.cy = (was[1] + was[3]) / 2 / bmp.height;
    }
    const c = h('canvas', { className: 'crop-canvas' });
    const scale = Math.min(1, 480 / Math.max(bmp.width, bmp.height));
    c.width = Math.round(bmp.width * scale);
    c.height = Math.round(bmp.height * scale);
    const g = c.getContext('2d');
    const rect = () => F.cropRect(bmp.width, bmp.height, ratio, state.zoom, state.cx, state.cy);
    const draw = () => {
      g.drawImage(bmp, 0, 0, c.width, c.height);
      const [l, t, r, b] = rect().map((v) => v * scale);
      g.fillStyle = 'rgba(0,0,0,.5)';
      g.fillRect(0, 0, c.width, t);
      g.fillRect(0, b, c.width, c.height - b);
      g.fillRect(0, t, l, b - t);
      g.fillRect(r, t, c.width - r, b - t);
      g.strokeStyle = '#fff';
      g.lineWidth = 2;
      g.strokeRect(l, t, r - l, b - t);
    };
    // cut when let go: one step each time, undone like any other
    const cut = (ms = 0) => api.crop({ src: p.src, bytes, orientation, variant, rect: rect() }, ms, () => moved.delete(key));
    let drag = null;
    c.addEventListener('pointerdown', (e) => { drag = { x: e.clientX, y: e.clientY, cx: state.cx, cy: state.cy }; c.setPointerCapture(e.pointerId); });
    c.addEventListener('pointermove', (e) => {
      if (!drag) return;
      const r = c.getBoundingClientRect();
      state.cx = drag.cx + (e.clientX - drag.x) / r.width;
      state.cy = drag.cy + (e.clientY - drag.y) / r.height;
      // kept where the box can be: its centre inside the room it has
      const [l, t, rr, b] = rect();
      state.cx = (l + rr) / 2 / bmp.width;
      state.cy = (t + b) / 2 / bmp.height;
      draw();
    });
    const up = () => { if (!drag) return; drag = null; cut(); };
    c.addEventListener('pointerup', up);
    c.addEventListener('pointercancel', up);
    let keyed = false;
    const zoom = h('input', { type: 'range', min: 1, max: 4, step: 0.05, value: state.zoom, on: {
      input: () => { state.zoom = +zoom.value; draw(); },
      keydown: () => { keyed = true; },
      pointerdown: () => { keyed = false; },
      change: () => cut(keyed ? KEYED_MS : 0),
    } });
    draw();
    box.append(c, row(cropName(orientation, variant) + '放大', zoom));
    // what its handlers hold (the picture decoded, its crop, the keyboard's shape): another, and the tab's in-place
    // update (ui.js sync) puts this box in whole instead of keeping the old one's canvas and handlers
    box.dataset.key = key;
    return box;
  }

  // whether the letters read over the picture, measured on what the preview draws; the button that puts it right
  function legibleBox(api) {
    const { h } = panels.ui;
    const m = api.legible();
    const box = h('div', { className: 'legible' });
    if (!m) { box.append(h('p', { textContent: m === false ? '这个主题现在画不出来，看不了字清不清楚：先改好「问题」里标着错误的' : '正在看字清不清楚…' })); return box; }
    const where = (w) => (w.of > 1 ? (w.dark ? '深色版' : '浅色版') : '') + (w.landscape ? '横屏' : '竖屏') + '的' + (w.key ? '「' + w.key + '」' : '候选栏');
    const ratio = m.ratio.toFixed(1);
    box.classList.add(m.ratio >= 4.5 ? 'good' : 'bad');
    if (m.ratio >= 4.5) {
      box.append(h('p', { textContent: '看得清' }), panels.ui.fold('怎么算的', h('p', { className: 'muted', textContent: '最难认的是' + where(m) + '，对比度 ' + ratio + '（4.5 以上就好认）。竖屏、横屏' + (m.of > 1 ? '、浅色版、深色版' : '') + '都算过。' })));
      return box;
    }
    box.append(h('p', { textContent: (m.ratio >= 3 ? '有点看不清' : '看不清') + '：' + where(m) + '，对比度只有 ' + ratio + '（4.5 以上才好认）。' }));
    if (m.ratio < 4.5) {
      box.append(h('button', { type: 'button', className: 'primary', textContent: '一键调清楚', on: { click: () => {
        const grounds = api.grounds();
        if (!grounds) { api.toast('背景图还没读进来'); return; }
        const theme = api.theme();
        api.apply((x) => panels.find((p) => p.id === 'colors').ops.readable(x, grounds, theme ? (v) => theme.info(v === 'dark').colors : undefined));
      } } }));
    }
    return box;
  }

  // one version's picture: chosen, taken off, its brightness, blur and crops
  function pictureForm(el, api, d, variant, note) {
    const { h, row, slider } = panels.ui;
    const p = F.picture(d.xml, variant);
    el.append(h('p', {}, h('button', { type: 'button', textContent: p ? '换一张图片…' : '选图片…', on: { click: async () => {
      const apply = api.applyLater();
      const made = await api.choosePicture();
      if (made) apply((x) => ops.setPicture(x, made, variant));
    } } }), ' ', p && !p.animated ? h('button', { type: 'button', textContent: '转 90°', title: '照片躺着时把它转正', on: { click: async () => {
      const apply = api.applyLater();
      // the picture as it is now: this button stays when another takes its place
      const now = F.picture(api.doc().xml, variant);
      const made = now && await api.turnPicture(now.src);
      if (made) apply((x) => ops.setPicture(x, made, variant));
    } } }) : null, ' ', p ? h('button', { type: 'button', textContent: variant ? '去掉深色版的图片' : '去掉图片', on: { click: () => api.apply((x) => ops.setPicture(x, null, variant)) } }) : null));
    if (!p) { if (note) el.append(h('p', { className: 'muted', textContent: note })); return; }
    if (!variant) {
      const colorsOf = () => { const theme = api.theme(); return theme ? (v) => theme.info(v === 'dark').colors : undefined; };
      el.append(legibleBox(api), row('键底遮罩', slider(ops.cover(d.xml, api.env().dark, colorsOf()), (v) => api.apply((x) => ops.setCover(x, Math.max(0, Math.min(100, v ?? 100)), colorsOf())), { min: 0, max: 100, unit: '%' })));
      el.append(h('p', { className: 'muted', textContent: '遮罩是键和候选栏盖住照片多少：越大字越清楚，越小照片越清楚。模糊一点、压暗一点也能让字好认。' }));
    }
    el.append(
      row('亮度', slider(p.brightness, (v) => api.apply((x) => ops.tune(x, { brightness: Math.max(0, Math.min(100, v ?? 100)) }, variant)), { min: 0, max: 100, unit: '%' })),
      row('模糊', slider(p.blur, (v) => api.apply((x) => ops.tune(x, { blur: Math.max(0, Math.min(25, v ?? 0)) }, variant)), { min: 0, max: 25, unit: 'dp' })),
    );
    if (!variant) {
      const through = showsThrough(d.xml);
      const box = h('input', { type: 'checkbox', checked: through, on: { change: () => api.apply((x) => ops.through(x, box.checked)) } });
      el.append(h('label', { className: 'check' }, box, ' 键透出背景（字母、功能、回车、空格键都半透明，透出图片）'));
    }
    for (const [o, label] of ORIENTATIONS) {
      el.append(h('h3', { textContent: cropName(o, variant) + '裁切（框是' + label + '键盘的形状，拖动、放大，松手就用上）' }));
      el.append(cropper(api, d, o, variant));
    }
    if (note) el.append(h('p', { className: 'muted', textContent: note }));
  }

  function render(el, api) {
    const { h } = panels.ui;
    const d = api.doc();
    const lim = api.limits();
    pictureForm(el, api, d, null, null);
    el.append(h('p', { className: 'muted', textContent: 'iPhone 键盘不显示背景图，只用主题的颜色和按键样子；安卓、鸿蒙都显示。' }));
    el.append(panels.ui.fold('什么样的图能用',
      h('p', { className: 'muted', textContent: 'PNG、JPEG、WebP；保存时重新编码，长边不超过 2560，JPEG（有透明的用 PNG）。' }),
      h('p', { className: 'muted', textContent: '动画 WebP 在 App 的限制内（' + Math.round(lim.animatedBytes / 1048576) + ' MB、长边 ' + lim.animatedSide + '、' + lim.animatedFrames + ' 帧、每帧至少 ' + lim.animatedFrameMs + ' ms）时原样保留成动态背景，App 里居中铺满播放、不按裁切框；裁切框只管静态图（第一帧，键盘不动时显示）。超过限制的存成静态图（第一帧）。' })));
    if (!F.picture(d.xml)) return;
    el.append(h('h3', { textContent: '深色版背景图' }));
    if (!ops.darkPictureOffered(d.xml)) el.append(h('p', { className: 'muted', textContent: '主题有深色版（在「颜色」里打开）时，可以给深色版另选一张图；不选时深浅两版用同一张。' }));
    else pictureForm(el, api, d, 'dark', '深色版（手机是深色模式时）用这张；不选时用上面那张。把预览切到「深色」看它。要 0.6.3 以上的输入法。');
    el.append(h('p', {}, h('button', { type: 'button', textContent: '下一步：改按键的样子', on: { click: () => api.go('keys') } })));
  }

  panels.push({ id: 'background', label: '背景', ops, render });
})(typeof window !== 'undefined' ? window : globalThis);
