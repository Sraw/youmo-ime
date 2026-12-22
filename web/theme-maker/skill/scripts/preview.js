// Draws globalThis.youmoJob (youmo.mjs preview: a theme, a layout or neither, and which keyboards) with the maker's
// engine, in a page made for it; globalThis.youmoShown is the picture, a data: URL. The bar, the pop-ups and the
// theme's picture as the theme maker's preview has them (src/ui.js).
(function (root) {
  'use strict';
  const M = root.YoumoMaker;
  const L = root.YoumoLib;
  const F = root.YoumoForm;
  const LM = root.YoumoLayoutMaker;
  const job = root.youmoJob;
  const canvasOf = (w, h) => Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w)), height: Math.max(1, Math.round(h)) });
  const css = (c) => (c ? '#' + c.slice(3) + c.slice(1, 3) : null);

  async function assetsOf(E, d) {
    const images = {};
    const fonts = {};
    for (const [name, bytes] of Object.entries(d.files)) {
      try {
        if (/\.(png|jpe?g|webp)$/i.test(name)) {
          const image = await createImageBitmap(new Blob([bytes]));
          images[name] = { image, width: image.width, height: image.height };
        } else if (/\.(ttf|otf)$/i.test(name)) {
          const face = new FontFace('youmo-file-' + L.contentId(bytes), bytes);
          await face.load();
          document.fonts.add(face);
          fonts[name] = face.family;
        }
      } catch (e) { /* not decoded: drawn without, `check` says what is wrong with the file */ }
    }
    const families = {};
    for (const e of F.elements(d.xml, 'font')) {
      const a = Object.fromEntries(e.attrs);
      if (a.name && fonts[a.src]) families[a.name] = fonts[a.src];
    }
    return { images, fonts: families };
  }

  /** The theme's picture over a keyboard of [w] × [h], blurred and dimmed as asked: the painter's `picture`. */
  function pictureOf(info, images, landscape, w, h, density) {
    const p = info.picture;
    const cuts = (p && p.cuts) || {};
    const of = p && images[cuts[landscape ? 'landscape' : 'portrait'] || cuts.portrait || cuts.landscape];
    if (!of) return null;
    const made = new Map();
    return (blurDp, brightness) => {
      const [b, l] = [blurDp ?? p.blurDp, brightness ?? p.brightness];
      const key = b + '/' + l;
      if (made.has(key)) return made.get(key);
      const c = canvasOf(w, h);
      const g = c.getContext('2d');
      const s = Math.max(w / of.width, h / of.height);
      if (b > 0) g.filter = 'blur(' + b * density + 'px)';
      g.drawImage(of.image, (w - of.width * s) / 2, (h - of.height * s) / 2, of.width * s, of.height * s);
      g.filter = 'none';
      if (l < 100) { g.fillStyle = 'rgba(0,0,0,' + (1 - l / 100) + ')'; g.fillRect(0, 0, w, h); }
      made.set(key, c);
      return c;
    };
  }
  const windowOf = (picture, x, y, w, h) => picture && ((blurDp, brightness) => {
    const c = canvasOf(w, h);
    c.getContext('2d').drawImage(picture(blurDp, brightness), -x, -y);
    return c;
  });

  function toolbar(E, ctx, looks, w, h, dp, icons, theme) {
    if (looks.bar) { ctx.fillStyle = css(looks.bar); ctx.fillRect(0, 0, w, h); }
    const size = Math.min(h - 8 * dp, 36 * dp);
    ['toolbar-expand', 'undo', 'clipboard', 'emoji', 'voice'].forEach((name, i) => {
      const cx = (w / 6) * (i + 1);
      const on = i === 2;
      const fill = on ? looks.toolbar.onFill : looks.toolbar.fill;
      if (fill) {
        ctx.fillStyle = css(fill);
        ctx.beginPath();
        ctx.roundRect(cx - size / 2, (h - size) / 2, size, size, looks.toolbar.radiusDp == null ? size / 2 : Math.min(size / 2, looks.toolbar.radiusDp * dp));
        ctx.fill();
      }
      const icon = 20 * dp;
      E.paintIcon(ctx, { icons }, name, cx - icon / 2, (h - icon) / 2, icon, on ? looks.toolbar.onIcon : looks.toolbar.icon, (icons[name] === job.icons[name] && job.barIcons.turned[name]) || 0, theme);
    });
  }

  const POPUPS = {
    preview: (k) => ({ kind: 'preview', text: k.label || 'a', keyWidth: k.bounds[2] - k.bounds[0] }),
    keys: () => ({ kind: 'keys', labels: ['à', 'á', 'â', 'ä', 'ā'], rows: [[0, 1, 2, 3, 4]], columns: 5, selected: 1 }),
    menu: () => ({ kind: 'menu', cells: [{ label: '剪贴板' }, { label: '表情' }, { label: '编辑' }, { label: '设置' }], order: [0, 1, 2, 3], selected: 0 }),
  };

  // where a pet stands, near enough to judge it by: the app's own places leave out buttons and safe edges
  function petOn(ctx, d, images, dp, w, top, barH, h) {
    const el = F.elements(d.xml, 'pet')[0];
    if (!el) return;
    const at = Object.fromEntries(el.attrs);
    const idle = F.elements(d.xml, 'state').map((s) => Object.fromEntries(s.attrs)).find((s) => s.name === 'idle');
    const sheet = idle && images[idle.sheet];
    if (!sheet) return;
    const n = (v, or) => (Number.isFinite(parseFloat(v)) ? parseFloat(v) : or);
    const frames = n(idle.frames, 1);
    const columns = n(idle.columns, frames);
    const [fw, fh] = [sheet.width / columns, sheet.height / Math.ceil(frames / columns)];
    const place = at.place || 'keyboard';
    const align = at.align || 'top-end';
    let size = Math.min(64, Math.max(16, n(at.size, 40))) * dp;
    if (place === 'bar-end') size = Math.min(size, barH - 4 * dp);
    let s = size / Math.max(fw, fh);
    if (s >= 2) s = Math.floor(s);
    const [pw, ph] = [fw * s, fh * s];
    const [ox, oy] = [n(at['offset-x'], 0) * dp, n(at['offset-y'], 0) * dp];
    const end = align.endsWith('end');
    let x = end ? w - ox - size + (size - pw) / 2 : ox + (size - pw) / 2;
    let y = align.startsWith('top') ? top + barH + oy + (size - ph) / 2 : h - oy - size + (size - ph) / 2;
    if (place === 'bar-end') [x, y] = [w - size + (size - pw) / 2, top + (barH - ph) / 2];
    if (place === 'above') y = top + oy - ph;
    ctx.imageSmoothingEnabled = s < 2;
    ctx.drawImage(sheet.image, 0, 0, fw, fh, x, y, pw, ph);
    ctx.imageSmoothingEnabled = true;
  }

  const ABOVE_DP = 64;
  const TITLE = 44;

  /** One keyboard of [shot], full size. */
  function draw(E, d, own, assets, shot) {
    const env = Object.assign({}, M.ENV, { dark: shot.dark, landscape: shot.landscape, form: shot.form, shift: shot.shift, ime: shot.ime, field: shot.field });
    const e = M.envJson(E, env);
    const board = shot.board === '@own' ? own : shot.board;
    const family = typeof board === 'string' ? board : board.family;
    if (family === 'number') e.input = { field: 'number', ime: 'pinyin', pad: 'full' };
    // 微软's asks the most of a layout: a ; key
    if (shot.ime === 'shuangpin') Object.assign(e.input, { scheme: 'MS', schemeTypes: ['semicolon'] });
    const measurer = E.canvasMeasurer(canvasOf(1, 1).getContext('2d'), assets.fonts).measurer;
    const r = M.check(E, d, board, e, measurer);
    if (!r.scene) throw new Error(shot.title + ' 画不出：' + r.problems.map((p) => p.message).join('；'));
    const { scene, theme } = r;
    const dp = env.density;
    const info = theme.info(shot.dark);
    const icons = M.iconsOf(E, job.icons, d, new WeakMap(), assets.images, job.format.limits.iconBytes);
    const barIcons = M.iconsOf(E, Object.assign({}, job.icons, job.barIcons.toolbarFallback), d, new WeakMap(), assets.images, job.format.limits.iconBytes);
    const bar = shot.bar ? E.buildBar(theme, e, measurer) : null;
    const looks = E.looks(theme, e).looks;
    const barH = bar && bar.ok ? bar.scene.height : 0;
    // the app lays the picture under the bar and the keyboard as one
    const picture = pictureOf(info, assets.images, !!e.landscape, scene.width, barH + scene.height, dp);
    const state = { icons, images: assets.images, fonts: assets.fonts };
    const at = (x, y, w, h) => ({ ...state, ...(picture ? { picture: windowOf(picture, x, y, w, h) } : {}) });
    const pet = F.elements(d.xml, 'pet')[0];
    const above = pet && Object.fromEntries(pet.attrs).place === 'above' ? ABOVE_DP * dp : 0;
    const c = canvasOf(scene.width, above + barH + scene.height);
    const ctx = c.getContext('2d');
    if (above) { ctx.fillStyle = shot.dark ? '#121212' : '#ffffff'; ctx.fillRect(0, 0, c.width, above); }
    ctx.translate(0, above);
    if (barH) {
      const under = canvasOf(scene.width, scene.height);
      E.paint(scene, under.getContext('2d'), at(0, barH, scene.width, scene.height));
      // a fill goes on under the bar: the keyboard's top row stands for it
      ctx.drawImage(picture ? picture(null, null) : under, 0, 0, scene.width, picture ? barH : 1, 0, 0, scene.width, barH);
      if (shot.bar === 'typing') E.paint(bar.scene, ctx, at(0, 0, scene.width, barH));
      else toolbar(E, ctx, looks, scene.width, barH, dp, barIcons, theme);
    }
    ctx.save();
    ctx.translate(0, barH);
    const keys = scene.json().keys;
    if (shot.pressed && !keys.some((k) => k.id === shot.pressed)) throw new Error('这块键盘没有 id 是 ' + shot.pressed + ' 的键');
    E.paint(scene, ctx, { ...at(0, barH, scene.width, scene.height), pressed: shot.pressed });
    if (shot.show) {
      const k = keys.find((x) => x.id === shot.pressed) || keys[Math.floor(keys.length / 3)];
      const p = E.buildPopup(theme, e, POPUPS[shot.show](k), measurer);
      if (p.ok) {
        const x = shot.show === 'menu' ? (scene.width - p.scene.width) / 2 : Math.max(0, Math.min(scene.width - p.scene.width, (k.bounds[0] + k.bounds[2] - p.scene.width) / 2));
        const y = shot.show === 'menu' ? (scene.height - p.scene.height) / 2 : k.bounds[1] - p.scene.height;
        ctx.translate(x, y);
        E.paint(p.scene, ctx, at(x, barH + y, p.scene.width, p.scene.height));
      }
    }
    ctx.restore();
    petOn(ctx, d, assets.images, dp, scene.width, 0, barH, barH + scene.height);
    return c;
  }

  /** The pet's sheets, each state's frames in a row: what moves is judged by its frames. */
  function petStrip(d, images) {
    const states = F.elements(d.xml, 'pet').length ? F.elements(d.xml, 'state').map((s) => Object.fromEntries(s.attrs)).filter((s) => images[s.sheet]) : [];
    if (!states.length) return null;
    const cell = 96;
    const count = (s) => Math.max(1, parseInt(s.frames, 10) || 1);
    const c = canvasOf(160 + cell * Math.max(...states.map(count)), cell * states.length);
    const g = c.getContext('2d');
    g.fillStyle = '#9aa0a6';
    g.fillRect(0, 0, c.width, c.height);
    states.forEach((s, row) => {
      const { image, width, height } = images[s.sheet];
      const n = count(s);
      const columns = parseInt(s.columns, 10) || n;
      const [fw, fh] = [width / columns, height / Math.ceil(n / columns)];
      const k = (cell - 8) / Math.max(fw, fh);
      g.imageSmoothingEnabled = k < 2;
      g.fillStyle = '#000';
      g.font = '24px sans-serif';
      g.fillText(s.name, 8, row * cell + cell / 2 + 8);
      for (let i = 0; i < n; i++) g.drawImage(image, (i % columns) * fw, Math.floor(i / columns) * fh, fw, fh, 160 + i * cell + 4, row * cell + 4, fw * k, fh * k);
    });
    return c;
  }

  root.youmoShown = (async () => {
    const E = await root['youmo-engine'].ready;
    if (!E) throw new Error('这个浏览器太旧，读不了引擎（要 Chrome、Edge 97 或更新）');
    await Promise.all([...document.fonts].map((f) => f.load()));
    const d = M.exampleDoc({ xml: job.xml, files: job.files, layouts: job.layouts });
    const own = job.own ? E.readOwnLayout(job.own).layout : null;
    const assets = await assetsOf(E, d);
    const { columns, scale, list } = job.shots;
    const drawn = list.map((shot) => ({ title: shot.title, c: draw(E, d, own, assets, shot) }));
    if (list.length > 1) {
      const strip = petStrip(d, assets.images);
      if (strip) drawn.push({ title: '宠物每个动作的帧', c: strip });
    }
    // each row as wide as its widest: a 横屏 keyboard, twice a 竖屏 one, is drawn smaller
    const cell = list.length === 1 ? drawn[0].c.width : Math.round(M.ENV.w * scale);
    const rows = [];
    drawn.forEach((x, i) => { if (i % columns === 0) rows.push([]); rows[rows.length - 1].push(x); });
    const gap = list.length === 1 ? 0 : 16;
    const title = list.length === 1 ? 0 : TITLE;
    const at = (x) => ({ w: Math.min(cell, x.c.width), h: Math.round((x.c.height * Math.min(cell, x.c.width)) / x.c.width) });
    const sheet = canvasOf(columns * cell + (columns + 1) * gap, rows.reduce((sum, r) => sum + title + Math.max(...r.map((x) => at(x).h)) + gap, gap));
    const g = sheet.getContext('2d');
    if (gap) { g.fillStyle = '#808080'; g.fillRect(0, 0, sheet.width, sheet.height); }
    g.imageSmoothingQuality = 'high';
    let y = gap;
    for (const r of rows) {
      r.forEach((x, i) => {
        const left = gap + i * (cell + gap);
        if (title) { g.fillStyle = '#fff'; g.font = '26px "Youmo Han", sans-serif'; g.fillText(x.title, left, y + 30); }
        g.drawImage(x.c, left, y + title, at(x).w, at(x).h);
      });
      y += title + Math.max(...r.map((x) => at(x).h)) + gap;
    }
    document.body.append(sheet);
    return sheet.toDataURL('image/png');
  })();
  root.youmoShown.catch((e) => { document.body.textContent = e.message; });
})(globalThis);
