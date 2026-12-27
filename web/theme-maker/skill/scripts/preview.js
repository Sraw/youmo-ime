// Draws globalThis.youmoJob (youmo.mjs preview: a theme, a layout or neither, and which keyboards) with the maker's
// engine, in a page made for it; globalThis.youmoShown is the picture, a data: URL. The bar, the pop-ups and the
// theme's picture as the theme maker's preview has them (drawn.js).
(function (root) {
  'use strict';
  const M = root.YoumoMaker;
  const L = root.YoumoLib;
  const F = root.YoumoForm;
  const LM = root.YoumoLayoutMaker;
  const D = root.YoumoDrawn;
  const job = root.youmoJob;
  const canvasOf = (w, h) => Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(w)), height: Math.max(1, Math.round(h)) });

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
    const pet = F.elements(d.xml, 'pet')[0];
    const above = pet && Object.fromEntries(pet.attrs).place === 'above' ? ABOVE_DP * shot.env.density : 0;
    const { canvas, barH } = D.keyboard(E, d, assets, { ...shot, board: shot.board === '@own' ? own : shot.board, above }, { icons: job.icons, barIcons: job.barIcons, iconBytes: job.format.limits.iconBytes });
    const ctx = canvas.getContext('2d');
    ctx.setTransform(1, 0, 0, 1, 0, above);
    petOn(ctx, d, assets.images, shot.env.density, canvas.width, 0, barH, canvas.height - above);
    return canvas;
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
    const assets = await D.assets(L, F, d);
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
